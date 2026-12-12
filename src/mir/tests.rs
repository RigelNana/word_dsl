use std::convert::Infallible;

use crate::asset::AssetStore;
use crate::core::SurfaceDesugar;
use crate::hir::{self, Block, CoreLower, ListKind, ParagraphRole};
use crate::source::{HeadingSyntaxOrigin, ListSyntaxOrigin, ParagraphSyntaxOrigin};
use crate::syntax::Parse;

use super::{Block as MirBlock, BuiltinParagraphStyle, HirLower, ParagraphStyleReference};

#[test]
fn heading_role_normalizes_to_mir_paragraph_properties() {
    let paragraphs = first_hir_story_blocks(lower_hir("## Typed heading\n"));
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
    let super::DocumentParts {
        stories, styles, ..
    } = mir.into_parts();
    assert!(styles.into_parts().0);
    let (_, _, properties, _, _) = main_mir_story_blocks(stories)
        .into_iter()
        .find_map(|block| match block {
            MirBlock::Paragraph(paragraph) => Some(paragraph),
            MirBlock::Table(_)
            | MirBlock::Drawing(_)
            | MirBlock::Textbox(_)
            | MirBlock::ContentControl(_) => None,
        })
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
    let (_, _, _, _, _, _, pagination, _, _, _, _) = direct.into_parts();
    let (keep_with_next, keep_together, _, _) = pagination.into_parts();
    assert_eq!(keep_with_next, Some(true));
    assert_eq!(keep_together, Some(true));
}

