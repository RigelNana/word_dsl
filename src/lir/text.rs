use super::*;
/// A validated, immutable text node in the WordprocessingML vocabulary.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Text(String);

impl Text {
    pub(crate) const fn empty() -> Self {
        Self(String::new())
    }

    /// Creates text that can be represented by XML 1.0.
    ///
    /// # Errors
    ///
    /// Returns [`InvalidText`] when `value` contains a character forbidden by XML 1.0.
    pub fn new(value: impl Into<String>) -> Result<Self, InvalidText> {
        let value = value.into();
        if let Some((character_index, (byte_index, character))) = value
            .char_indices()
            .enumerate()
            .find(|(_, (_, character))| !Self::is_xml_character(*character))
        {
            return Err(InvalidText {
                character,
                character_index,
                byte_index,
            });
        }
        Ok(Self(value))
    }

    /// Returns the validated text.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub(crate) fn preserves_space(&self) -> bool {
        self.0
            .as_bytes()
            .first()
            .is_some_and(|byte| Self::is_xml_whitespace(*byte))
            || self
                .0
                .as_bytes()
                .last()
                .is_some_and(|byte| Self::is_xml_whitespace(*byte))
    }

    const fn is_xml_character(character: char) -> bool {
        matches!(character, '\u{9}' | '\u{A}' | '\u{D}')
            || matches!(character as u32, 0x20..=0xD7FF | 0xE000..=0xFFFD | 0x10000..=0x10FFFF)
    }

    const fn is_xml_whitespace(byte: u8) -> bool {
        matches!(byte, b' ' | b'\t' | b'\n' | b'\r')
    }
}

impl AsRef<str> for Text {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

impl TryFrom<String> for Text {
    type Error = InvalidText;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

impl TryFrom<&str> for Text {
    type Error = InvalidText;

    fn try_from(value: &str) -> Result<Self, Self::Error> {
        Self::new(value)
    }
}

/// Identifies the first XML 1.0 character that cannot be emitted.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct InvalidText {
    character: char,
    character_index: usize,
    byte_index: usize,
}

impl InvalidText {
    /// Returns the rejected character.
    pub const fn character(&self) -> char {
        self.character
    }

    /// Returns the zero-based Unicode scalar index of the rejected character.
    pub const fn character_index(&self) -> usize {
        self.character_index
    }

    /// Returns the zero-based UTF-8 byte index of the rejected character.
    pub const fn byte_index(&self) -> usize {
        self.byte_index
    }
}

impl fmt::Display for InvalidText {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "character U+{:04X} at scalar index {} is not allowed by XML 1.0",
            self.character as u32, self.character_index
        )
    }
}

impl Error for InvalidText {}
