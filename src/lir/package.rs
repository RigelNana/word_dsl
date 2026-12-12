use super::*;

mod part;
mod relationship;
pub(crate) use part::{ContentType, Part, PartBody, PartKind, PartName, WordCustomXmlProperties};
pub(crate) use relationship::{Relationship, RelationshipSource, RelationshipTarget};
const MAIN_DOCUMENT_NAME: PartName = PartName::new("/word/document.xml", "word/document.xml");
const MAIN_DOCUMENT_CONTENT_TYPE: ContentType = ContentType::new(
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml",
);
const STYLES_NAME: PartName = PartName::new("/word/styles.xml", "word/styles.xml");
const STYLES_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml");
const THEME_NAME: PartName = PartName::new("/word/theme/theme1.xml", "word/theme/theme1.xml");
const THEME_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.theme+xml");
const NUMBERING_NAME: PartName = PartName::new("/word/numbering.xml", "word/numbering.xml");
const NUMBERING_CONTENT_TYPE: ContentType = ContentType::new(
    "application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml",
);
const SETTINGS_NAME: PartName = PartName::new("/word/settings.xml", "word/settings.xml");
const SETTINGS_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml");
const CORE_PROPERTIES_NAME: PartName = PartName::new("/docProps/core.xml", "docProps/core.xml");
const CORE_PROPERTIES_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-package.core-properties+xml");
const HEADER_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml");
const FOOTER_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml");
const FOOTNOTES_NAME: PartName = PartName::new("/word/footnotes.xml", "word/footnotes.xml");
const FOOTNOTES_CONTENT_TYPE: ContentType = ContentType::new(
    "application/vnd.openxmlformats-officedocument.wordprocessingml.footnotes+xml",
);
const ENDNOTES_NAME: PartName = PartName::new("/word/endnotes.xml", "word/endnotes.xml");
const ENDNOTES_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.wordprocessingml.endnotes+xml");
const COMMENTS_NAME: PartName = PartName::new("/word/comments.xml", "word/comments.xml");
const COMMENTS_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.wordprocessingml.comments+xml");
const CUSTOM_XML_ITEM_CONTENT_TYPE: ContentType = ContentType::new("application/xml");
const CUSTOM_XML_PROPERTIES_CONTENT_TYPE: ContentType =
    ContentType::new("application/vnd.openxmlformats-officedocument.customXmlProperties+xml");

pub(crate) struct SourcePackageParts {
    pub(crate) document: WordDocument,
    pub(crate) styles: Option<WordStyles>,
    pub(crate) theme: Option<WordTheme>,
    pub(crate) numbering: Option<WordNumbering>,
    pub(crate) settings: Option<WordSettings>,
    pub(crate) core_properties: Option<CoreProperties>,
    pub(crate) footnotes: Option<WordNotes>,
    pub(crate) endnotes: Option<WordNotes>,
    pub(crate) comments: Option<WordComments>,
    pub(crate) header_footers: Vec<HeaderFooterPart>,
    pub(crate) images: Vec<WordImage>,
    pub(crate) custom_xml: Vec<WordCustomXmlStore>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct ImageRelationshipId {
    source: PartId,
    image: ImageHandle,
    relationship_id: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct HyperlinkRelationshipId {
    source: PartId,
    url: Text,
    relationship_id: u32,
}

/// A complete, validated plan for one minimal Word Transitional package.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PackagePlan {
    parts: Vec<Part>,
    relationships: Vec<Relationship>,
    header_footer_relationship_ids: Vec<u32>,
    image_relationship_ids: Vec<ImageRelationshipId>,
    hyperlink_relationship_ids: Vec<HyperlinkRelationshipId>,
    custom_xml_item_part_ids: Vec<PartId>,
    origin: Option<PackageSourceOrigin>,
}

impl PackagePlan {
    /// Creates a package with one main document part and its required root relationship.
    pub fn new(document: WordDocument) -> Self {
        let document_id = PartId::from_index(0);
        Self {
            parts: vec![Part::main_document(document)],
            relationships: vec![Relationship::office_document(document_id)],
            origin: None,
            header_footer_relationship_ids: Vec::new(),
            image_relationship_ids: Vec::new(),
            hyperlink_relationship_ids: Vec::new(),
            custom_xml_item_part_ids: Vec::new(),
        }
    }