#[test]
fn hir_lists_lower_to_numbered_mir_paragraphs_and_catalogs() {
    let blocks = first_hir_story_blocks(lower_hir("- first\n- second\n3. third\n1. fourth\n"));
    assert_eq!(blocks.len(), 2);
    let Block::List(unordered) = blocks.into_iter().next().expect("unordered HIR list") else {
        panic!("first HIR block was not a list");
    };
    let (config, id, items, _, syntax) = unordered.into_parts();
    assert_eq!(id, None);
    assert_eq!(
        config,
        crate::hir::ListConfig::Builtin {
            kind: ListKind::Unordered,
            format: None,
            text: None,
            start: crate::hir::ListStart::from_validated(1),
        }
    );
    assert_eq!(items.len(), 2);
    assert_eq!(syntax, ListSyntaxOrigin::Markdown);

    let mir = lower_mir("- first\n- second\n3. third\n1. fourth\n");
    let super::DocumentParts {
        stories, numbering, ..
    } = mir.into_parts();
    let (definitions, instances) = numbering.into_parts();
    assert_eq!(definitions.len(), 2);
    assert_eq!(instances.len(), 2);
    let (_, def0_multi, def0_levels) = definitions[0].clone().into_parts();
    let (_, def1_multi, def1_levels) = definitions[1].clone().into_parts();
    assert!(!def0_multi);
    assert!(!def1_multi);
    assert_eq!(def0_levels[0].format(), super::WordNumberingFormat::Bullet);
    assert_eq!(def1_levels[0].format(), super::WordNumberingFormat::Decimal);
    assert!(instances[0].clone().into_parts().2.is_empty());
    assert_eq!(
        instances[1].clone().into_parts().2,
        vec![super::NumberingLevelOverride::new(0, 3)]
    );

    let paragraphs: Vec<_> = main_mir_story_blocks(stories)
        .into_iter()
        .filter_map(|block| match block {
            MirBlock::Paragraph(paragraph) => Some(paragraph),
            MirBlock::Table(_)
            | MirBlock::Drawing(_)
            | MirBlock::Textbox(_)
            | MirBlock::ContentControl(_) => None,
        })
        .collect();
    assert_eq!(paragraphs.len(), 4);
    let references: Vec<_> = paragraphs
        .into_iter()
        .map(|paragraph| {
            let (_, _, properties, _, syntax) = paragraph.into_parts();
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
        "@p [before]\n",
        "@table(columns: [1in, 2.54cm, 25.4mm]) {\n",
        "  @thead { @cell[A] @cell[B] @cell[C] }\n",
        "  @row { @cell[1] @cell[2] @cell[3] }\n",
        "}\n",
        "@p [after]\n",
    );
    let hir_blocks = first_hir_story_blocks(lower_hir(source));
    assert_eq!(hir_blocks.len(), 3);
    let crate::hir::Block::Table(hir_table) =
        hir_blocks.into_iter().nth(1).expect("middle HIR block")
    else {
        panic!("middle HIR block was not a table");
    };
    let (hir_layout, hir_width, hir_columns, _, _, _, _) = hir_table.into_parts();
    assert_eq!(hir_layout, None);
    assert_eq!(hir_width, None);
    assert_eq!(hir_columns.len(), 3);
    let hir::TableWidth::Absolute(first_column) = hir_columns[0] else {
        panic!("fixed HIR table column was not absolute");
    };
    assert_eq!(
        first_column.into_parts(),
        (1, 1, crate::hir::LengthUnit::Inches)
    );

    let mir = lower_mir(source);
    let super::DocumentParts {
        stories,
        styles,
        numbering,
        ..
    } = mir.into_parts();
    assert!(!styles.into_parts().0);
    assert!(numbering.into_parts().0.is_empty());
    let mut blocks = main_mir_story_blocks(stories).into_iter();
    assert!(matches!(blocks.next(), Some(MirBlock::Paragraph(_))));
    let Some(MirBlock::Table(table)) = blocks.next() else {
        panic!("middle MIR block was not a table");
    };
    assert!(matches!(blocks.next(), Some(MirBlock::Paragraph(_))));
    assert!(blocks.next().is_none());

    let (layout, width, grid, _, header, rows, _) = table.into_parts();
    assert_eq!(layout, super::WordTableLayout::Fixed);
    let super::WordTableWidth::Twips(width) = width else {
        panic!("fixed MIR table width was not in twips");
    };
    assert_eq!(width.value(), 4_320);
    let (columns, row_count, occupancy) = grid.into_parts();
    assert_eq!(row_count, 2);
    assert_eq!(occupancy.len(), 6);
    assert_eq!(
        columns
            .into_iter()
            .map(|column| {
                let super::WordTableWidth::Twips(width) = column else {
                    panic!("fixed MIR grid column was not in twips");
                };
                width.value()
            })
            .collect::<Vec<_>>(),
        [1_440, 1_440, 1_440]
    );
    let (header_cells, _, _, _) = header.expect("MIR header row").into_parts();
    assert_eq!(header_cells.len(), 3);
    for cell in header_cells {
        let (width, grid_span, vertical_merge, _, _, blocks, _) = cell.into_parts();
        let Some(super::WordTableWidth::Twips(width)) = width else {
            panic!("fixed MIR table cell width was not in twips");
        };
        assert_eq!(width.value(), 1_440);
        assert_eq!(grid_span.get(), 1);
        assert_eq!(vertical_merge, super::WordVerticalMerge::None);
        let mut blocks = blocks;
        let super::Block::Paragraph(paragraph) =
            blocks.pop().expect("legacy table cell has one block")
        else {
            panic!("legacy table cell did not lower to one paragraph");
        };
        assert_eq!(paragraph.into_parts().4, ParagraphSyntaxOrigin::TableCell);
    }
    assert_eq!(rows.len(), 1);
}

#[test]
fn complex_table_width_intents_survive_hir_and_normalize_in_mir() {
    let source = concat!(
        "@table(layout: .autofit, width: 75%, columns: [.auto, 1in, 25%]) {\n",
        "  @row { @cell(column_span: 2)[mixed] @cell[percent] }\n",
        "}\n",
    );

    let blocks = first_hir_story_blocks(lower_hir(source));
    let Some(hir::Block::Table(table)) = blocks.into_iter().next() else {
        panic!("HIR block was not a table");
    };
    let (layout, width, columns, _, _, _, _) = table.into_parts();
    assert_eq!(layout, Some(hir::TableLayout::Autofit));
    assert_eq!(
        width,
        Some(hir::TableWidth::Percent {
            numerator: 75,
            denominator: 1,
        })
    );
    assert!(matches!(columns[0], hir::TableWidth::Auto));
    let hir::TableWidth::Absolute(absolute) = columns[1] else {
        panic!("second HIR column was not absolute");
    };
    assert_eq!(absolute.into_parts(), (1, 1, hir::LengthUnit::Inches));
    assert_eq!(
        columns[2],
        hir::TableWidth::Percent {
            numerator: 25,
            denominator: 1,
        }
    );

    let mir = lower_mir(source);
    let super::DocumentParts { stories, .. } = mir.into_parts();
    let Some(MirBlock::Table(table)) = main_mir_story_blocks(stories).into_iter().next() else {
        panic!("MIR block was not a table");
    };
    let (layout, width, grid, _, _, rows, _) = table.into_parts();
    assert_eq!(layout, super::WordTableLayout::Autofit);
    let super::WordTableWidth::Percent(width) = width else {
        panic!("MIR table width was not a percentage");
    };
    assert_eq!(width.value(), 3_750);
    let (columns, row_count, occupancy) = grid.into_parts();
    assert_eq!(row_count, 1);
    assert_eq!(occupancy.len(), 3);
    assert!(matches!(columns[0], super::WordTableWidth::Auto));
    let super::WordTableWidth::Twips(absolute) = columns[1] else {
        panic!("second MIR column was not in twips");
    };
    assert_eq!(absolute.value(), 1_440);
    let super::WordTableWidth::Percent(percent) = columns[2] else {
        panic!("third MIR column was not a percentage");
    };
    assert_eq!(percent.value(), 1_250);

    let (cells, _, _, _) = rows.into_iter().next().expect("one MIR row").into_parts();
    assert_eq!(cells.len(), 2);
    let (mixed_width, mixed_span, _, _, _, _, _) = cells.into_iter().next().unwrap().into_parts();
    assert_eq!(mixed_width, None);
    assert_eq!(mixed_span.get(), 2);
}

#[test]
fn typed_fields_lower_without_fabricated_cached_results() {
    let source = concat!(
        "@p [@word.page() / @word.pages()]\n",
        "@word.toc(levels: 1..=3, include_page_numbers: true, hyperlinks: true)\n",
    );
    let mir = lower_mir(source);
    let super::DocumentParts { stories, .. } = mir.into_parts();
    let mut blocks = main_mir_story_blocks(stories).into_iter();
    let Some(MirBlock::Paragraph(inline)) = blocks.next() else {
        panic!("inline fields did not lower to a paragraph");
    };
    let (runs, _, _, _, _) = inline.into_parts();
    let inline_fields: Vec<_> = runs
        .into_iter()
        .filter_map(|run| match run.into_parts().0 {
            super::RunContent::Field(field) => Some(field.into_parts()),
            super::RunContent::Text { .. }
            | super::RunContent::NoteReference(_)
            | super::RunContent::Break(_)
            | super::RunContent::Tab
            | super::RunContent::Symbol(_)
            | super::RunContent::Drawing(_)
            | super::RunContent::Math(_) => None,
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
    let (runs, _, _, _, _) = toc.into_parts();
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

fn first_hir_story_blocks(document: hir::Document) -> Vec<hir::Block> {
    let hir::DocumentParts {
        sections, flows, ..
    } = document.into_parts();
    let (flow, _, _, _, _) = sections
        .into_iter()
        .next()
        .expect("one implicit HIR section")
        .into_parts();
    flows
        .into_flows()
        .into_iter()
        .nth(flow.index())
        .expect("section flow exists")
        .into_parts()
        .0
}

fn main_mir_story_blocks(stories: super::StoryArena) -> Vec<MirBlock> {
    let (main, stories) = stories.into_stories();
    stories
        .into_iter()
        .nth(main.index())
        .expect("main MIR story exists")
        .into_parts()
        .1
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
        parse.data_stores().collect(),
    )
    .lower()
    .expect("valid heading desugars");
    CoreLower::new(core)
        .lower()
        .expect("valid references lower to HIR")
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
