use indexmap::IndexMap;

use crate::source::SourceSpan;

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct HirAssetId(u32);

impl HirAssetId {
    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

pub(crate) struct AssetCatalog {
    assets: IndexMap<String, SourceSpan>,
}

impl AssetCatalog {
    pub(crate) fn new() -> Self {
        Self {
            assets: IndexMap::new(),
        }
    }

    pub(crate) fn register(&mut self, source: String, origin: SourceSpan) -> HirAssetId {
        if let Some(index) = self.assets.get_index_of(&source) {
            return HirAssetId(index as u32);
        }
        let index = self.assets.len();
        self.assets.insert(source, origin);
        HirAssetId(index as u32)
    }

    pub(crate) fn into_assets(self) -> Vec<Asset> {
        self.assets
            .into_iter()
            .map(|(source, origin)| Asset { source, origin })
            .collect()
    }
}

pub(crate) struct Asset {
    source: String,
    origin: SourceSpan,
}

impl Asset {
    pub(crate) fn into_parts(self) -> (String, SourceSpan) {
        (self.source, self.origin)
    }
}
