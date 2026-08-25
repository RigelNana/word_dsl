use crate::core::SurfaceDesugar;
use crate::hir::{self, CoreLower, ParagraphRole};
use crate::source::{HeadingSyntaxOrigin, ParagraphSyntaxOrigin};
use crate::syntax::Parse;

use super::{BuiltinParagraphStyle, HirLower};

#[test]
fn heading_role_normalizes_to_mir_paragraph_properties() {
    let hir = lower_hir("## Typed heading\n");
    let (paragraphs, _, _, _) = hir.into_parts();
    let (_, role, _, syntax) = paragraphs
        .into_iter()
        .next()
        .expect("heading lowers to one HIR paragraph")
        .into_parts();
    let ParagraphRole::Heading(level) = role else {
        panic!("heading lost its HIR paragraph role");
    };
    assert_eq!(level.value(), 2);
    assert_eq!(
        syntax,
        ParagraphSyntaxOrigin::Heading(HeadingSyntaxOrigin::Markdown)
    );

    let mir = HirLower::new(lower_hir("## Typed heading\n")).lower();
    let (section, styles, _, _) = mir.into_parts();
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

fn lower_hir(source: &str) -> hir::Document {
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let surface = parse.document().expect("valid source has a document");
    let core = SurfaceDesugar::new(surface)
        .lower()
        .expect("valid heading desugars");
    CoreLower::new(core).lower()
}
