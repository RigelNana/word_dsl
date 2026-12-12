use text_size::{TextRange, TextSize};

/// A half-open UTF-8 byte range in one DSL source file.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct SourceSpan {
    range: TextRange,
    file_id: u32,
}

impl SourceSpan {
    pub(crate) const fn from_range(range: TextRange) -> Self {
        Self { range, file_id: 0 }
    }

    pub(crate) const fn with_file_id(mut self, file_id: u32) -> Self {
        self.file_id = file_id;
        self
    }

    pub(crate) const fn file_id(self) -> u32 {
        self.file_id
    }

    pub(crate) fn empty(byte_offset: u32) -> Self {
        let offset = TextSize::new(byte_offset);
        Self::from_range(TextRange::empty(offset))
    }

    pub(crate) fn byte_subspan(self, relative_start: usize, byte_length: usize) -> Self {
        let relative_start = TextSize::new(relative_start as u32);
        let byte_length = TextSize::new(byte_length as u32);
        let start = self.range.start() + relative_start;
        Self {
            range: TextRange::at(start, byte_length),
            file_id: self.file_id,
        }
    }

    pub(crate) fn cover(self, other: Self) -> Self {
        let start = self.range.start().min(other.range.start());
        let end = self.range.end().max(other.range.end());
        Self {
            range: TextRange::new(start, end),
            file_id: self.file_id,
        }
    }

    /// Returns the inclusive start byte offset.
    pub fn start(self) -> u32 {
        self.range.start().into()
    }

    /// Returns the exclusive end byte offset.
    pub fn end(self) -> u32 {
        self.range.end().into()
    }

    /// Returns the byte length of this range.
    pub fn len(self) -> u32 {
        self.range.len().into()
    }

    /// Returns whether this is an empty insertion-point range.
    pub fn is_empty(self) -> bool {
        self.range.is_empty()
    }
}

/// A borrowed source file whose offsets fit the compiler's 32-bit text model.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct SourceFile<'source> {
    text: &'source str,
}

impl<'source> SourceFile<'source> {
    /// Creates a source file, or returns `None` when it exceeds the 4 GiB offset limit.
    pub fn new(text: &'source str) -> Option<Self> {
        u32::try_from(text.len()).ok().map(|_| Self { text })
    }

    /// Returns the original UTF-8 source.
    pub const fn text(&self) -> &'source str {
        self.text
    }

    /// Returns the source length in UTF-8 bytes.
    pub fn len(&self) -> u32 {
        self.text.len() as u32
    }

    /// Returns whether the source is empty.
    pub const fn is_empty(&self) -> bool {
        self.text.is_empty()
    }

    /// Maps a UTF-8 byte offset to a one-based line and Unicode-scalar column.
    ///
    /// Returns `None` when the offset is outside the source or splits a UTF-8 character.
    pub fn line_column(&self, byte_offset: u32) -> Option<LineColumn> {
        let byte_offset = byte_offset as usize;
        if byte_offset > self.text.len() || !self.text.is_char_boundary(byte_offset) {
            return None;
        }

        let mut line = 1_u64;
        let mut column = 1_u64;
        let mut previous_was_carriage_return = false;
        for character in self.text[..byte_offset].chars() {
            match character {
                '\r' => {
                    line += 1;
                    column = 1;
                    previous_was_carriage_return = true;
                }
                '\n' if previous_was_carriage_return => {
                    previous_was_carriage_return = false;
                }
                '\n' => {
                    line += 1;
                    column = 1;
                    previous_was_carriage_return = false;
                }
                _ => {
                    column += 1;
                    previous_was_carriage_return = false;
                }
            }
        }
        Some(LineColumn { line, column })
    }

    /// Maps a UTF-8 byte offset to a zero-based LSP line and UTF-16 code unit offset.
    ///
    /// Returns `None` when the offset is outside the source or splits a UTF-8 character.
    pub fn utf16_position(&self, byte_offset: u32) -> Option<Utf16Position> {
        let byte_offset = byte_offset as usize;
        if byte_offset > self.text.len() || !self.text.is_char_boundary(byte_offset) {
            return None;
        }

        let mut line = 0_u32;
        let mut character = 0_u32;
        let mut previous_was_carriage_return = false;
        for ch in self.text[..byte_offset].chars() {
            match ch {
                '\r' => {
                    line += 1;
                    character = 0;
                    previous_was_carriage_return = true;
                }
                '\n' if previous_was_carriage_return => {
                    previous_was_carriage_return = false;
                }
                '\n' => {
                    line += 1;
                    character = 0;
                    previous_was_carriage_return = false;
                }
                _ => {
                    character += ch.len_utf16() as u32;
                    previous_was_carriage_return = false;
                }
            }
        }
        Some(Utf16Position { line, character })
    }

    /// Maps a zero-based LSP line and UTF-16 code unit offset to a UTF-8 byte offset.
    ///
    /// Positions past the end of a line clamp to the end of that line (before its line ending);
    /// lines past EOF clamp to the end of the source.
    pub fn byte_offset_from_utf16(&self, position: Utf16Position) -> u32 {
        let mut current_line = 0_u32;
        let mut current_character = 0_u32;
        let mut iter = self.text.char_indices().peekable();

        while let Some((index, ch)) = iter.next() {
            if current_line == position.line {
                if current_character >= position.character || ch == '\r' || ch == '\n' {
                    return index as u32;
                }
                let width = ch.len_utf16() as u32;
                if current_character + width > position.character {
                    return index as u32;
                }
                current_character += width;
                continue;
            }
            match ch {
                '\r' => {
                    if iter.peek().is_some_and(|&(_, next)| next == '\n') {
                        iter.next();
                    }
                    current_line += 1;
                    current_character = 0;
                }
                '\n' => {
                    current_line += 1;
                    current_character = 0;
                }
                _ => {}
            }
        }
        self.text.len() as u32
    }
}

