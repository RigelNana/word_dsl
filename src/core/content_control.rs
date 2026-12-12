use crate::source::SourceSpan;

use super::{Block, InlineSequence, RgbColor};

/// One custom XML data store: a named item with a GUID, a validated XML
/// payload, and optional namespace schema URIs.
pub(crate) struct CustomXmlStore {
    item_id: String,
    xml: String,
    schemas: Vec<String>,
    origin: SourceSpan,
}

impl CustomXmlStore {
    pub(crate) const fn new(
        item_id: String,
        xml: String,
        schemas: Vec<String>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            item_id,
            xml,
            schemas,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (String, String, Vec<String>, SourceSpan) {
        (self.item_id, self.xml, self.schemas, self.origin)
    }
}

/// A typed handle into the document's custom XML store catalog.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct CustomXmlStoreId(u32);

impl CustomXmlStoreId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Default)]
pub(crate) struct CustomXmlCatalog {
    stores: Vec<CustomXmlStore>,
}

impl CustomXmlCatalog {
    pub(crate) const fn new() -> Self {
        Self { stores: Vec::new() }
    }

    pub(crate) fn register(&mut self, store: CustomXmlStore) -> CustomXmlStoreId {
        let id = CustomXmlStoreId::from_index(self.stores.len());
        self.stores.push(store);
        id
    }

    pub(crate) fn into_stores(self) -> Vec<CustomXmlStore> {
        self.stores
    }
}

/// The lock mode of a content control's editable content.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ContentControlLock {
    Unlocked,
    Content,
    Control,
    Both,
}

/// The visual appearance of a content control in the Word document.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ContentControlAppearance {
    BoundingBox,
    Tags,
    Hidden,
}

/// A content control's data binding into a declared custom XML store.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DataBinding {
    store: CustomXmlStoreId,
    xpath: String,
    prefix_mappings: Option<String>,
}

impl DataBinding {
    pub(crate) const fn new(
        store: CustomXmlStoreId,
        xpath: String,
        prefix_mappings: Option<String>,
    ) -> Self {
        Self {
            store,
            xpath,
            prefix_mappings,
        }
    }

    pub(crate) fn into_parts(self) -> (CustomXmlStoreId, String, Option<String>) {
        (self.store, self.xpath, self.prefix_mappings)
    }
}

/// One entry of a combo-box or drop-down list: the displayed text and the
/// stored value. A bare string item carries `display: None`.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ChoiceItem {
    display: Option<String>,
    value: String,
}

impl ChoiceItem {
    pub(crate) const fn new(display: Option<String>, value: String) -> Self {
        Self { display, value }
    }

    pub(crate) fn into_parts(self) -> (Option<String>, String) {
        (self.display, self.value)
    }
}

/// The typed content-control kind plus its kind-specific payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum ContentControlKind {
    RichText {
        multiline: bool,
    },
    PlainText {
        multiline: bool,
    },
    ComboBox {
        items: Vec<ChoiceItem>,
        last_value: Option<String>,
    },
    DropDownList {
        items: Vec<ChoiceItem>,
        last_value: Option<String>,
    },
    Date {
        full_date: Option<String>,
        date_format: Option<String>,
        language: Option<String>,
    },
    Picture,
    Checkbox {
        checked: Option<bool>,
        checked_symbol: Option<char>,
        checked_font: Option<String>,
        unchecked_symbol: Option<char>,
        unchecked_font: Option<String>,
    },
    Group,
    BuildingBlock {
        gallery: Option<String>,
        category: Option<String>,
        section_title: Option<String>,
        allow_insert_delete: Option<bool>,
    },
    Equation,
    Citation,
    Bibliography,
    RepeatingSection {
        section_title: Option<String>,
        allow_insert_delete: Option<bool>,
    },
    RepeatingSectionItem,
}

/// The parts produced by [`ContentControlProperties::into_parts`], in
/// deterministic order.
pub(crate) type ContentControlPropertiesParts = (
    u32,
    Option<String>,
    Option<String>,
    ContentControlLock,
    Option<String>,
    bool,
    Option<ContentControlAppearance>,
    Option<RgbColor>,
    Option<DataBinding>,
    ContentControlKind,
    SourceSpan,
);

/// The shared property set of every content control.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ContentControlProperties {
    id: u32,
    kind: ContentControlKind,
    alias: Option<String>,
    tag: Option<String>,
    lock: ContentControlLock,
    placeholder: Option<String>,
    temporary: bool,
    appearance: Option<ContentControlAppearance>,
    color: Option<RgbColor>,
    binding: Option<DataBinding>,
    origin: SourceSpan,
}

impl ContentControlProperties {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        id: u32,
        kind: ContentControlKind,
        alias: Option<String>,
        tag: Option<String>,
        lock: ContentControlLock,
        placeholder: Option<String>,
        temporary: bool,
        appearance: Option<ContentControlAppearance>,
        color: Option<RgbColor>,
        binding: Option<DataBinding>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            id,
            kind,
            alias,
            tag,
            lock,
            placeholder,
            temporary,
            appearance,
            color,
            binding,
            origin,
        }
    }

    pub(crate) const fn kind(&self) -> &ContentControlKind {
        &self.kind
    }

    pub(crate) fn into_parts(self) -> ContentControlPropertiesParts {
        (
            self.id,
            self.alias,
            self.tag,
            self.lock,
            self.placeholder,
            self.temporary,
            self.appearance,
            self.color,
            self.binding,
            self.kind,
            self.origin,
        )
    }
}

/// A block-level content control wrapping a sequence of blocks.
pub(crate) struct BlockContentControl {
    properties: ContentControlProperties,
    blocks: Vec<Block>,
    origin: SourceSpan,
}

impl BlockContentControl {
    pub(crate) const fn new(
        properties: ContentControlProperties,
        blocks: Vec<Block>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            properties,
            blocks,
            origin,
        }
    }

    pub(crate) fn blocks_mut(&mut self) -> &mut Vec<Block> {
        &mut self.blocks
    }

    pub(crate) fn into_parts(self) -> (ContentControlProperties, Vec<Block>, SourceSpan) {
        (self.properties, self.blocks, self.origin)
    }
}

/// An inline content control wrapping an inline sequence.
pub(crate) struct InlineContentControl {
    properties: ContentControlProperties,
    content: InlineSequence,
    origin: SourceSpan,
}

impl InlineContentControl {
    pub(crate) const fn new(
        properties: ContentControlProperties,
        content: InlineSequence,
        origin: SourceSpan,
    ) -> Self {
        Self {
            properties,
            content,
            origin,
        }
    }

    pub(crate) fn content_mut(&mut self) -> &mut InlineSequence {
        &mut self.content
    }

    pub(crate) fn into_parts(self) -> (ContentControlProperties, InlineSequence, SourceSpan) {
        (self.properties, self.content, self.origin)
    }
}
