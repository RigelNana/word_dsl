use super::{Block, Inline, LengthUnit, PageSetupParts, PageSize, PageSizePreset, SurfaceDesugar};
use crate::DiagnosticCode;
use crate::source::{DocumentSyntaxOrigin, HeadingSyntaxOrigin, ParagraphSyntaxOrigin};
use crate::syntax::Parse;

#[test]
fn prose_desugars_with_segmented_source_provenance() {
    let source = "第一行\n\\@p [literal]\n";
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let Some(document) = parse.document() else {
        panic!("valid prose source had no document node");
    };

    let document = SurfaceDesugar::new(
        document,
        parse.metadata().collect(),
        parse.themes().collect(),
        parse.styles().collect(),
        parse.data_stores().collect(),
    )
    .lower()
    .expect("valid source desugars");
    let super::DocumentParts {
        sections,
        origin: document_origin,
        syntax: document_syntax,
        ..
    } = document.into_parts();
    let section = sections.into_iter().next().expect("one implicit section");
    assert_eq!(document_syntax, DocumentSyntaxOrigin::Implicit);
    assert_eq!(
        (document_origin.start(), document_origin.end()),
        (0, source.len() as u32)
    );

    let (blocks, _, _, _, section_origin) = section.into_parts();
    assert_eq!(section_origin, document_origin);
    assert_eq!(blocks.len(), 1);
    let Some(Block::Paragraph(paragraph)) = blocks.into_iter().next() else {
        panic!("prose document had no paragraph");
    };
    let (content, _, _, paragraph_origin, syntax) = paragraph.into_parts();
    let Some(Inline::Text(fragment)) = content.into_items().into_iter().next() else {
        panic!("prose paragraph did not desugar to text");
    };
    let (text, provenance, _) = fragment.into_parts();
    assert_eq!(text, "第一行 @p [literal]");
    assert_eq!(
        syntax,
        ParagraphSyntaxOrigin::Prose {
            line_count: 2,
            escaped_line_count: 1,
        }
    );
    assert_eq!(
        (paragraph_origin.start(), paragraph_origin.end()),
        (0, source.len() as u32)
    );

    let output_start = text
        .find("literal")
        .expect("desugared text contains literal");
    let expected_start = source.find("literal").expect("source contains literal") as u32;
    let mapped = provenance
        .source_span(output_start, "literal".len())
        .expect("text provenance covers literal");
    assert_eq!(
        (mapped.start(), mapped.end()),
        (expected_start, expected_start + 7)
    );
}

#[test]
fn explicit_surface_origin_survives_desugaring() {
    let source = "@document { @p [Hello] }";
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let Some(document) = parse.document() else {
        panic!("valid explicit source had no document node");
    };

    let document = SurfaceDesugar::new(
        document,
        parse.metadata().collect(),
        parse.themes().collect(),
        parse.styles().collect(),
        parse.data_stores().collect(),
    )
    .lower()
    .expect("valid source desugars");
    let super::DocumentParts {
        sections,
        syntax: document_syntax,
        ..
    } = document.into_parts();
    let section = sections.into_iter().next().expect("one explicit section");
    assert_eq!(document_syntax, DocumentSyntaxOrigin::Explicit);
    let (blocks, _, _, _, _) = section.into_parts();
    let Some(Block::Paragraph(paragraph)) = blocks.into_iter().next() else {
        panic!("explicit document had no paragraph");
    };
    let (_, _, _, _, paragraph_syntax) = paragraph.into_parts();
    assert_eq!(paragraph_syntax, ParagraphSyntaxOrigin::Explicit);
}

