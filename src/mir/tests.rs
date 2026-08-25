use std::convert::Infallible;

use crate::asset::AssetStore;
use crate::core::SurfaceDesugar;
use crate::hir::{self, Block, CoreLower, ListKind, ParagraphRole};
use crate::source::{HeadingSyntaxOrigin, ListSyntaxOrigin, ParagraphSyntaxOrigin};
use crate::syntax::Parse;

use super::{Block as MirBlock, BuiltinParagraphStyle, HirLower};

#[test]
fn heading_role_normalizes_to_mir_paragraph_properties() {
    let hir = lower_hir("## Typed heading\n");
    let (paragraphs, _, _, _, _) = hir.into_parts();
    let Block::Paragraph(paragraph) = paragraphs
        .into_iter()
        .next()
        .expect("heading lowers to one HIR paragraph")
    else {
        panic!("heading did not lower to an HIR paragraph");
    };
    let (_, role, _, syntax) = paragraph.into_parts();
    let ParagraphRole::Heading(level) = role else {
        panic!("heading lost its HIR paragraph role");
    };
    assert_eq!(level.value(), 2);
    assert_eq!(
        syntax,
        ParagraphSyntaxOrigin::Heading(HeadingSyntaxOrigin::Markdown)
    );

    let mir = lower_mir("## Typed heading\n");
    let (section, styles, _, _, _, _) = mir.into_parts();
    assert!(styles.includes_headings());
    let (story, _) = section.into_parts();
    let (_, properties, _, _) = story
        .into_paragraphs()
        .into_iter()
        .next()
        .expect("heading normalizes to one MIR paragraph")
        .into_parts();
    assert_eq!(properties.style(), Some(BuiltinParagraphStyle::Heading(2)));
    assert_eq!(
        properties
            .outline_level()
            .expect("heading has an outline level")
            .value(),
        1
    );
    assert!(properties.keeps_with_next());
    assert!(properties.keeps_together());
}

#[test]
fn hir_lists_lower_to_numbered_mir_paragraphs_and_catalogs() {
    let hir = lower_hir("- first\n- second\n3. third\n1. fourth\n");
    let (blocks, _, _, _, _) = hir.into_parts();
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
    let (section, _, numbering, _, _, _) = mir.into_parts();
    let (definitions, instances) = numbering.into_parts();
    assert_eq!(definitions.len(), 2);
    assert_eq!(instances.len(), 2);
    assert_eq!(definitions[0].into_parts().1, super::NumberingKind::Bullet);
    assert_eq!(definitions[1].into_parts().1, super::NumberingKind::Decimal);
    assert_eq!(instances[0].into_parts().2, None);
    assert_eq!(instances[1].into_parts().2, Some(3));

    let (story, _) = section.into_parts();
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
            properties.numbering().expect("list paragraph is numbered")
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
    let (hir_blocks, _, _, _, _) = hir.into_parts();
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
    let (section, styles, numbering, _, _, _) = mir.into_parts();
    assert!(!styles.includes_headings());
    assert!(numbering.into_parts().0.is_empty());
    let (story, _) = section.into_parts();
    let mut blocks = story.into_blocks().into_iter();
    assert!(matches!(blocks.next(), Some(MirBlock::Paragraph(_))));
    let Some(MirBlock::Table(table)) = blocks.next() else {
        panic!("middle MIR block was not a table");
    };
    assert!(matches!(blocks.next(), Some(MirBlock::Paragraph(_))));
    assert!(blocks.next().is_none());

    let (width, grid, header, rows, _) = table.into_parts();
    assert_eq!(width.value(), 4_320);
    assert_eq!(
        grid.into_columns()
            .into_iter()
            .map(super::Twips::value)
            .collect::<Vec<_>>(),
        [1_440, 1_440, 1_440]
    );
    let (header_cells, _) = header.expect("MIR header row").into_parts();
    assert_eq!(header_cells.len(), 3);
    for cell in header_cells {
        let (width, paragraph, _) = cell.into_parts();
        assert_eq!(width.value(), 1_440);
        assert_eq!(paragraph.into_parts().3, ParagraphSyntaxOrigin::TableCell);
    }
    assert_eq!(rows.len(), 1);
}

fn lower_hir(source: &str) -> hir::Document {
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let surface = parse.document().expect("valid source has a document");
    let core = SurfaceDesugar::new(surface)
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
