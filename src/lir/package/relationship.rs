use super::*;
const OFFICE_DOCUMENT_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";
const STYLES_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/styles";
const THEME_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/theme";
const NUMBERING_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/numbering";
const SETTINGS_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/settings";
const HEADER_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header";
const FOOTER_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer";
const FOOTNOTES_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes";
const ENDNOTES_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes";
const COMMENTS_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments";
const IMAGE_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/image";
const HYPERLINK_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/hyperlink";
const CUSTOM_XML_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXml";
const CUSTOM_XML_PROPERTIES_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/customXmlProps";
const CORE_PROPERTIES_RELATIONSHIP_TYPE: &str =
    "http://schemas.openxmlformats.org/package/2006/relationships/metadata/core-properties";
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RelationshipSource {
    PackageRoot,
    Part(PartId),
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum RelationshipKind {
    OfficeDocument,
    Styles,
    Theme,
    Numbering,
    Header,
    Footer,
    Footnotes,
    Endnotes,
    Comments,
    Image,
    Hyperlink,
    Settings,
    CoreProperties,
    CustomXml,
    CustomXmlProperties,
}
impl RelationshipKind {
    pub(crate) const fn type_uri(self) -> &'static str {
        match self {
            Self::OfficeDocument => OFFICE_DOCUMENT_RELATIONSHIP_TYPE,
            Self::Styles => STYLES_RELATIONSHIP_TYPE,
            Self::Theme => THEME_RELATIONSHIP_TYPE,
            Self::Numbering => NUMBERING_RELATIONSHIP_TYPE,
            Self::Header => HEADER_RELATIONSHIP_TYPE,
            Self::Footer => FOOTER_RELATIONSHIP_TYPE,
            Self::Footnotes => FOOTNOTES_RELATIONSHIP_TYPE,
            Self::Endnotes => ENDNOTES_RELATIONSHIP_TYPE,
            Self::Comments => COMMENTS_RELATIONSHIP_TYPE,
            Self::Image => IMAGE_RELATIONSHIP_TYPE,
            Self::Hyperlink => HYPERLINK_RELATIONSHIP_TYPE,
            Self::Settings => SETTINGS_RELATIONSHIP_TYPE,
            Self::CoreProperties => CORE_PROPERTIES_RELATIONSHIP_TYPE,
            Self::CustomXml => CUSTOM_XML_RELATIONSHIP_TYPE,
            Self::CustomXmlProperties => CUSTOM_XML_PROPERTIES_RELATIONSHIP_TYPE,
        }
    }
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum RelationshipTarget {
    Internal(PartId),
    External(Text),
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Relationship {
    source: RelationshipSource,
    kind: RelationshipKind,
    target: RelationshipTarget,
}
impl Relationship {
    pub(super) const fn office_document(document: PartId) -> Self {
        Self {
            source: RelationshipSource::PackageRoot,
            kind: RelationshipKind::OfficeDocument,
            target: RelationshipTarget::Internal(document),
        }
    }

    pub(super) const fn core_properties(core_properties: PartId) -> Self {
        Self {
            source: RelationshipSource::PackageRoot,
            kind: RelationshipKind::CoreProperties,
            target: RelationshipTarget::Internal(core_properties),
        }
    }

    pub(super) const fn styles(document: PartId, styles: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Styles,
            target: RelationshipTarget::Internal(styles),
        }
    }
    pub(super) const fn theme(document: PartId, theme: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Theme,
            target: RelationshipTarget::Internal(theme),
        }
    }

    pub(super) const fn numbering(document: PartId, numbering: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Numbering,
            target: RelationshipTarget::Internal(numbering),
        }
    }
    pub(super) const fn settings(document: PartId, settings: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Settings,
            target: RelationshipTarget::Internal(settings),
        }
    }
    pub(super) const fn header(document: PartId, header: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Header,
            target: RelationshipTarget::Internal(header),
        }
    }

    pub(super) const fn footer(document: PartId, footer: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Footer,
            target: RelationshipTarget::Internal(footer),
        }
    }

    pub(super) const fn image(source: PartId, image: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(source),
            kind: RelationshipKind::Image,
            target: RelationshipTarget::Internal(image),
        }
    }

    pub(super) const fn hyperlink(source: PartId, target: Text) -> Self {
        Self {
            source: RelationshipSource::Part(source),
            kind: RelationshipKind::Hyperlink,
            target: RelationshipTarget::External(target),
        }
    }

    pub(super) const fn footnotes(document: PartId, footnotes: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Footnotes,
            target: RelationshipTarget::Internal(footnotes),
        }
    }

    pub(super) const fn endnotes(document: PartId, endnotes: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Endnotes,
            target: RelationshipTarget::Internal(endnotes),
        }
    }
    pub(super) const fn comments(document: PartId, comments: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::Comments,
            target: RelationshipTarget::Internal(comments),
        }
    }

    pub(super) const fn custom_xml(document: PartId, item: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(document),
            kind: RelationshipKind::CustomXml,
            target: RelationshipTarget::Internal(item),
        }
    }

    pub(super) const fn custom_xml_properties(item: PartId, properties: PartId) -> Self {
        Self {
            source: RelationshipSource::Part(item),
            kind: RelationshipKind::CustomXmlProperties,
            target: RelationshipTarget::Internal(properties),
        }
    }

    pub(crate) const fn source(&self) -> RelationshipSource {
        self.source
    }

    pub(crate) const fn kind(&self) -> RelationshipKind {
        self.kind
    }

    pub(crate) const fn target(&self) -> &RelationshipTarget {
        &self.target
    }
}
