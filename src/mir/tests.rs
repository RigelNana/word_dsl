use crate::core::SurfaceDesugar;
use crate::hir::{self, Block, CoreLower, ListKind, ParagraphRole};
use crate::source::{HeadingSyntaxOrigin, ListSyntaxOrigin, ParagraphSyntaxOrigin};
use crate::syntax::Parse;

use super::{BuiltinParagraphStyle, HirLower};

#[test]
fn heading_role_normalizes_to_mir_paragraph_properties() {
    let hir = lower_hir("## Typed heading\n");
    let (paragraphs, _, _, _) = hir.into_parts();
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

    let mir = HirLower::new(lower_hir("## Typed heading\n")).lower();
    let (section, styles, _, _, _) = mir.into_parts();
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
    let (blocks, _, _, _) = hir.into_parts();
    assert_eq!(blocks.len(), 2);
    let Block::List(unordered) = blocks.into_iter().next().expect("unordered HIR list") else {
        panic!("first HIR block was not a list");
    };
    let (kind, start, items, _, syntax) = unordered.into_parts();
    assert_eq!(kind, ListKind::Unordered);
    assert_eq!(start.value(), 1);
    assert_eq!(items.len(), 2);
    assert_eq!(syntax, ListSyntaxOrigin::Markdown);

    let mir = HirLower::new(lower_hir("- first\n- second\n3. third\n1. fourth\n")).lower();
    let (section, _, numbering, _, _) = mir.into_parts();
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

fn lower_hir(source: &str) -> hir::Document {
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let surface = parse.document().expect("valid source has a document");
    let core = SurfaceDesugar::new(surface)
        .lower()
        .expect("valid heading desugars");
    CoreLower::new(core).lower()
}
