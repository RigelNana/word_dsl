use super::{Block, Inline, SurfaceDesugar};
use crate::source::{DocumentSyntaxOrigin, ParagraphSyntaxOrigin};
use crate::syntax::Parse;

#[test]
fn prose_desugars_with_segmented_source_provenance() {
    let source = "第一行\n\\paragraph [literal]\n";
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty());
    let Some(document) = parse.document() else {
        panic!("valid prose source had no document node");
    };

    let document = SurfaceDesugar::new(document).lower();
    let (section, document_origin, document_syntax) = document.into_parts();
    assert_eq!(document_syntax, DocumentSyntaxOrigin::Implicit);
    assert_eq!(
        (document_origin.start(), document_origin.end()),
        (0, source.len() as u32)
    );

    let (blocks, section_origin) = section.into_parts();
    assert_eq!(section_origin, document_origin);
    assert_eq!(blocks.len(), 1);
    let Block::Paragraph(paragraph) = blocks.into_iter().next().expect("one block");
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

    let document = SurfaceDesugar::new(document).lower();
    let (section, _, document_syntax) = document.into_parts();
    assert_eq!(document_syntax, DocumentSyntaxOrigin::Explicit);
    let (blocks, _) = section.into_parts();
    let Some(Block::Paragraph(paragraph)) = blocks.into_iter().next() else {
        panic!("explicit document had no paragraph");
    };
    let (_, _, paragraph_syntax) = paragraph.into_parts();
    assert_eq!(paragraph_syntax, ParagraphSyntaxOrigin::Explicit);
}
