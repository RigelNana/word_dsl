use super::*;

impl<W: Write + Seek> Emitter<W> {
    pub(super) fn write_notes(
        archive: &mut ZipWriter<W>,
        package: &PackagePlan,
        source: PartId,
        notes: &WordNotes,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;

        let root_name = match notes.kind() {
            WordNoteKind::Footnote => "w:footnotes",
            WordNoteKind::Endnote => "w:endnotes",
        };
        let mut mce = MceNamespaces::default();
        for blocks in notes
            .entries()
            .iter()
            .filter_map(|entry| match entry.body() {
                WordNoteBody::Content(blocks) => Some(blocks.as_slice()),
                WordNoteBody::Separator | WordNoteBody::ContinuationSeparator => None,
            })
        {
            mce.extend(blocks_mce_namespaces(blocks));
        }
        let has_images = notes.entries().iter().any(|entry| match entry.body() {
            WordNoteBody::Content(blocks) => blocks.iter().any(Self::block_has_images),
            WordNoteBody::Separator | WordNoteBody::ContinuationSeparator => false,
        });
        let has_textboxes = notes.entries().iter().any(|entry| match entry.body() {
            WordNoteBody::Content(blocks) => blocks.iter().any(Self::block_has_textbox),
            WordNoteBody::Separator | WordNoteBody::ContinuationSeparator => false,
        });
        let has_math = notes.entries().iter().any(|entry| match entry.body() {
            WordNoteBody::Content(blocks) => blocks.iter().any(Self::block_has_math),
            WordNoteBody::Separator | WordNoteBody::ContinuationSeparator => false,
        });
        let has_external_hyperlinks = notes.entries().iter().any(|entry| match entry.body() {
            WordNoteBody::Content(blocks) => blocks.iter().any(Self::block_has_external_hyperlinks),
            WordNoteBody::Separator | WordNoteBody::ContinuationSeparator => false,
        });
        let mut root = BytesStart::new(root_name);
        root.push_attribute(("xmlns:w", WORDPROCESSINGML_NAMESPACE));
        if has_images || has_external_hyperlinks {
            root.push_attribute(("xmlns:r", OFFICE_DOCUMENT_RELATIONSHIPS_NAMESPACE));
        }
        if has_images {
            Self::write_drawing_namespaces(&mut root);
        } else if has_textboxes {
            Self::write_wordprocessing_drawing_namespaces(&mut root);
        }
        if has_textboxes {
            root.push_attribute(("xmlns:wps", WORDPROCESSING_SHAPE_NAMESPACE));
        }
        if has_math {
            root.push_attribute(("xmlns:m", OFFICE_MATH_NAMESPACE));
        }
        Self::write_mce_namespaces(&mut root, mce);
        xml.write_event(Event::Start(root))?;

        for note in notes.entries() {
            Self::write_note(&mut xml, package, source, notes.kind(), note)?;
        }

        xml.write_event(Event::End(BytesEnd::new(root_name)))?;
        Ok(())
    }

    fn write_note<T: Write>(
        xml: &mut Writer<T>,
        package: &PackagePlan,
        source: PartId,
        kind: WordNoteKind,
        note: &WordNote,
    ) -> Result<(), EmitError> {
        let element_name = match kind {
            WordNoteKind::Footnote => "w:footnote",
            WordNoteKind::Endnote => "w:endnote",
        };
        let id = note.id().value().to_string();
        let mut element = BytesStart::new(element_name);
        match note.body() {
            WordNoteBody::Separator => element.push_attribute(("w:type", "separator")),
            WordNoteBody::ContinuationSeparator => {
                element.push_attribute(("w:type", "continuationSeparator"));
            }
            WordNoteBody::Content(_) => {}
        }
        element.push_attribute(("w:id", id.as_str()));
        xml.write_event(Event::Start(element))?;

        match note.body() {
            WordNoteBody::Separator => Self::write_special_note_paragraph(xml, "w:separator")?,
            WordNoteBody::ContinuationSeparator => {
                Self::write_special_note_paragraph(xml, "w:continuationSeparator")?;
            }
            WordNoteBody::Content(blocks) => {
                let reference = crate::lir::NoteReference::new(kind, note.id());
                if let Some((DocumentBlock::Paragraph(first), remaining)) = blocks.split_first() {
                    Self::write_note_paragraph(xml, package, source, first, reference)?;
                    Self::write_document_blocks(xml, package, source, remaining)?;
                } else {
                    xml.write_event(Event::Start(BytesStart::new("w:p")))?;
                    Self::write_note_reference_marker(xml, reference)?;
                    xml.write_event(Event::End(BytesEnd::new("w:p")))?;
                    Self::write_document_blocks(xml, package, source, blocks)?;
                }
            }
        }

        xml.write_event(Event::End(BytesEnd::new(element_name)))?;
        Ok(())
    }

    fn write_special_note_paragraph<T: Write>(
        xml: &mut Writer<T>,
        marker: &str,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:p")))?;
        xml.write_event(Event::Start(BytesStart::new("w:r")))?;
        xml.write_event(Event::Empty(BytesStart::new(marker)))?;
        xml.write_event(Event::End(BytesEnd::new("w:r")))?;
        xml.write_event(Event::End(BytesEnd::new("w:p")))?;
        Ok(())
    }

    pub(super) fn write_note_reference_marker<T: Write>(
        xml: &mut Writer<T>,
        reference: crate::lir::NoteReference,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:r")))?;
        Self::write_note_reference_element(xml, reference)?;
        xml.write_event(Event::End(BytesEnd::new("w:r")))?;
        Ok(())
    }

    pub(super) fn write_note_reference_run<T: Write>(
        xml: &mut Writer<T>,
        reference: crate::lir::NoteReference,
        formatting: &Run,
    ) -> Result<(), EmitError> {
        xml.write_event(Event::Start(BytesStart::new("w:r")))?;
        Self::write_run_properties(xml, formatting)?;
        Self::write_note_reference_element(xml, reference)?;
        xml.write_event(Event::End(BytesEnd::new("w:r")))?;
        Ok(())
    }

    fn write_note_reference_element<T: Write>(
        xml: &mut Writer<T>,
        reference: crate::lir::NoteReference,
    ) -> Result<(), EmitError> {
        let name = match reference.kind() {
            WordNoteKind::Footnote => "w:footnoteReference",
            WordNoteKind::Endnote => "w:endnoteReference",
        };
        let id = reference.note().value().to_string();
        let mut element = BytesStart::new(name);
        element.push_attribute(("w:id", id.as_str()));
        xml.write_event(Event::Empty(element))?;
        Ok(())
    }
}
