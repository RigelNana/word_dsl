use std::hash::Hash;

use indexmap::IndexMap;

use crate::source::{SourceSpan, TextProvenance};

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) enum ImageFormat {
    Png,
    Jpeg,
}

impl ImageFormat {
    pub(crate) fn detect(bytes: &[u8]) -> Option<Self> {
        if Self::is_png(bytes) {
            Some(Self::Png)
        } else if Self::is_jpeg(bytes) {
            Some(Self::Jpeg)
        } else {
            None
        }
    }

    fn is_png(bytes: &[u8]) -> bool {
        const SIGNATURE: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
        bytes.len() >= 45
            && bytes.starts_with(SIGNATURE)
            && bytes[8..12] == 13_u32.to_be_bytes()
            && &bytes[12..16] == b"IHDR"
            && bytes[16..20] != [0; 4]
            && bytes[20..24] != [0; 4]
            && &bytes[bytes.len() - 8..bytes.len() - 4] == b"IEND"
            && !Self::has_png_chunk(bytes, b"acTL")
    }

    fn has_png_chunk(bytes: &[u8], expected: &[u8; 4]) -> bool {
        let mut cursor = 8_usize;
        while let Some(header) = bytes.get(cursor..cursor.saturating_add(8)) {
            let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
            if &header[4..8] == expected {
                return true;
            }
            let Some(next) = cursor
                .checked_add(12)
                .and_then(|chunk_overhead| chunk_overhead.checked_add(length))
            else {
                return false;
            };
            if next > bytes.len() {
                return false;
            }
            cursor = next;
        }
        false
    }

    fn is_jpeg(bytes: &[u8]) -> bool {
        if bytes.len() < 8 || !bytes.starts_with(&[0xff, 0xd8]) || !bytes.ends_with(&[0xff, 0xd9]) {
            return false;
        }
        let mut cursor = 2;
        while cursor + 1 < bytes.len() {
            if bytes[cursor] != 0xff {
                return false;
            }
            while cursor < bytes.len() && bytes[cursor] == 0xff {
                cursor += 1;
            }
            let Some(&marker) = bytes.get(cursor) else {
                return false;
            };
            cursor += 1;
            if marker == 0xd9 {
                return false;
            }
            if marker == 0x01 || matches!(marker, 0xd0..=0xd8) {
                continue;
            }
            let Some(length_bytes) = bytes.get(cursor..cursor + 2) else {
                return false;
            };
            let segment_length =
                usize::from(u16::from_be_bytes([length_bytes[0], length_bytes[1]]));
            if segment_length < 2 || cursor + segment_length > bytes.len() {
                return false;
            }
            if matches!(
                marker,
                0xc0 | 0xc1
                    | 0xc2
                    | 0xc3
                    | 0xc5
                    | 0xc6
                    | 0xc7
                    | 0xc9
                    | 0xca
                    | 0xcb
                    | 0xcd
                    | 0xce
                    | 0xcf
            ) {
                return segment_length >= 7
                    && bytes[cursor + 3..cursor + 5] != [0; 2]
                    && bytes[cursor + 5..cursor + 7] != [0; 2];
            }
            if marker == 0xda {
                return false;
            }
            cursor += segment_length;
        }
        false
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct ImageResourceId(u32);

impl ImageResourceId {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Debug, Eq, Hash, PartialEq)]
struct ImageResourceKey {
    format: ImageFormat,
    bytes: Box<[u8]>,
}

pub(crate) struct ImageResourceCatalog {
    resources: IndexMap<ImageResourceKey, SourceSpan>,
}

impl ImageResourceCatalog {
    pub(crate) fn new() -> Self {
        Self {
            resources: IndexMap::new(),
        }
    }

    pub(crate) fn register(
        &mut self,
        bytes: Vec<u8>,
        format: ImageFormat,
        origin: SourceSpan,
    ) -> ImageResourceId {
        let key = ImageResourceKey {
            format,
            bytes: bytes.into_boxed_slice(),
        };
        if let Some(index) = self.resources.get_index_of(&key) {
            return ImageResourceId::from_index(index);
        }
        let index = self.resources.len();
        self.resources.insert(key, origin);
        ImageResourceId::from_index(index)
    }

    pub(crate) fn into_resources(self) -> Vec<ImageResourcePlan> {
        self.resources
            .into_iter()
            .map(|(key, origin)| ImageResourcePlan {
                format: key.format,
                bytes: key.bytes,
                origin,
            })
            .collect()
    }
}

pub(crate) struct ImageResourcePlan {
    format: ImageFormat,
    bytes: Box<[u8]>,
    origin: SourceSpan,
}

impl ImageResourcePlan {
    pub(crate) fn into_parts(self) -> (ImageFormat, Box<[u8]>, SourceSpan) {
        (self.format, self.bytes, self.origin)
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct Emu(i64);

impl Emu {
    pub(crate) const fn from_rounded(value: i64) -> Self {
        Self(value)
    }

    pub(crate) const fn value(self) -> i64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct EmuSize {
    width: Emu,
    height: Emu,
}

impl EmuSize {
    pub(crate) const fn new(width: Emu, height: Emu) -> Self {
        Self { width, height }
    }

    pub(crate) const fn into_parts(self) -> (Emu, Emu) {
        (self.width, self.height)
    }
}

pub(crate) struct AlternativeText {
    value: String,
    provenance: TextProvenance,
    origin: Option<SourceSpan>,
}

impl AlternativeText {
    pub(crate) const fn new(
        value: String,
        provenance: TextProvenance,
        origin: Option<SourceSpan>,
    ) -> Self {
        Self {
            value,
            provenance,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (String, TextProvenance, Option<SourceSpan>) {
        (self.value, self.provenance, self.origin)
    }
}

pub(crate) struct DrawingParagraph {
    resource: ImageResourceId,
    extent: EmuSize,
    alt_text: AlternativeText,
    origin: SourceSpan,
}

impl DrawingParagraph {
    pub(crate) const fn new(
        resource: ImageResourceId,
        extent: EmuSize,
        alt_text: AlternativeText,
        origin: SourceSpan,
    ) -> Self {
        Self {
            resource,
            extent,
            alt_text,
            origin,
        }
    }

    pub(crate) fn into_parts(self) -> (ImageResourceId, EmuSize, AlternativeText, SourceSpan) {
        (self.resource, self.extent, self.alt_text, self.origin)
    }
}