#[test]
fn explicit_sections_desugar_to_typed_page_and_column_intent() {
    let source = concat!(
        "@section(page: { size: .a4, margin: 25mm }, columns: 1) {\n",
        "  @p [First]\n",
        "}\n",
        "@section(page: { size: .a4, margin: 20mm }, columns: 2) {\n",
        "  @p [Second]\n",
        "}\n",
    );
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let document = SurfaceDesugar::new(
        parse.document().expect("valid source has a document"),
        parse.metadata().collect(),
        parse.themes().collect(),
        parse.styles().collect(),
        parse.data_stores().collect(),
    )
    .lower()
    .expect("valid sections desugar");
    let super::DocumentParts { sections, .. } = document.into_parts();
    assert_eq!(sections.len(), 2);

    let mut sections = sections.into_iter();
    let (first_blocks, _, first_format, first_explicit, _) =
        sections.next().expect("first section").into_parts();
    assert_eq!(first_blocks.len(), 1);
    assert!(first_explicit);
    let (
        first_page,
        first_columns,
        first_line_numbering,
        first_break_type,
        first_page_numbering,
        first_doc_grid,
        first_different_first_page,
    ) = first_format.into_parts();
    assert!(first_line_numbering.is_none());
    assert!(first_break_type.is_none());
    assert!(first_page_numbering.is_none());
    assert!(first_doc_grid.is_none());
    assert!(first_different_first_page.is_none());
    let (first_count, first_spacing, first_separator) =
        first_columns.expect("first column layout").into_parts();
    assert_eq!(first_count.value(), 1);
    assert!(first_spacing.is_none());
    assert!(first_separator.is_none());
    let PageSetupParts { size, margins, .. } =
        first_page.expect("first section page setup").into_parts();
    assert_eq!(size, PageSize::Preset(PageSizePreset::A4));
    let (top, right, bottom, left) = margins.into_parts();
    for margin in [top, right, bottom, left] {
        assert_eq!(margin.into_parts(), (25, 1, LengthUnit::Millimeters));
    }

    let (_, _, second_format, second_explicit, _) =
        sections.next().expect("second section").into_parts();
    assert!(second_explicit);
    let (
        second_page,
        second_columns,
        second_line_numbering,
        second_break_type,
        second_page_numbering,
        second_doc_grid,
        second_different_first_page,
    ) = second_format.into_parts();
    assert!(second_line_numbering.is_none());
    assert!(second_break_type.is_none());
    assert!(second_page_numbering.is_none());
    assert!(second_doc_grid.is_none());
    assert!(second_different_first_page.is_none());
    let (second_count, second_spacing, second_separator) =
        second_columns.expect("second column layout").into_parts();
    assert_eq!(second_count.value(), 2);
    assert!(second_spacing.is_none());
    assert!(second_separator.is_none());
    let PageSetupParts { size, margins, .. } =
        second_page.expect("second section page setup").into_parts();
    assert_eq!(size, PageSize::Preset(PageSizePreset::A4));
    let (top, right, bottom, left) = margins.into_parts();
    for margin in [top, right, bottom, left] {
        assert_eq!(margin.into_parts(), (20, 1, LengthUnit::Millimeters));
    }
    assert!(sections.next().is_none());
}

#[test]
fn invalid_section_shapes_report_stable_diagnostics() {
    let cases = [
        (
            "@section(columns: 0) {}\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "@section(page: { size: .b4, margin: 25mm }) {}\n",
            DiagnosticCode::InvalidSectionArgument,
        ),
        (
            "@section(page: { size: .a4, margin: 25mm }, page: { size: .a4, margin: 20mm }) {}\n",
            DiagnosticCode::DuplicateSectionArgument,
        ),
        (
            "@p [unscoped]\n@section { @p [scoped] }\n",
            DiagnosticCode::MixedSectionContent,
        ),
    ];

    for (source, expected_code) in cases {
        let parse = Parse::new(source);
        assert!(parse.diagnostics().is_empty());
        let diagnostics = match SurfaceDesugar::new(
            parse.document().expect("parsed source has a document"),
            parse.metadata().collect(),
            parse.themes().collect(),
            parse.styles().collect(),
            parse.data_stores().collect(),
        )
        .lower()
        {
            Err(diagnostics) => diagnostics,
            Ok(_) => panic!("invalid section source unexpectedly desugared"),
        };
        assert!(
            diagnostics
                .iter()
                .any(|diagnostic| diagnostic.code() == expected_code),
            "missing {expected_code:?} for {source:?}: {diagnostics:#?}"
        );
    }
}

#[test]
fn heading_forms_desugar_to_typed_core_headings() {
    let source = "# Top\n@heading(level: 9) [Deep]\n";
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let document = parse.document().expect("valid source has a document");
    let document = SurfaceDesugar::new(
        document,
        parse.metadata().collect(),
        parse.themes().collect(),
        parse.styles().collect(),
        parse.data_stores().collect(),
    )
    .lower()
    .expect("valid headings desugar");
    let super::DocumentParts { sections, .. } = document.into_parts();
    let (blocks, _, _, _, _) = sections
        .into_iter()
        .next()
        .expect("one implicit section")
        .into_parts();
    let mut blocks = blocks.into_iter();

    let Some(Block::Heading(markdown)) = blocks.next() else {
        panic!("first block was not a heading");
    };
    let (level, content, _, syntax) = markdown.into_parts();
    assert_eq!(level.value(), 1);
    assert_eq!(syntax, HeadingSyntaxOrigin::Markdown);
    let Some(Inline::Text(text)) = content.into_items().into_iter().next() else {
        panic!("Markdown heading had no text");
    };
    assert_eq!(text.into_parts().0, "Top");

    let Some(Block::Heading(explicit)) = blocks.next() else {
        panic!("second block was not a heading");
    };
    let (level, content, _, syntax) = explicit.into_parts();
    assert_eq!(level.value(), 9);
    assert_eq!(syntax, HeadingSyntaxOrigin::Explicit);
    let Some(Inline::Text(text)) = content.into_items().into_iter().next() else {
        panic!("explicit heading had no text");
    };
    assert_eq!(text.into_parts().0, "Deep");
}

