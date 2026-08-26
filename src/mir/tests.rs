use std::convert::Infallible;

use crate::asset::AssetStore;
use crate::core::SurfaceDesugar;
use crate::hir::{self, Block, CoreLower, ListKind, ParagraphRole};
use crate::source::{HeadingSyntaxOrigin, ListSyntaxOrigin, ParagraphSyntaxOrigin};
use crate::syntax::Parse;

use super::{Block as MirBlock, BuiltinParagraphStyle, HirLower, ParagraphStyleReference};

#[test]
fn heading_role_normalizes_to_mir_paragraph_properties() {
    let hir = lower_hir("## Typed heading\n");
    let (sections, _, _, _, _, _, _) = hir.into_parts();
    let (paragraphs, _, _, _, _) = sections
        .into_iter()
        .next()
        .expect("one implicit HIR section")
        .into_parts();
    let Block::Paragraph(paragraph) = paragraphs
        .into_iter()
        .next()
        .expect("heading lowers to one HIR paragraph")
    else {
        panic!("heading did not lower to an HIR paragraph");
    };
    let (_, role, _, _, _, syntax) = paragraph.into_parts();
    let ParagraphRole::Heading(level) = role else {
        panic!("heading lost its HIR paragraph role");
    };
    assert_eq!(level.value(), 2);
    assert_eq!(
        syntax,
        ParagraphSyntaxOrigin::Heading(HeadingSyntaxOrigin::Markdown)
    );

    let mir = lower_mir("## Typed heading\n");
    let (sections, _, styles, _, _, _, _) = mir.into_parts();
    assert!(styles.into_parts().0);
    let (story, _, _) = sections
        .into_iter()
        .next()
        .expect("one implicit MIR section")
        .into_parts();
    let (_, properties, _, _) = story
        .into_paragraphs()
        .into_iter()
        .next()
        .expect("heading normalizes to one MIR paragraph")
        .into_parts();
    let (style, outline_level, _, direct) = properties.into_parts();
    assert_eq!(
        style,
        Some(ParagraphStyleReference::Builtin(
            BuiltinParagraphStyle::Heading(2)
        ))
    );
    assert_eq!(
        outline_level.expect("heading has an outline level").value(),
        1
    );
    let (_, _, _, pagination, _) = direct.into_parts();
    let (keep_with_next, keep_together, _, _) = pagination.into_parts();
    assert_eq!(keep_with_next, Some(true));
    assert_eq!(keep_together, Some(true));
}

#[test]
fn hir_lists_lower_to_numbered_mir_paragraphs_and_catalogs() {
    let hir = lower_hir("- first\n- second\n3. third\n1. fourth\n");
    let (sections, _, _, _, _, _, _) = hir.into_parts();
    let (blocks, _, _, _, _) = sections
        .into_iter()
        .next()
        .expect("one implicit HIR section")
        .into_parts();
    assert_eq!(blocks.len(), 2);
    let Block::List(unordered) = blocks.into_iter().next().expect("unordered HIR list") else {
        panic!("first HIR block was not a list");
    };
    let (kind, start, items, _, syntax) = unordered.into_parts();
    assert_eq!(kind, ListKind::Unordered);
    assert_eq!(start.value(), 1);
    assert_eq!(items.len(), 2);
    assert_eq!(syntax, ListSyntaxOrigin::Markdown);

    let mir = lower_mir("- first\n- second\n3. third\n1. fourth\n");
    let (sections, _, _, numbering, _, _, _) = mir.into_parts();
    let (definitions, instances) = numbering.into_parts();
    assert_eq!(definitions.len(), 2);
    assert_eq!(instances.len(), 2);
    assert_eq!(definitions[0].into_parts().1, super::NumberingKind::Bullet);
    assert_eq!(definitions[1].into_parts().1, super::NumberingKind::Decimal);
    assert_eq!(instances[0].into_parts().2, None);
    assert_eq!(instances[1].into_parts().2, Some(3));

    let (story, _, _) = sections
        .into_iter()
        .next()
        .expect("one implicit MIR section")
        .into_parts();
    let paragraphs = story.into_paragraphs();
    assert_eq!(paragraphs.len(), 4);
    let references: Vec<_> = paragraphs
        .into_iter()
        .map(|paragraph| {
            let (_, properties, _, syntax) = paragraph.into_parts();
            assert_eq!(
                syntax,
                ParagraphSyntaxOrigin::ListItem(ListSyntaxOrigin::Markdown)
            );
            let (_, _, numbering, _) = properties.into_parts();
            numbering.expect("list paragraph is numbered")
        })
        .collect();
    assert_eq!(references[0], references[1]);
    assert_eq!(references[2], references[3]);
    assert_ne!(references[0].instance(), references[2].instance());
    assert!(
        references
            .iter()
            .all(|reference| reference.level().value() == 0)
    );
}

