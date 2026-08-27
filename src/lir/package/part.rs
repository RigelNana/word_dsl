use std::borrow::Cow;

use crate::lir::{
    CoreProperties, HeaderFooterPart, WordComments, WordCustomXmlStore, WordDocument, WordImage,
    WordNotes, WordNumbering, WordSettings, WordStyles, WordTheme,
};

use super::{
    COMMENTS_CONTENT_TYPE, COMMENTS_NAME, CORE_PROPERTIES_CONTENT_TYPE, CORE_PROPERTIES_NAME,
    CUSTOM_XML_ITEM_CONTENT_TYPE, CUSTOM_XML_PROPERTIES_CONTENT_TYPE, ENDNOTES_CONTENT_TYPE,
    ENDNOTES_NAME, FOOTER_CONTENT_TYPE, FOOTNOTES_CONTENT_TYPE, FOOTNOTES_NAME,
    HEADER_CONTENT_TYPE, MAIN_DOCUMENT_CONTENT_TYPE, MAIN_DOCUMENT_NAME, NUMBERING_CONTENT_TYPE,
    NUMBERING_NAME, SETTINGS_CONTENT_TYPE, SETTINGS_NAME, STYLES_CONTENT_TYPE, STYLES_NAME,
    THEME_CONTENT_TYPE, THEME_NAME,
};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum PartKind {
    MainDocument,
    Styles,
    Header,
    Footer,
    Footnotes,
    Endnotes,
    Comments,
    Theme,
    Numbering,
    Image,
    Settings,
    CoreProperties,
    CustomXmlItem,
    CustomXmlProperties,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct PartName {
    opc_name: Cow<'static, str>,
    zip_name: Cow<'static, str>,
}

impl PartName {
    pub(super) const fn new(opc_name: &'static str, zip_name: &'static str) -> Self {
        Self {
            opc_name: Cow::Borrowed(opc_name),
            zip_name: Cow::Borrowed(zip_name),
        }
    }

    fn image(index: usize, extension: &str) -> Self {
        let number = index + 1;
        Self {
            opc_name: Cow::Owned(format!("/word/media/image{number}.{extension}")),
            zip_name: Cow::Owned(format!("word/media/image{number}.{extension}")),
        }
    }

    fn header(index: usize) -> Self {
        let number = index + 1;
        Self {
            opc_name: Cow::Owned(format!("/word/header{number}.xml")),
            zip_name: Cow::Owned(format!("word/header{number}.xml")),
        }
    }

    fn footer(index: usize) -> Self {
        let number = index + 1;
        Self {
            opc_name: Cow::Owned(format!("/word/footer{number}.xml")),
            zip_name: Cow::Owned(format!("word/footer{number}.xml")),
        }
    }

    pub(crate) fn as_str(&self) -> &str {
        self.opc_name.as_ref()
    }

    pub(crate) fn zip_name(&self) -> &str {
        self.zip_name.as_ref()
    }

    pub(crate) fn relationships_zip_name(&self) -> String {
        let (directory, file_name) = self
            .zip_name()
            .rsplit_once('/')
            .unwrap_or(("", self.zip_name()));
        if directory.is_empty() {
            format!("_rels/{file_name}.rels")
        } else {
            format!("{directory}/_rels/{file_name}.rels")
        }
    }

    pub(crate) fn relative_target_from(&self, source: &Self) -> String {
        let source_directory = source
            .zip_name()
            .rsplit_once('/')
            .map_or("", |(directory, _)| directory);
        let mut common_depth = 0;
        for (source_component, target_component) in source_directory
            .split('/')
            .filter(|component| !component.is_empty())
            .zip(
                self.zip_name()
                    .split('/')
                    .filter(|component| !component.is_empty()),
            )
        {
            if source_component != target_component {
                break;
            }
            common_depth += 1;
        }

        let source_depth = source_directory
            .split('/')
            .filter(|component| !component.is_empty())
            .count();
        let mut relative = String::new();
        for _ in common_depth..source_depth {
            relative.push_str("../");
        }
        for (index, component) in self
            .zip_name()
            .split('/')
            .filter(|component| !component.is_empty())
            .skip(common_depth)
            .enumerate()
        {
            if index > 0 {
                relative.push('/');
            }
            relative.push_str(component);
        }
        relative
    }

    fn custom_xml_item(index: usize) -> Self {
        let number = index + 1;
        Self {
            opc_name: Cow::Owned(format!("/customXml/item{number}.xml")),
            zip_name: Cow::Owned(format!("customXml/item{number}.xml")),
        }
    }

    fn custom_xml_properties(index: usize) -> Self {
        let number = index + 1;
        Self {
            opc_name: Cow::Owned(format!("/customXml/itemProps{number}.xml")),
            zip_name: Cow::Owned(format!("customXml/itemProps{number}.xml")),
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct ContentType(&'static str);

impl ContentType {
    pub(super) const fn new(value: &'static str) -> Self {
        Self(value)
    }

    pub(crate) const fn as_str(self) -> &'static str {
        self.0
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct Part {
    kind: PartKind,
    name: PartName,
    content_type: ContentType,
    body: PartBody,
}

impl Part {
    pub(super) fn main_document(document: WordDocument) -> Self {
        Self {
            kind: PartKind::MainDocument,
            name: MAIN_DOCUMENT_NAME,
            content_type: MAIN_DOCUMENT_CONTENT_TYPE,
            body: PartBody::MainDocument(document),
        }
    }

    pub(super) fn styles(styles: WordStyles) -> Self {
        Self {
            kind: PartKind::Styles,
            name: STYLES_NAME,
            content_type: STYLES_CONTENT_TYPE,
            body: PartBody::Styles(styles),
        }
    }

    pub(super) fn theme(theme: WordTheme) -> Self {
        Self {
            kind: PartKind::Theme,
            name: THEME_NAME,
            content_type: THEME_CONTENT_TYPE,
            body: PartBody::Theme(theme),
        }
    }

    pub(super) fn numbering(numbering: WordNumbering) -> Self {
        Self {
            kind: PartKind::Numbering,
            name: NUMBERING_NAME,
            content_type: NUMBERING_CONTENT_TYPE,
            body: PartBody::Numbering(numbering),
        }
    }

    pub(super) fn settings(settings: WordSettings) -> Self {
        Self {
            kind: PartKind::Settings,
            name: SETTINGS_NAME,
            content_type: SETTINGS_CONTENT_TYPE,
            body: PartBody::Settings(settings),
        }
    }

    pub(super) fn core_properties(core_properties: CoreProperties) -> Self {
        Self {
            kind: PartKind::CoreProperties,
            name: CORE_PROPERTIES_NAME,
            content_type: CORE_PROPERTIES_CONTENT_TYPE,
            body: PartBody::CoreProperties(core_properties),
        }
    }

    pub(super) fn header(index: usize, header: HeaderFooterPart) -> Self {
        Self {
            kind: PartKind::Header,
            name: PartName::header(index),
            content_type: HEADER_CONTENT_TYPE,
            body: PartBody::Header(header),
        }
    }

    pub(super) fn footer(index: usize, footer: HeaderFooterPart) -> Self {
        Self {
            kind: PartKind::Footer,
            name: PartName::footer(index),
            content_type: FOOTER_CONTENT_TYPE,
            body: PartBody::Footer(footer),
        }
    }

    pub(super) fn footnotes(footnotes: WordNotes) -> Self {
        Self {
            kind: PartKind::Footnotes,
            name: FOOTNOTES_NAME,
            content_type: FOOTNOTES_CONTENT_TYPE,
            body: PartBody::Footnotes(footnotes),
        }
    }

    pub(super) fn endnotes(endnotes: WordNotes) -> Self {
        Self {
            kind: PartKind::Endnotes,
            name: ENDNOTES_NAME,
            content_type: ENDNOTES_CONTENT_TYPE,
            body: PartBody::Endnotes(endnotes),
        }
    }
    pub(super) fn comments(comments: WordComments) -> Self {
        Self {
            kind: PartKind::Comments,
            name: COMMENTS_NAME,
            content_type: COMMENTS_CONTENT_TYPE,
            body: PartBody::Comments(comments),
        }
    }

    pub(super) fn image(index: usize, image: WordImage) -> Self {
        let extension = image.format().extension();
        Self {
            kind: PartKind::Image,
            name: PartName::image(index, extension),
            content_type: ContentType::new(image.format().content_type()),
            body: PartBody::Image(image),
        }
    }

    pub(super) fn custom_xml_item(index: usize, store: WordCustomXmlStore) -> Self {
        Self {
            kind: PartKind::CustomXmlItem,
            name: PartName::custom_xml_item(index),
            content_type: CUSTOM_XML_ITEM_CONTENT_TYPE,
            body: PartBody::CustomXmlItem(store),
        }
    }

    pub(super) fn custom_xml_properties(
        index: usize,
        item_id: String,
        schema_refs: Vec<String>,
    ) -> Self {
        Self {
            kind: PartKind::CustomXmlProperties,
            name: PartName::custom_xml_properties(index),
            content_type: CUSTOM_XML_PROPERTIES_CONTENT_TYPE,
            body: PartBody::CustomXmlProperties(WordCustomXmlProperties {
                item_id,
                schema_refs,
            }),
        }
    }

    pub(crate) const fn kind(&self) -> PartKind {
        self.kind
    }

    pub(crate) const fn name(&self) -> &PartName {
        &self.name
    }

    pub(crate) const fn content_type(&self) -> ContentType {
        self.content_type
    }

    pub(crate) const fn body(&self) -> &PartBody {
        &self.body
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordCustomXmlProperties {
    pub(crate) item_id: String,
    pub(crate) schema_refs: Vec<String>,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum PartBody {
    MainDocument(WordDocument),
    Styles(WordStyles),
    Header(HeaderFooterPart),
    Footer(HeaderFooterPart),
    Footnotes(WordNotes),
    Endnotes(WordNotes),
    Comments(WordComments),
    Theme(WordTheme),
    Numbering(WordNumbering),
    Image(WordImage),
    Settings(WordSettings),
    CoreProperties(CoreProperties),
    CustomXmlItem(WordCustomXmlStore),
    CustomXmlProperties(WordCustomXmlProperties),
}
