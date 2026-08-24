use crate::diagnostic::Diagnostic;
use crate::lir::{PackagePlan, Paragraph, Text, WordDocument};
use crate::mir;

pub(crate) struct MirLower {
    document: mir::Document,
}

impl MirLower {
    pub(crate) const fn new(document: mir::Document) -> Self {
        Self { document }
    }

    pub(crate) fn lower(self) -> Result<PackagePlan, Vec<Diagnostic>> {
        let (section, document_origin, document_syntax) = self.document.into_parts();
        let (story, _section_origin) = section.into_parts();
        let mut paragraphs = Vec::new();
        let mut diagnostics = Vec::new();

        for paragraph in story.into_paragraphs() {
            let (text, origin, text_provenance, syntax) = paragraph.into_parts();
            match Text::new(text) {
                Ok(text) => paragraphs.push(Paragraph::from_source(text, origin, syntax)),
                Err(error) => {
                    let character_length = error.character().len_utf8();
                    if let Some(span) =
                        text_provenance.source_span(error.byte_index(), character_length)
                    {
                        diagnostics
                            .push(Diagnostic::invalid_xml_character(error.character(), span));
                    } else {
                        diagnostics.push(Diagnostic::internal_invariant(
                            "text provenance did not cover an invalid XML character",
                            origin,
                        ));
                    }
                }
            }
        }

        if diagnostics.is_empty() {
            Ok(PackagePlan::from_source(
                WordDocument::from_paragraphs(paragraphs),
                document_origin,
                document_syntax,
            ))
        } else {
            Err(diagnostics)
        }
    }
}
