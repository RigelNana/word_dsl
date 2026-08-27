use crate::source::SourceSpan;

use super::{Block, WordColor};

/// A validated Word content control identifier.
///
/// IDs omitted in the DSL are assigned deterministically
/// (`0x4000_0000 + source-order ordinal`); explicit IDs are surface-validated
/// to fit `1..=0x3fff_ffff`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordContentControlId(u32);

impl WordContentControlId {
    pub(crate) const fn from_validated(value: u32) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> u32 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordContentControlLock {
    Unlocked,
    Content,
    Control,
    Both,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordContentControlAppearance {
    BoundingBox,
    Tags,
    Hidden,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordChoiceItem {
    display: Option<String>,
    value: String,
}

impl WordChoiceItem {
    pub(crate) const fn new(display: Option<String>, value: String) -> Self {
        Self { display, value }
    }

    pub(crate) fn into_parts(self) -> (Option<String>, String) {
        (self.display, self.value)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum WordContentControlKind {
    RichText {
        multiline: bool,
    },
    PlainText {
        multiline: bool,
    },
    ComboBox {
        items: Vec<WordChoiceItem>,
        last_value: Option<String>,
    },
    DropDownList {
        items: Vec<WordChoiceItem>,
        last_value: Option<String>,
    },
    Date {
        full_date: Option<String>,
        date_format: Option<String>,
        language: Option<String>,
    },
    Picture,
    Group,
    Equation,
    Citation,
    Bibliography,
    RepeatingSectionItem,
    Checkbox {
        checked: Option<bool>,
        checked_symbol: Option<char>,
        checked_font: Option<String>,
        unchecked_symbol: Option<char>,
        unchecked_font: Option<String>,
    },
    BuildingBlock {
        gallery: Option<String>,
        category: Option<String>,
        section_title: Option<String>,
        allow_insert_delete: Option<bool>,
    },
    RepeatingSection {
        section_title: Option<String>,
        allow_insert_delete: Option<bool>,
    },
}

/// A handle into [`WordCustomXmlStoreCatalog`]. Preserves the deterministic
/// source order of the store declarations.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct WordCustomXmlStoreId(u32);

impl WordCustomXmlStoreId {
    pub(crate) const fn from_index(index: u32) -> Self {
        Self(index)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordDataBinding {
    store: WordCustomXmlStoreId,
    xpath: String,
    prefix_mappings: Option<String>,
}

impl WordDataBinding {
    pub(crate) const fn new(
        store: WordCustomXmlStoreId,
        xpath: String,
        prefix_mappings: Option<String>,
    ) -> Self {
        Self {
            store,
            xpath,
            prefix_mappings,
        }
    }

    pub(crate) fn into_parts(self) -> (WordCustomXmlStoreId, String, Option<String>) {
        (self.store, self.xpath, self.prefix_mappings)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordContentControlProperties {
    id: WordContentControlId,
    alias: Option<String>,
    tag: Option<String>,
    lock: WordContentControlLock,
    placeholder: Option<String>,
    temporary: bool,
    appearance: Option<WordContentControlAppearance>,
    color: Option<WordColor>,
    binding: Option<WordDataBinding>,
    kind: WordContentControlKind,
}

impl WordContentControlProperties {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        id: WordContentControlId,
        alias: Option<String>,
        tag: Option<String>,
        lock: WordContentControlLock,
        placeholder: Option<String>,
        temporary: bool,
        appearance: Option<WordContentControlAppearance>,
        color: Option<WordColor>,
        binding: Option<WordDataBinding>,
        kind: WordContentControlKind,
    ) -> Self {
        Self {
            id,
            alias,
            tag,
            lock,
            placeholder,
            temporary,
            appearance,
            color,
            binding,
            kind,
        }
    }

    pub(crate) const fn id(&self) -> WordContentControlId {
        self.id
    }

    #[allow(clippy::type_complexity)]
    pub(crate) fn into_parts(
        self,
    ) -> (
        WordContentControlId,
        Option<String>,
        Option<String>,
        WordContentControlLock,
        Option<String>,
        bool,
        Option<WordContentControlAppearance>,
        Option<WordColor>,
        Option<WordDataBinding>,
        WordContentControlKind,
    ) {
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
        )
    }
}

/// A block-level content control wrapping an owned block story.
///
/// The wrapped blocks are emitted inline as the `w:sdtContent` children, so
/// they are owned directly rather than registered as a separate story.
pub(crate) struct WordContentControl {
    properties: WordContentControlProperties,
    content: Vec<Block>,
    origin: SourceSpan,
}

impl WordContentControl {
    pub(crate) const fn new(
        properties: WordContentControlProperties,
        content: Vec<Block>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            properties,
            content,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (WordContentControlProperties, Vec<Block>, SourceSpan) {
        (self.properties, self.content, self.origin)
    }
}

/// One custom XML data store item (`/customXml/itemN.xml`).
pub(crate) struct WordCustomXmlStore {
    item_id: String,
    xml: String,
    schemas: Vec<String>,
    origin: SourceSpan,
}

impl WordCustomXmlStore {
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

pub(crate) struct WordCustomXmlStoreCatalog {
    stores: Vec<WordCustomXmlStore>,
}

impl WordCustomXmlStoreCatalog {
    pub(crate) const fn new() -> Self {
        Self { stores: Vec::new() }
    }

    pub(crate) fn register(&mut self, store: WordCustomXmlStore) -> WordCustomXmlStoreId {
        let id = WordCustomXmlStoreId::from_index(self.stores.len() as u32);
        self.stores.push(store);
        id
    }

    pub(crate) fn into_stores(self) -> Vec<WordCustomXmlStore> {
        self.stores
    }
}
