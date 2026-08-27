use crate::source::SourceSpan;

/// An ordinal handle into the package's custom XML store list.
///
/// The handle preserves the deterministic source order of the `data_store`
/// declarations; the package resolves it to the matching store part.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct WordCustomXmlStoreHandle(u32);

impl WordCustomXmlStoreHandle {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

/// One custom XML data store item (`/customXml/itemN.xml`).
///
/// The `xml` payload has already been validated as well-formed XML with a
/// single root and no `DocType` declaration; the emitter writes it verbatim.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WordCustomXmlStore {
    item_id: String,
    xml: String,
    schema_refs: Vec<String>,
    origin: SourceSpan,
}

impl WordCustomXmlStore {
    pub(crate) fn from_source(
        item_id: String,
        xml: String,
        schema_refs: Vec<String>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            item_id,
            xml,
            schema_refs,
            origin,
        }
    }

    /// Returns the canonical braced uppercase item GUID.
    pub fn item_id(&self) -> &str {
        &self.item_id
    }

    /// Returns the validated custom XML payload (root element, no declaration).
    pub fn xml(&self) -> &str {
        &self.xml
    }

    /// Returns the associated schema namespace URIs in source order.
    pub fn schema_refs(&self) -> &[String] {
        &self.schema_refs
    }

    /// Returns the originating DSL range.
    #[allow(dead_code)]
    pub const fn origin(&self) -> SourceSpan {
        self.origin
    }
}
