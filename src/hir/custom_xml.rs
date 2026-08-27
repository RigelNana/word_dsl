use crate::source::SourceSpan;

/// A validated custom XML payload: well-formed XML 1.0 text without a DOCTYPE,
/// validated at the Core boundary. HIR treats it as opaque validated text and
/// never inspects or rewrites it.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CustomXmlPayload {
    xml: String,
}

impl CustomXmlPayload {
    pub(crate) const fn new(xml: String) -> Self {
        Self { xml }
    }

    pub(crate) fn into_parts(self) -> String {
        self.xml
    }
}

/// One custom XML data store item, validated by Core. `item_id` is the canonical
/// braced uppercase GUID; `schemas` are the optional schemaRef URIs; `xml` is the
/// opaque validated payload.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CustomXmlStore {
    item_id: String,
    xml: CustomXmlPayload,
    schemas: Vec<String>,
    origin: SourceSpan,
}

impl CustomXmlStore {
    pub(crate) const fn new(
        item_id: String,
        xml: CustomXmlPayload,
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

    pub(crate) fn into_parts(self) -> (String, CustomXmlPayload, Vec<String>, SourceSpan) {
        (self.item_id, self.xml, self.schemas, self.origin)
    }
}

/// A stable handle to a custom XML store in the document catalog. Identities are
/// preserved from Core by source order.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct HirCustomXmlStoreId(u32);

impl HirCustomXmlStoreId {
    pub(crate) const fn from_index(index: u32) -> Self {
        Self(index)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

pub(crate) struct CustomXmlCatalog {
    stores: Vec<CustomXmlStore>,
}

impl CustomXmlCatalog {
    pub(crate) const fn new() -> Self {
        Self { stores: Vec::new() }
    }

    pub(crate) fn register(&mut self, store: CustomXmlStore) -> HirCustomXmlStoreId {
        let id = HirCustomXmlStoreId::from_index(self.stores.len() as u32);
        self.stores.push(store);
        id
    }

    pub(crate) fn into_stores(self) -> Vec<CustomXmlStore> {
        self.stores
    }
}
