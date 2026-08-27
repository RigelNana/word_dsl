use crate::source::SourceSpan;

use super::{DocumentBlock, RgbColor, WordCustomXmlStoreHandle};

/// The locking behavior of a structured document tag.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum WordContentControlLock {
    #[default]
    Unlocked,
    Content,
    Control,
    Both,
}

impl WordContentControlLock {
    pub(crate) const fn as_ooxml(self) -> Option<&'static str> {
        match self {
            Self::Unlocked => None,
            Self::Content => Some("sdtContentLocked"),
            Self::Control => Some("sdtLocked"),
            Self::Both => Some("sdtContentAndSdtLocked"),
        }
    }
}

/// How a structured document tag is drawn when not selected.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordContentControlAppearance {
    BoundingBox,
    Tags,
    Hidden,
}

impl WordContentControlAppearance {
    pub(crate) const fn as_ooxml(self) -> &'static str {
        match self {
            Self::BoundingBox => "boundingBox",
            Self::Tags => "tags",
            Self::Hidden => "hidden",
        }
    }
}

/// One entry of a `w:listItem` choice collection.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WordChoiceItem {
    display: Option<String>,
    value: String,
}

impl WordChoiceItem {
    pub(crate) const fn new(display: Option<String>, value: String) -> Self {
        Self { display, value }
    }

    /// Returns the optional `w:displayText` value.
    pub fn display(&self) -> Option<&str> {
        self.display.as_deref()
    }

    /// Returns the `w:value` value.
    pub fn value(&self) -> &str {
        &self.value
    }
}

/// The kind-specific payload of a structured document tag.
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum WordContentControlKind {
    /// `w:richText`; the multiline flag has no OOXML representation.
    RichText { multiline: bool },
    /// `w:text` with the `w:multiLine` attribute when enabled.
    PlainText { multiline: bool },
    /// `w:comboBox` with `w:listItem` children.
    ComboBox {
        items: Vec<WordChoiceItem>,
        last_value: Option<String>,
    },
    /// `w:dropDownList` with `w:listItem` children.
    DropDownList {
        items: Vec<WordChoiceItem>,
        last_value: Option<String>,
    },
    /// `w:date` with optional `w:fullDate`, `w:dateFormat` and `w:lid`.
    Date {
        full_date: Option<String>,
        date_format: Option<String>,
        language: Option<String>,
    },
    /// `w:picture`.
    Picture,
    /// `w:group`.
    Group,
    /// `w:equation`.
    Equation,
    /// `w:citation`.
    Citation,
    /// `w:bibliography`.
    Bibliography,
    /// `w15:repeatingSectionItem`.
    RepeatingSectionItem,
    /// `w14:checkbox`.
    Checkbox {
        checked: Option<bool>,
        checked_symbol: Option<char>,
        checked_font: Option<String>,
        unchecked_symbol: Option<char>,
        unchecked_font: Option<String>,
    },
    /// `w:docPartObj` with `w:docPartGallery` and `w:docPartCategory`.
    BuildingBlock {
        gallery: Option<String>,
        category: Option<String>,
        section_title: Option<String>,
        allow_insert_delete: Option<bool>,
    },
    /// `w15:repeatingSection` with `w15:sectionTitle` and
    /// `w15:doNotAllowInsertDeleteSection`.
    RepeatingSection {
        section_title: Option<String>,
        allow_insert_delete: Option<bool>,
    },
}

impl WordContentControlKind {
    /// Returns whether emitting this kind writes an `w14:` extension element.
    pub(crate) const fn uses_w14(&self) -> bool {
        matches!(self, Self::Checkbox { .. })
    }

    /// Returns whether emitting this kind writes a `w15:` extension element.
    pub(crate) fn uses_w15(&self) -> bool {
        matches!(
            self,
            Self::RepeatingSection { .. } | Self::RepeatingSectionItem
        )
    }
}

/// A validated reference to one custom XML data store.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WordDataBinding {
    store: WordCustomXmlStoreHandle,
    xpath: String,
    prefix_mappings: Option<String>,
}

impl WordDataBinding {
    pub(crate) const fn new(
        store: WordCustomXmlStoreHandle,
        xpath: String,
        prefix_mappings: Option<String>,
    ) -> Self {
        Self {
            store,
            xpath,
            prefix_mappings,
        }
    }

