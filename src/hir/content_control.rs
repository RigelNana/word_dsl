use crate::source::SourceSpan;

use super::{HirCustomXmlStoreId, HirFlowId, InlineSequence, RgbColor};

/// Word content-control locking mode. `Unlocked` is the default when the DSL
/// omits `lock`.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ContentControlLock {
    Unlocked,
    Content,
    Control,
    Both,
}

/// Word 2013+ content-control appearance mode (w15:appearance). `None` (absent)
/// means the consumer default (bounding box) rather than an explicit choice.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ContentControlAppearance {
    BoundingBox,
    Tags,
    Hidden,
}

/// One list item of a combo box or drop-down list. A bare DSL string becomes
/// `display: None` with the string as `value`; `(display, value)` pairs keep both.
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

/// Content-control kind plus its kind-specific payload. Kind-specific fields
/// mirror the validated DSL properties and carry OOXML-relevant values.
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

/// A content-control data binding to a custom XML store: a typed store handle
/// (never a string lookup), an XPath, and optional prefix mappings.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct DataBinding {
    store: HirCustomXmlStoreId,
    xpath: String,
    prefix_mappings: Option<String>,
}

impl DataBinding {
    pub(crate) const fn new(
        store: HirCustomXmlStoreId,
        xpath: String,
        prefix_mappings: Option<String>,
    ) -> Self {
        Self {
            store,
            xpath,
            prefix_mappings,
        }
    }

    pub(crate) fn into_parts(self) -> (HirCustomXmlStoreId, String, Option<String>) {
        (self.store, self.xpath, self.prefix_mappings)
    }
}

/// Shared content-control properties. `id` is the final deterministic
/// `0x4000_0000 + ordinal` value (or the explicit validated id); `kind` is
/// required and carries the kind-specific payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct ContentControlProperties {
    id: u32,
    alias: Option<String>,
    tag: Option<String>,
    lock: ContentControlLock,
    placeholder: Option<String>,
    temporary: bool,
    appearance: Option<ContentControlAppearance>,
    color: Option<RgbColor>,
    binding: Option<DataBinding>,
    kind: ContentControlKind,
}

impl ContentControlProperties {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        id: u32,
        alias: Option<String>,
        tag: Option<String>,
        lock: ContentControlLock,
        placeholder: Option<String>,
        temporary: bool,
        appearance: Option<ContentControlAppearance>,
        color: Option<RgbColor>,
        binding: Option<DataBinding>,
        kind: ContentControlKind,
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

    #[allow(clippy::type_complexity)]
    pub(crate) fn into_parts(
        self,
    ) -> (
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

/// A block-level content control: properties plus an owned HIR flow of its
/// wrapped blocks. Works identically in every story because it flows through the
/// existing block/flow lowering.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct BlockContentControl {
    properties: ContentControlProperties,
    content: HirFlowId,
    origin: SourceSpan,
}

impl BlockContentControl {
    pub(crate) const fn new(
        properties: ContentControlProperties,
        content: HirFlowId,
        origin: SourceSpan,
    ) -> Self {
        Self {
            properties,
            content,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (ContentControlProperties, HirFlowId, SourceSpan) {
        (self.properties, self.content, self.origin)
    }
}

/// An inline content control: properties plus the typed inline sequence it
/// wraps. Lowering keeps the content inline (no flow indirection).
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

    pub(crate) fn into_parts(self) -> (ContentControlProperties, InlineSequence, SourceSpan) {
        (self.properties, self.content, self.origin)
    }
}