    pub(crate) fn from_source(
        source: SourcePackageParts,
        origin: SourceSpan,
        syntax: DocumentSyntaxOrigin,
    ) -> Self {
        let SourcePackageParts {
            document,
            styles,
            theme,
            numbering,
            settings,
            core_properties,
            header_footers,
            footnotes,
            endnotes,
            comments,
            images,
            custom_xml,
        } = source;
        let document_images: Vec<_> = document.image_handles().collect();
        let document_hyperlinks = document.external_hyperlinks();
        let header_footer_images: Vec<Vec<_>> = header_footers
            .iter()
            .map(|part| part.image_handles().collect())
            .collect();
        let header_footer_hyperlinks: Vec<Vec<_>> = header_footers
            .iter()
            .map(HeaderFooterPart::external_hyperlinks)
            .collect();
        let document_id = PartId::from_index(0);
        let mut parts = vec![Part::main_document(document)];
        let mut relationships = vec![Relationship::office_document(document_id)];
        if let Some(theme) = theme {
            let theme_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::theme(theme));
            relationships.push(Relationship::theme(document_id, theme_id));
        }
        if let Some(styles) = styles {
            let styles_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::styles(styles));
            relationships.push(Relationship::styles(document_id, styles_id));
        }
        if let Some(numbering) = numbering {
            let numbering_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::numbering(numbering));
            relationships.push(Relationship::numbering(document_id, numbering_id));
        }
        if let Some(settings) = settings {
            let settings_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::settings(settings));
            relationships.push(Relationship::settings(document_id, settings_id));
        }
        if let Some(core_properties) = core_properties {
            let core_properties_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::core_properties(core_properties));
            relationships.push(Relationship::core_properties(core_properties_id));
        }
        let mut auxiliary_story_image_uses = Vec::new();
        let mut auxiliary_story_hyperlink_uses = Vec::new();
        if let Some(footnotes) = footnotes {
            debug_assert_eq!(footnotes.kind(), WordNoteKind::Footnote);
            let images = footnotes.image_handles().collect();
            let hyperlinks = footnotes.external_hyperlinks();
            let footnotes_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::footnotes(footnotes));
            relationships.push(Relationship::footnotes(document_id, footnotes_id));
            auxiliary_story_image_uses.push((footnotes_id, images));
            auxiliary_story_hyperlink_uses.push((footnotes_id, hyperlinks));
        }
        if let Some(endnotes) = endnotes {
            debug_assert_eq!(endnotes.kind(), WordNoteKind::Endnote);
            let images = endnotes.image_handles().collect();
            let hyperlinks = endnotes.external_hyperlinks();
            let endnotes_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::endnotes(endnotes));
            relationships.push(Relationship::endnotes(document_id, endnotes_id));
            auxiliary_story_image_uses.push((endnotes_id, images));
            auxiliary_story_hyperlink_uses.push((endnotes_id, hyperlinks));
        }
        if let Some(comments) = comments {
            let images = comments.image_handles().collect();
            let hyperlinks = comments.external_hyperlinks();
            let comments_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::comments(comments));
            relationships.push(Relationship::comments(document_id, comments_id));
            auxiliary_story_image_uses.push((comments_id, images));
            auxiliary_story_hyperlink_uses.push((comments_id, hyperlinks));
        }

        let mut header_count = 0;
        let mut footer_count = 0;
        let mut header_footer_part_ids = Vec::with_capacity(header_footers.len());
        let mut header_footer_relationship_ids = Vec::with_capacity(header_footers.len());
        for part in header_footers {
            let part_id = PartId::from_index(parts.len() as u32);
            let relationship_id = relationships
                .iter()
                .filter(|relationship| {
                    relationship.source() == RelationshipSource::Part(document_id)
                })
                .count() as u32
                + 1;
            match part.kind() {
                HeaderFooterKind::Header => {
                    relationships.push(Relationship::header(document_id, part_id));
                    parts.push(Part::header(header_count, part));
                    header_count += 1;
                }
                HeaderFooterKind::Footer => {
                    relationships.push(Relationship::footer(document_id, part_id));
                    parts.push(Part::footer(footer_count, part));
                    footer_count += 1;
                }
            }
            header_footer_part_ids.push(part_id);
            header_footer_relationship_ids.push(relationship_id);
        }

        let mut image_part_ids = Vec::with_capacity(images.len());
        for (index, image) in images.into_iter().enumerate() {
            let image_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::image(index, image));
            image_part_ids.push(image_id);
        }
        let mut custom_xml_item_part_ids = Vec::with_capacity(custom_xml.len());
        for (index, store) in custom_xml.into_iter().enumerate() {
            let item_id = store.item_id().to_owned();
            let schema_refs = store.schema_refs().to_vec();
            let item_part_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::custom_xml_item(index, store));
            relationships.push(Relationship::custom_xml(document_id, item_part_id));
            custom_xml_item_part_ids.push(item_part_id);
            let properties_part_id = PartId::from_index(parts.len() as u32);
            parts.push(Part::custom_xml_properties(index, item_id, schema_refs));
            relationships.push(Relationship::custom_xml_properties(
                item_part_id,
                properties_part_id,
            ));
        }
        let mut image_relationship_ids = Vec::new();
        let uses = std::iter::once((document_id, document_images))
            .chain(
                header_footer_part_ids
                    .iter()
                    .copied()
                    .zip(header_footer_images),
            )
            .chain(auxiliary_story_image_uses);
        for (source, image_handles) in uses {
            for image in image_handles {
                if image_relationship_ids
                    .iter()
                    .any(|entry: &ImageRelationshipId| {
                        entry.source == source && entry.image == image
                    })
                {
                    continue;
                }
                let relationship_id = relationships
                    .iter()
                    .filter(|relationship| {
                        relationship.source() == RelationshipSource::Part(source)
                    })
                    .count() as u32
                    + 1;
                relationships.push(Relationship::image(source, image_part_ids[image.index()]));
                image_relationship_ids.push(ImageRelationshipId {
                    source,
                    image,
                    relationship_id,
                });
            }
        }
        let mut hyperlink_relationship_ids = Vec::new();
        let hyperlink_uses = std::iter::once((document_id, document_hyperlinks))
            .chain(
                header_footer_part_ids
                    .into_iter()
                    .zip(header_footer_hyperlinks),
            )
            .chain(auxiliary_story_hyperlink_uses);
        for (source, urls) in hyperlink_uses {
            for url in urls {
                if hyperlink_relationship_ids
                    .iter()
                    .any(|entry: &HyperlinkRelationshipId| {
                        entry.source == source && entry.url == url
                    })
                {
                    continue;
                }
                let relationship_id = relationships
                    .iter()
                    .filter(|relationship| {
                        relationship.source() == RelationshipSource::Part(source)
                    })
                    .count() as u32
                    + 1;
                relationships.push(Relationship::hyperlink(source, url.clone()));
                hyperlink_relationship_ids.push(HyperlinkRelationshipId {
                    source,
                    url,
                    relationship_id,
                });
            }
        }
        Self {
            parts,
            relationships,
            header_footer_relationship_ids,
            image_relationship_ids,
            hyperlink_relationship_ids,
            custom_xml_item_part_ids,
            origin: Some(PackageSourceOrigin {
                span: origin,
                syntax,
            }),
        }
    }

    /// Returns the originating DSL range for compiler-generated packages.
    pub const fn origin(&self) -> Option<SourceSpan> {
        match self.origin {
            Some(origin) => Some(origin.span),
            None => None,
        }
    }

    /// Returns whether the source omitted its outer `document` construct.
    pub const fn source_used_implicit_document(&self) -> bool {
        matches!(
            self.origin,
            Some(PackageSourceOrigin {
                syntax: DocumentSyntaxOrigin::Implicit,
                ..
            })
        )
    }

    pub(crate) fn parts(&self) -> &[Part] {
        &self.parts
    }

    pub(crate) fn relationships_from(
        &self,
        source: RelationshipSource,
    ) -> impl Iterator<Item = &Relationship> {
        self.relationships
            .iter()
            .filter(move |relationship| relationship.source() == source)
    }

    pub(crate) fn part(&self, id: PartId) -> &Part {
        &self.parts[id.index()]
    }

    pub(crate) const fn main_document_id(&self) -> PartId {
        PartId::from_index(0)
    }

    pub(crate) fn header_footer_relationship_id(&self, handle: HeaderFooterHandle) -> u32 {
        self.header_footer_relationship_ids[handle.index()]
    }

    pub(crate) fn image_relationship_id(&self, source: PartId, image: ImageHandle) -> u32 {
        self.image_relationship_ids
            .iter()
            .find(|entry| entry.source == source && entry.image == image)
            .expect("every emitted image must have a relationship from its owning story")
            .relationship_id
    }

    pub(crate) fn hyperlink_relationship_id(&self, source: PartId, url: &Text) -> u32 {
        self.hyperlink_relationship_ids
            .iter()
            .find(|entry| entry.source == source && entry.url == *url)
            .expect(
                "every emitted external hyperlink must have a relationship from its owning story",
            )
            .relationship_id
    }

    /// Returns the item GUID of the custom XML store at the given handle.
    pub(crate) fn custom_xml_item_id(&self, handle: WordCustomXmlStoreHandle) -> &str {
        let part = &self.parts[self.custom_xml_item_part_ids[handle.index()].index()];
        match part.body() {
            PartBody::CustomXmlItem(store) => store.item_id(),
            _ => unreachable!("custom XML handles reference item parts"),
        }
    }

    pub(crate) fn opc_part_count(&self) -> usize {
        let rels_parts = self
            .parts
            .iter()
            .enumerate()
            .filter(|(index, _)| {
                self.relationships_from(RelationshipSource::Part(PartId::from_index(*index as u32)))
                    .next()
                    .is_some()
            })
            .count();
        self.parts.len() + rels_parts + 2
    }

    pub(crate) fn math_font(&self) -> &str {
        self.parts
            .iter()
            .find_map(|part| match part.body() {
                PartBody::Settings(settings) => settings.math().map(|math| math.font.as_str()),
                _ => None,
            })
            .unwrap_or("Cambria Math")
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct PackageSourceOrigin {
    span: SourceSpan,
    syntax: DocumentSyntaxOrigin,
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct PartId(u32);

impl PartId {
    pub(crate) const fn from_index(index: u32) -> Self {
        Self(index)
    }

    const fn index(self) -> usize {
        self.0 as usize
    }
}