    /// Returns the referenced custom XML store.
    pub(crate) const fn store(&self) -> WordCustomXmlStoreHandle {
        self.store
    }

    /// Returns the bound XPath expression.
    pub fn xpath(&self) -> &str {
        &self.xpath
    }

    /// Returns the optional XML namespace prefix mappings.
    pub fn prefix_mappings(&self) -> Option<&str> {
        self.prefix_mappings.as_deref()
    }
}

/// The validated properties of a structured document tag.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WordContentControlProperties {
    id: u32,
    alias: Option<String>,
    tag: Option<String>,
    lock: WordContentControlLock,
    placeholder: Option<String>,
    temporary: bool,
    appearance: Option<WordContentControlAppearance>,
    color: Option<RgbColor>,
    binding: Option<WordDataBinding>,
    kind: WordContentControlKind,
}

impl WordContentControlProperties {
    #[allow(clippy::too_many_arguments)]
    pub(crate) const fn new(
        id: u32,
        alias: Option<String>,
        tag: Option<String>,
        lock: WordContentControlLock,
        placeholder: Option<String>,
        temporary: bool,
        appearance: Option<WordContentControlAppearance>,
        color: Option<RgbColor>,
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

    /// Returns the `w:id` value.
    pub const fn id(&self) -> u32 {
        self.id
    }

    pub(crate) fn alias(&self) -> Option<&str> {
        self.alias.as_deref()
    }

    pub(crate) fn tag(&self) -> Option<&str> {
        self.tag.as_deref()
    }

    pub(crate) const fn lock(&self) -> WordContentControlLock {
        self.lock
    }

    pub(crate) fn placeholder(&self) -> Option<&str> {
        self.placeholder.as_deref()
    }

    pub(crate) const fn temporary(&self) -> bool {
        self.temporary
    }

    pub(crate) const fn appearance(&self) -> Option<WordContentControlAppearance> {
        self.appearance
    }

    pub(crate) const fn color(&self) -> Option<RgbColor> {
        self.color
    }

    pub(crate) const fn binding(&self) -> Option<&WordDataBinding> {
        self.binding.as_ref()
    }

    pub(crate) const fn kind(&self) -> &WordContentControlKind {
        &self.kind
    }

    /// Returns the MCE extension namespaces this property set requires.
    pub(crate) fn mce_namespaces(&self) -> MceNamespaces {
        let mut mce = MceNamespaces::default();
        if self.kind.uses_w14() {
            mce.w14 = true;
        }
        if self.kind.uses_w15() || self.appearance.is_some() || self.color.is_some() {
            mce.w15 = true;
        }
        mce
    }
}

/// A block-level structured document tag wrapping an owned block story.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WordContentControl {
    properties: WordContentControlProperties,
    blocks: Vec<DocumentBlock>,
    origin: SourceSpan,
}

impl WordContentControl {
    pub(crate) const fn new(
        properties: WordContentControlProperties,
        blocks: Vec<DocumentBlock>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            properties,
            blocks,
            origin,
        }
    }

    /// Returns the tag's validated properties.
    pub const fn properties(&self) -> &WordContentControlProperties {
        &self.properties
    }

    /// Returns the wrapped body children.
    pub(crate) fn blocks(&self) -> &[DocumentBlock] {
        &self.blocks
    }

    /// Returns the originating DSL range.
    pub const fn origin(&self) -> SourceSpan {
        self.origin
    }
}

/// Which MCE extension namespaces a story must declare.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct MceNamespaces {
    pub(crate) w14: bool,
    pub(crate) w15: bool,
}

impl MceNamespaces {
    pub(crate) fn extend(&mut self, other: Self) {
        self.w14 |= other.w14;
        self.w15 |= other.w15;
    }

    pub(crate) const fn is_empty(self) -> bool {
        !self.w14 && !self.w15
    }

    /// The `mc:Ignorable` value listing exactly the used prefixes in declaration order.
    pub(crate) fn ignorable(self) -> &'static str {
        match (self.w14, self.w15) {
            (true, true) => "w14 w15",
            (true, false) => "w14",
            (false, true) => "w15",
            (false, false) => "",
        }
    }
}