#[test]
fn fixed_table_keeps_hir_semantics_and_builds_complete_mir_grid() {
    let source = concat!(
        "paragraph [before]\n",
        "table(columns: [1in, 2.54cm, 25.4mm], ",
        "header: [\"A\", \"B\", \"C\"], rows: [[\"1\", \"2\", \"3\"]])\n",
        "paragraph [after]\n",
    );
    let hir = lower_hir(source);
    let (sections, _, _, _, _, _, _) = hir.into_parts();
    let (hir_blocks, _, _, _, _) = sections
        .into_iter()
        .next()
        .expect("one implicit HIR section")
        .into_parts();
    assert_eq!(hir_blocks.len(), 3);
    let crate::hir::Block::Table(hir_table) =
        hir_blocks.into_iter().nth(1).expect("middle HIR block")
    else {
        panic!("middle HIR block was not a table");
    };
    let (hir_columns, _, _, _) = hir_table.into_parts();
    assert_eq!(hir_columns.len(), 3);
    assert_eq!(
        hir_columns[0].into_parts(),
        (1, 1, crate::hir::LengthUnit::Inches)
    );

    let mir = lower_mir(source);
    let (sections, _, styles, numbering, _, _, _) = mir.into_parts();
    assert!(!styles.into_parts().0);
    assert!(numbering.into_parts().0.is_empty());
    let (story, _, _) = sections
        .into_iter()
        .next()
        .expect("one implicit MIR section")
        .into_parts();
    let mut blocks = story.into_blocks().into_iter();
    assert!(matches!(blocks.next(), Some(MirBlock::Paragraph(_))));
    let Some(MirBlock::Table(table)) = blocks.next() else {
        panic!("middle MIR block was not a table");
    };
    assert!(matches!(blocks.next(), Some(MirBlock::Paragraph(_))));
    assert!(blocks.next().is_none());

    let (width, grid, header, rows, _) = table.into_parts();
    assert_eq!(width.value(), 4_320);
    let (columns, row_count, occupancy) = grid.into_parts();
    assert_eq!(row_count, 2);
    assert_eq!(occupancy.len(), 6);
    assert_eq!(
        columns
            .into_iter()
            .map(super::Twips::value)
            .collect::<Vec<_>>(),
        [1_440, 1_440, 1_440]
    );
    let (header_cells, _) = header.expect("MIR header row").into_parts();
    assert_eq!(header_cells.len(), 3);
    for cell in header_cells {
        let (width, grid_span, vertical_merge, paragraph, _) = cell.into_parts();
        assert_eq!(width.value(), 1_440);
        assert_eq!(grid_span.get(), 1);
        assert_eq!(vertical_merge, super::WordVerticalMerge::None);
        assert_eq!(paragraph.into_parts().3, ParagraphSyntaxOrigin::TableCell);
    }
    assert_eq!(rows.len(), 1);
}
#[test]
fn typed_fields_lower_without_fabricated_cached_results() {
    let source = concat!(
        "paragraph [{{ word.page_number() }} / {{ word.page_count() }}]\n",
        "word.toc(levels: 1..=3, include_page_numbers: true, hyperlinks: true)\n",
    );
    let mir = lower_mir(source);
    let (sections, _, _, _, _, _, _) = mir.into_parts();
    let (story, _, _) = sections
        .into_iter()
        .next()
        .expect("one implicit MIR section")
        .into_parts();
    let mut blocks = story.into_blocks().into_iter();
    let Some(MirBlock::Paragraph(inline)) = blocks.next() else {
        panic!("inline fields did not lower to a paragraph");
    };
    let (runs, _, _, _) = inline.into_parts();
    let inline_fields: Vec<_> = runs
        .into_iter()
        .filter_map(|run| match run.into_parts().0 {
            super::RunContent::Field(field) => Some(field.into_parts()),
            super::RunContent::Text { .. } => None,
        })
        .collect();
    assert_eq!(inline_fields.len(), 2);
    assert_eq!(inline_fields[0].0, super::FieldInstruction::PageNumber);
    assert_eq!(inline_fields[1].0, super::FieldInstruction::PageCount);
    for (_, cached_result, dirty, locked, representation, _) in &inline_fields {
        assert!(cached_result.is_none());
        assert!(*dirty);
        assert!(!*locked);
        assert_eq!(*representation, super::FieldRepresentation::Simple);
    }

    let Some(MirBlock::Paragraph(toc)) = blocks.next() else {
        panic!("TOC did not lower to a paragraph");
    };
    let (runs, _, _, _) = toc.into_parts();
    let super::RunContent::Field(toc) = runs
        .into_iter()
        .next()
        .expect("TOC paragraph has a run")
        .into_parts()
        .0
    else {
        panic!("TOC paragraph run was not a field");
    };
    let (instruction, cached_result, dirty, locked, representation, _) = toc.into_parts();
    assert!(matches!(
        instruction,
        super::FieldInstruction::TableOfContents(_)
    ));
    assert!(cached_result.is_none());
    assert!(dirty);
    assert!(!locked);
    assert_eq!(representation, super::FieldRepresentation::Complex);
}

fn lower_hir(source: &str) -> hir::Document {
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let surface = parse.document().expect("valid source has a document");
    let core = SurfaceDesugar::new(
        surface,
        parse.metadata().collect(),
        parse.themes().collect(),
        parse.styles().collect(),
    )
    .lower()
    .expect("valid heading desugars");
    CoreLower::new(core).lower()
}

fn lower_mir(source: &str) -> super::Document {
    HirLower::new(lower_hir(source))
        .lower(&NoAssets)
        .expect("source without images does not load assets")
}

struct NoAssets;

impl AssetStore for NoAssets {
    type Error = Infallible;

    fn load(&self, key: &str) -> Result<Vec<u8>, Self::Error> {
        unreachable!("source without images requested asset {key:?}")
    }
}
