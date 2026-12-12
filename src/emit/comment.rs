use super::*;

impl<W: Write + Seek> Emitter<W> {
    pub(super) fn write_comments(
        archive: &mut ZipWriter<W>,
        package: &PackagePlan,
        source: PartId,
        comments: &WordComments,
    ) -> Result<(), EmitError> {
        let mut xml = Writer::new(archive);
        Self::write_declaration(&mut xml)?;

        let mut root = BytesStart::new("w:comments");
        root.push_attribute(("xmlns:w", WORDPROCESSINGML_NAMESPACE));
        let mut mce = MceNamespaces::default();
        for comment in comments.comments() {
            mce.extend(blocks_mce_namespaces(comment.blocks()));
        }
        let has_images = comments
            .comments()
            .iter()
            .flat_map(|comment| comment.blocks())
            .any(Self::block_has_images);
        let has_textboxes = comments
            .comments()
            .iter()
            .flat_map(|comment| comment.blocks())
            .any(Self::block_has_textbox);
        let has_math = comments
            .comments()
            .iter()
            .flat_map(|comment| comment.blocks())
            .any(Self::block_has_math);
        let has_external_hyperlinks = comments
            .comments()
            .iter()
            .flat_map(|comment| comment.blocks())
            .any(Self::block_has_external_hyperlinks);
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

        for comment in comments.comments() {
            let id = comment.id().value().to_string();
            let mut element = BytesStart::new("w:comment");
            element.push_attribute(("w:id", id.as_str()));
            element.push_attribute(("w:author", comment.author().as_str()));
            if let Some(initials) = comment.initials() {
                element.push_attribute(("w:initials", initials.as_str()));
            }
            xml.write_event(Event::Start(element))?;
            Self::write_document_blocks(&mut xml, package, source, comment.blocks())?;
            xml.write_event(Event::End(BytesEnd::new("w:comment")))?;
        }

        xml.write_event(Event::End(BytesEnd::new("w:comments")))?;
        Ok(())
    }
}
