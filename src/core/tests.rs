use super::{Block, Inline, LengthUnit, SurfaceDesugar};
use crate::DiagnosticCode;
use crate::source::{DocumentSyntaxOrigin, HeadingSyntaxOrigin, ParagraphSyntaxOrigin};
use crate::syntax::Parse;

#[test]
fn prose_desugars_with_segmented_source_provenance() {
    let source = "第一行\n\\paragraph [literal]\n";
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let Some(document) = parse.document() else {
        panic!("valid prose source had no document node");
    };

    let document = SurfaceDesugar::new(document, parse.metadata().collect())
        .lower()
        .expect("valid source desugars");
    let (section, _, document_origin, document_syntax) = document.into_parts();
    assert_eq!(document_syntax, DocumentSyntaxOrigin::Implicit);
    assert_eq!(
        (document_origin.start(), document_origin.end()),
        (0, source.len() as u32)
    );

    let (blocks, section_origin) = section.into_parts();
    assert_eq!(section_origin, document_origin);
    assert_eq!(blocks.len(), 1);
    let Some(Block::Paragraph(paragraph)) = blocks.into_iter().next() else {
        panic!("prose document had no paragraph");
    };
    let (content, paragraph_origin, syntax) = paragraph.into_parts();
    let Some(Inline::Text(fragment)) = content.into_items().into_iter().next() else {
        panic!("prose paragraph did not desugar to text");
    };
    let (text, provenance, _) = fragment.into_parts();
    assert_eq!(text, "第一行 paragraph [literal]");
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
    let source = "document { paragraph [Hello] }";
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let Some(document) = parse.document() else {
        panic!("valid explicit source had no document node");
    };

    let document = SurfaceDesugar::new(document, parse.metadata().collect())
        .lower()
        .expect("valid source desugars");
    let (section, _, _, document_syntax) = document.into_parts();
    assert_eq!(document_syntax, DocumentSyntaxOrigin::Explicit);
    let (blocks, _) = section.into_parts();
    let Some(Block::Paragraph(paragraph)) = blocks.into_iter().next() else {
        panic!("explicit document had no paragraph");
    };
    let (_, _, paragraph_syntax) = paragraph.into_parts();
    assert_eq!(paragraph_syntax, ParagraphSyntaxOrigin::Explicit);
}

#[test]
fn heading_forms_desugar_to_typed_core_headings() {
    let source = "# Top\nheading(level: 9) [Deep]\n";
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let document = parse.document().expect("valid source has a document");
    let document = SurfaceDesugar::new(document, parse.metadata().collect())
        .lower()
        .expect("valid headings desugar");
    let (section, _, _, _) = document.into_parts();
    let (blocks, _) = section.into_parts();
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
    let source = r#"table(
  columns: [72pt, 25.4mm, 2.54cm, 1in],
  header: ["A", "引号: \"", 'it\'s', "\u{1F642}"],
  rows: [["line\nnext", "A & <B>", "中文", ""]],
)
"#;
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let document = SurfaceDesugar::new(
        parse.document().expect("table document"),
        parse.metadata().collect(),
    )
    .lower()
    .expect("valid fixed table desugars");
    let (section, _, _, _) = document.into_parts();
    let (blocks, _) = section.into_parts();
    let Some(Block::Table(table)) = blocks.into_iter().next() else {
        panic!("Core block was not a table");
    };
    let (columns, header, rows, _) = table.into_parts();
    assert_eq!(columns.len(), 4);
    assert_eq!(columns[0].into_parts(), (72, 1, LengthUnit::Points));
    assert_eq!(columns[1].into_parts(), (254, 10, LengthUnit::Millimeters));
    assert_eq!(columns[2].into_parts(), (254, 100, LengthUnit::Centimeters));
    assert_eq!(columns[3].into_parts(), (1, 1, LengthUnit::Inches));

    let (header_cells, _) = header.expect("header row").into_parts();
    assert_eq!(
        header_cells.into_iter().map(cell_text).collect::<Vec<_>>(),
        ["A", "引号: \"", "it's", "🙂"]
    );
    let (row_cells, _) = rows.into_iter().next().expect("body row").into_parts();
    assert_eq!(
        row_cells.into_iter().map(cell_text).collect::<Vec<_>>(),
        ["line\nnext", "A & <B>", "中文", ""]
    );
}

fn cell_text(cell: super::TableCell) -> String {
    let (content, _) = cell.into_parts();
    content
        .into_items()
        .into_iter()
        .map(|inline| match inline {
            Inline::Text(fragment) => fragment.into_parts().0,
            Inline::Strong { .. } | Inline::Emphasis { .. } | Inline::Field(_) => {
                panic!("fixed table string cell unexpectedly contained rich inline content")
            }
        })
        .collect()
}

#[test]
fn invalid_explicit_heading_levels_report_their_literal_spans() {
    let source = "heading(level: 0) [zero]\nheading(level: 10) [ten]\n";
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let document = parse.document().expect("parsed source has a document");
    let diagnostics = match SurfaceDesugar::new(document, parse.metadata().collect()).lower() {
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