/// A zero-based line and UTF-16 code unit position matching the LSP coordinate model.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct Utf16Position {
    line: u32,
    character: u32,
}

impl Utf16Position {
    /// Creates a zero-based UTF-16 position.
    pub const fn new(line: u32, character: u32) -> Self {
        Self { line, character }
    }

    /// Returns the zero-based line number.
    pub const fn line(self) -> u32 {
        self.line
    }

    /// Returns the zero-based UTF-16 code unit offset on the line.
    pub const fn character(self) -> u32 {
        self.character
    }
}

/// A one-based display position in DSL source.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub struct LineColumn {
    line: u64,
    column: u64,
}

impl LineColumn {
    /// Returns the one-based line number.
    pub const fn line(self) -> u64 {
        self.line
    }

    /// Returns the one-based Unicode-scalar column.
    pub const fn column(self) -> u64 {
        self.column
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum DocumentSyntaxOrigin {
    Explicit,
    Implicit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum HeadingSyntaxOrigin {
    Markdown,
    Explicit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ListSyntaxOrigin {
    Markdown,
    Explicit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum ParagraphSyntaxOrigin {
    Explicit,
    Prose {
        line_count: u32,
        escaped_line_count: u32,
    },
    Heading(HeadingSyntaxOrigin),
    ListItem(ListSyntaxOrigin),
    TableCell,
    TableOfContents,
    Break,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct TextProvenance {
    segments: Vec<TextSegment>,
}

impl TextProvenance {
    pub(crate) const fn new() -> Self {
        Self {
            segments: Vec::new(),
        }
    }

    pub(crate) fn push(&mut self, output_start: usize, output_length: usize, source: SourceSpan) {
        if output_length > 0 {
            self.segments.push(TextSegment {
                output_start,
                output_length,
                source,
            });
        }
    }

    pub(crate) fn append_shifted(&mut self, output_start: usize, other: Self) {
        self.segments
            .extend(other.segments.into_iter().map(|segment| TextSegment {
                output_start: output_start + segment.output_start,
                output_length: segment.output_length,
                source: segment.source,
            }));
    }

    pub(crate) fn source_span(
        &self,
        output_start: usize,
        output_length: usize,
    ) -> Option<SourceSpan> {
        let output_end = output_start.checked_add(output_length)?;
        self.segments.iter().find_map(|segment| {
            let segment_end = segment.output_start + segment.output_length;
            if output_start >= segment.output_start && output_end <= segment_end {
                Some(
                    segment
                        .source
                        .byte_subspan(output_start - segment.output_start, output_length),
                )
            } else {
                None
            }
        })
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
struct TextSegment {
    output_start: usize,
    output_length: usize,
    source: SourceSpan,
}
