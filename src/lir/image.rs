use crate::source::SourceSpan;

use super::Text;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ImageFormat {
    Png,
    Jpeg,
}

impl ImageFormat {
    pub(crate) const fn extension(self) -> &'static str {
        match self {
            Self::Png => "png",
            Self::Jpeg => "jpg",
        }
    }

    pub(crate) const fn content_type(self) -> &'static str {
        match self {
            Self::Png => "image/png",
            Self::Jpeg => "image/jpeg",
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub(crate) struct ImageHandle(u32);

impl ImageHandle {
    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Emu(i64);

impl Emu {
    pub(crate) const fn from_validated(value: i64) -> Self {
        Self(value)
    }

    /// Returns the measurement in English Metric Units.
    pub const fn value(self) -> i64 {
        self.0
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct EmuSize {
    width: Emu,
    height: Emu,
}

impl EmuSize {
    pub(crate) const fn from_validated(width: Emu, height: Emu) -> Self {
        Self { width, height }
    }

    /// Returns the drawing width.
    pub const fn width(self) -> Emu {
        self.width
    }

    /// Returns the drawing height.
    pub const fn height(self) -> Emu {
        self.height
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum WordImageAlignment {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct InlineImage {
    image: ImageHandle,
    extent: EmuSize,
    alt_text: Text,
    document_property_id: u32,
    alignment: Option<WordImageAlignment>,
    keep_with_next: Option<bool>,
    origin: SourceSpan,
}

impl InlineImage {
    pub(crate) const fn from_source(
        image: ImageHandle,
        extent: EmuSize,
        alt_text: Text,
        document_property_id: u32,
        alignment: Option<WordImageAlignment>,
        keep_with_next: Option<bool>,
        origin: SourceSpan,
    ) -> Self {
        Self {
            image,
            extent,
            alt_text,
            document_property_id,
            alignment,
            keep_with_next,
            origin,
        }
    }

    pub(crate) const fn image(&self) -> ImageHandle {
        self.image
    }

    /// Returns the explicit drawing size.
    pub const fn extent(&self) -> EmuSize {
        self.extent
    }

    /// Returns the alternative text written to drawing properties.
    pub const fn alt_text(&self) -> &Text {
        &self.alt_text
    }

    pub(crate) const fn document_property_id(&self) -> u32 {
        self.document_property_id
    }

    pub(crate) const fn alignment(&self) -> Option<WordImageAlignment> {
        self.alignment
    }

    pub(crate) const fn keep_with_next(&self) -> Option<bool> {
        self.keep_with_next
    }

    /// Returns the originating DSL range.
    pub const fn origin(&self) -> SourceSpan {
        self.origin
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct WordImage {
    format: ImageFormat,
    bytes: Box<[u8]>,
}

impl WordImage {
    pub(crate) const fn new(format: ImageFormat, bytes: Box<[u8]>) -> Self {
        Self { format, bytes }
    }

    pub(crate) const fn format(&self) -> ImageFormat {
        self.format
    }

    pub(crate) const fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}