#[test]
fn fixed_table_desugars_to_word_independent_core_values() {
    let source = concat!(
        "@table(columns: [72pt, 25.4mm, 2.54cm, 1in]) {\n",
        "  @thead { @cell[A] @cell[引号: \"] @cell[it's] @cell[🙂] }\n",
        "  @row { @cell[line\nnext] @cell[A & <B>] @cell[中文] @cell[] }\n",
        "}\n",
    );
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let document = SurfaceDesugar::new(
        parse.document().expect("table document"),
        parse.metadata().collect(),
        parse.themes().collect(),
        parse.styles().collect(),
        parse.data_stores().collect(),
    )
    .lower()
    .expect("valid fixed table desugars");
    let super::DocumentParts { sections, .. } = document.into_parts();
    let (blocks, _, _, _, _) = sections
        .into_iter()
        .next()
        .expect("one implicit section")
        .into_parts();
    let Some(Block::Table(table)) = blocks.into_iter().next() else {
        panic!("Core block was not a table");
    };
    let (layout, width, columns, _, header, rows, _) = table.into_parts();
    assert_eq!(layout, None);
    assert_eq!(width, None);
    assert_eq!(columns.len(), 4);
    let absolute_parts = |width| {
        let super::TableWidth::Absolute(length) = width else {
            panic!("fixed table column was not absolute");
        };
        length.into_parts()
    };
    assert_eq!(absolute_parts(columns[0]), (72, 1, LengthUnit::Points));
    assert_eq!(
        absolute_parts(columns[1]),
        (254, 10, LengthUnit::Millimeters)
    );
    assert_eq!(
        absolute_parts(columns[2]),
        (254, 100, LengthUnit::Centimeters)
    );
    assert_eq!(absolute_parts(columns[3]), (1, 1, LengthUnit::Inches));

    let (header_cells, _, _, _) = header.expect("header row").into_parts();
    assert_eq!(
        header_cells.into_iter().map(cell_text).collect::<Vec<_>>(),
        ["A", "引号: \"", "it's", "🙂"]
    );
    let (row_cells, _, _, _) = rows.into_iter().next().expect("body row").into_parts();
    assert_eq!(
        row_cells.into_iter().map(cell_text).collect::<Vec<_>>(),
        ["line\nnext", "A & <B>", "中文", ""]
    );
}

fn cell_text(cell: super::TableCell) -> String {
    let (mut blocks, _, _, _, _, _) = cell.into_parts();
    let super::Block::Paragraph(paragraph) = blocks
        .pop()
        .expect("legacy table cell contains one paragraph")
    else {
        panic!("legacy table cell was not a paragraph");
    };
    let (content, _, _, _, _) = paragraph.into_parts();
    content
        .into_items()
        .into_iter()
        .map(|inline| match inline {
            Inline::Text(fragment) => fragment.into_parts().0,
            Inline::Strong { .. }
            | Inline::Emphasis { .. }
            | Inline::Underline { .. }
            | Inline::Superscript { .. }
            | Inline::Subscript { .. }
            | Inline::Strikethrough { .. }
            | Inline::Span { .. }
            | Inline::Bookmark(_)
            | Inline::Comment(_)
            | Inline::Revision(_)
            | Inline::Field(_)
            | Inline::NoteReference(_)
            | Inline::ContentControl(_)
            | Inline::Break { .. }
            | Inline::Tab { .. }
            | Inline::Symbol(_)
            | Inline::Link(_)
            | Inline::Image(_)
            | Inline::Math(_)
            | Inline::Cite(_) => {
                panic!("legacy table cell unexpectedly contained rich inline content")
            }
        })
        .collect()
}

#[test]
fn invalid_explicit_heading_levels_report_their_literal_spans() {
    let source = "@heading(level: 0) [zero]\n@heading(level: 10) [ten]\n";
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let document = parse.document().expect("parsed source has a document");
    let diagnostics = match SurfaceDesugar::new(
        document,
        parse.metadata().collect(),
        parse.themes().collect(),
        parse.styles().collect(),
        parse.data_stores().collect(),
    )
    .lower()
    {
        Err(diagnostics) => diagnostics,
        Ok(_) => panic!("invalid heading levels desugared successfully"),
    };

    assert_eq!(diagnostics.len(), 2);
    assert!(
        diagnostics
            .iter()
            .all(|diagnostic| diagnostic.code() == DiagnosticCode::InvalidHeadingLevel)
    );
    let zero = source.find('0').expect("source has level zero") as u32;
    let ten = source.find("10").expect("source has level ten") as u32;
    assert_eq!(
        (
            diagnostics[0].primary_span().start(),
            diagnostics[0].primary_span().end()
        ),
        (zero, zero + 1)
    );
    assert_eq!(
        (
            diagnostics[1].primary_span().start(),
            diagnostics[1].primary_span().end()
        ),
        (ten, ten + 2)
    );
}
