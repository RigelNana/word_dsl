use std::error::Error;
use std::fmt::Write as _;
use std::io::{self, Cursor, Read};

use ooxmlsdk::parts::wordprocessing_document::WordprocessingDocument;
use quick_xml::Reader;
use quick_xml::events::Event;
use word_dsl::{
    AssetStore, BuildError, Compiler, DecimalValue, DiagnosticCode, Emitter, InputJsonError,
    InputValue, InputValues, PackagePlan, Paragraph, SourceFile, Text, WordDocument,
};
use zip::ZipArchive;

const TEST_PNG: &[u8] = include_bytes!("assets/pixel.png");
const TEST_JPEG: &[u8] = include_bytes!("assets/pixel.jpg");

#[path = "compiler/bookmarks.rs"]
mod bookmarks;
#[path = "compiler/breaks_and_links.rs"]
mod breaks_and_links;
#[path = "compiler/callables.rs"]
mod callables;
#[path = "compiler/comments.rs"]
mod comments;
#[path = "compiler/content_controls.rs"]
mod content_controls;
#[path = "compiler/fields.rs"]
mod fields;
#[path = "compiler/foundation.rs"]
mod foundation;
#[path = "compiler/images.rs"]
mod images;
#[path = "compiler/notes.rs"]
mod notes;
#[path = "compiler/numbering.rs"]
mod numbering;
#[path = "compiler/paragraphs.rs"]
mod paragraphs;
#[path = "compiler/parameters.rs"]
mod parameters;
#[path = "compiler/prose.rs"]
mod prose;
#[path = "compiler/revisions.rs"]
mod revisions;
#[path = "compiler/sections.rs"]
mod sections;
#[path = "compiler/structure.rs"]
mod structure;
#[path = "compiler/styles.rs"]
mod styles;
#[path = "compiler/tables.rs"]
mod tables;
#[path = "compiler/textboxes.rs"]
mod textboxes;
#[path = "compiler/v029_academic_layout.rs"]
mod v029_academic_layout;
#[path = "compiler/v030_east_asia_typography.rs"]
mod v030_east_asia_typography;
#[path = "compiler/v031_math.rs"]
mod v031_math;
#[path = "compiler/v032_modules.rs"]
mod v032_modules;
#[path = "compiler/v033_bib_and_captions.rs"]
mod v033_bib_and_captions;
#[path = "compiler/v034_prose_style.rs"]
mod v034_prose_style;
#[path = "compiler/v035_table_styles_and_code.rs"]
mod v035_table_styles_and_code;

#[derive(Debug, Eq, PartialEq)]
struct ObservedRun {
    text: String,
    bold: bool,
    italic: bool,
    preserves_space: bool,
}

struct CompiledDocx {
    bytes: Vec<u8>,
    main_document_xml: String,
}

impl CompiledDocx {
    fn compile(source: &str) -> Result<Self, Box<dyn Error>> {
        let bytes = Compiler::new()
            .build(source, Cursor::new(Vec::new()))?
            .into_output()
            .into_inner();
        let mut archive = ZipArchive::new(Cursor::new(bytes.as_slice()))?;
        let main_document_xml = {
            let mut part = archive.by_name("word/document.xml")?;
            let mut xml = String::new();
            part.read_to_string(&mut xml)?;
            xml
        };
        Ok(Self {
            bytes,
            main_document_xml,
        })
    }

    fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    fn main_document_xml(&self) -> &str {
        &self.main_document_xml
    }

    fn paragraph_texts(&self) -> Result<Vec<String>, Box<dyn Error>> {
        let mut reader = Reader::from_str(&self.main_document_xml);
        let mut in_text = false;
        let mut paragraphs = Vec::new();
        loop {
            match reader.read_event()? {
                Event::Start(start) if start.name().as_ref() == "w:t" => in_text = true,
                Event::Text(text) if in_text => paragraphs.push(text.as_ref().to_owned()),
                Event::End(end) if end.name().as_ref() == "w:t" => in_text = false,
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(paragraphs)
    }

    fn runs(&self) -> Result<Vec<ObservedRun>, Box<dyn Error>> {
        let mut reader = Reader::from_str(&self.main_document_xml);
        let mut current = None;
        let mut runs = Vec::new();
        loop {
            match reader.read_event()? {
                Event::Start(start) if start.name().as_ref() == "w:r" => {
                    current = Some(ObservedRun {
                        text: String::new(),
                        bold: false,
                        italic: false,
                        preserves_space: false,
                    });
                }
                Event::Empty(element) if element.name().as_ref() == "w:b" => {
                    if let Some(run) = &mut current {
                        run.bold = true;
                    }
                }
                Event::Empty(element) if element.name().as_ref() == "w:i" => {
                    if let Some(run) = &mut current {
                        run.italic = true;
                    }
                }
                Event::Start(start) if start.name().as_ref() == "w:t" => {
                    if let Some(run) = &mut current {
                        run.preserves_space =
                            start.attributes_raw().contains("xml:space=\"preserve\"");
                    }
                }
                Event::Text(text) => {
                    if let Some(run) = &mut current {
                        run.text.push_str(text.as_ref());
                    }
                }
                Event::End(end) if end.name().as_ref() == "w:r" => {
                    if let Some(run) = current.take() {
                        runs.push(run);
                    }
                }
                Event::Eof => break,
                _ => {}
            }
        }
        Ok(runs)
    }
}

fn zip_entry_text(bytes: &[u8], name: &str) -> Result<String, Box<dyn Error>> {
    let mut archive = ZipArchive::new(Cursor::new(bytes))?;
    let mut entry = archive.by_name(name)?;
    let mut text = String::new();
    entry.read_to_string(&mut text)?;
    Ok(text)
}
