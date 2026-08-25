use crate::diagnostic::Diagnostic;
use crate::lir::{PackagePlan, Paragraph, Run, Text, WordDocument};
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
            let (mir_runs, origin, syntax) = paragraph.into_parts();
            let mut runs = Vec::new();
            for mir_run in mir_runs {
                let (text, properties, provenance, run_origin) = mir_run.into_parts();
                match Text::new(text) {
                    Ok(text) => {
                        let mut run = Run::from_source(text, run_origin);
                        if properties.is_bold() {
                            run = run.with_bold();
                        }
                        if properties.is_italic() {
                            run = run.with_italic();
                        }
                        runs.push(run);
                    }
                    Err(error) => {
                        let character_length = error.character().len_utf8();
                        if let Some(span) =
                            provenance.source_span(error.byte_index(), character_length)
                        {
                            diagnostics
                                .push(Diagnostic::invalid_xml_character(error.character(), span));
                        } else {
                            diagnostics.push(Diagnostic::internal_invariant(
                                "text provenance did not cover an invalid XML character",
                                run_origin.unwrap_or(origin),
                            ));
                        }
                    }
                }
            }
            if runs.is_empty() {
                runs.push(Run::from_source(Text::empty(), Some(origin)));
            }
            paragraphs.push(Paragraph::from_source(runs, origin, syntax));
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
