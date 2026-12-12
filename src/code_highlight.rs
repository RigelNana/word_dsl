//! Pure-Rust compile-time syntax highlighter for `@code(...) { ... }` blocks.
//!
//! Produces coalesced token spans per source line so Core desugaring can emit
//! native, copy-pasteable Word runs without external crate dependencies.

use crate::core::RgbColor;

/// Supported languages for compile-time syntax highlighting.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CodeLanguage {
    Rust,
    WordDsl,
    Python,
    C,
    Cpp,
    Java,
    JavaScript,
    TypeScript,
    Go,
    Sql,
    Bash,
    Json,
    Xml,
    Toml,
    Yaml,
    Latex,
    Plain,
}

impl CodeLanguage {
    /// Parses a case-insensitive language identifier or common alias.
    /// Unknown identifiers gracefully degrade to [`Self::Plain`].
    pub(crate) fn from_name(raw: &str) -> Self {
        match raw.trim().to_ascii_lowercase().as_str() {
            "rust" | "rs" => Self::Rust,
            "wdsl" | "word-dsl" | "word_dsl" | "worddsl" => Self::WordDsl,
            "python" | "py" => Self::Python,
            "c" => Self::C,
            "cpp" | "c++" | "cxx" | "cc" | "hpp" | "h" => Self::Cpp,
            "java" => Self::Java,
            "js" | "javascript" | "jsx" => Self::JavaScript,
            "ts" | "typescript" | "tsx" => Self::TypeScript,
            "go" | "golang" => Self::Go,
            "sql" => Self::Sql,
            "bash" | "sh" | "shell" | "zsh" => Self::Bash,
            "json" | "jsonc" => Self::Json,
            "xml" | "html" | "htm" | "svg" => Self::Xml,
            "toml" => Self::Toml,
            "yaml" | "yml" => Self::Yaml,
            "latex" | "tex" => Self::Latex,
            _ => Self::Plain,
        }
    }

    fn is_keyword(self, word: &str) -> bool {
        match self {
            Self::Rust => matches!(
                word,
                "as" | "async"
                    | "await"
                    | "break"
                    | "const"
                    | "continue"
                    | "crate"
                    | "dyn"
                    | "else"
                    | "enum"
                    | "extern"
                    | "false"
                    | "fn"
                    | "for"
                    | "if"
                    | "impl"
                    | "in"
                    | "let"
                    | "loop"
                    | "match"
                    | "mod"
                    | "move"
                    | "mut"
                    | "pub"
                    | "ref"
                    | "return"
                    | "self"
                    | "Self"
                    | "static"
                    | "struct"
                    | "super"
                    | "trait"
                    | "true"
                    | "type"
                    | "unsafe"
                    | "use"
                    | "where"
                    | "while"
                    | "yield"
            ),
            Self::WordDsl => matches!(
                word,
                "import"
                    | "as"
                    | "style"
                    | "preset"
                    | "component"
                    | "function"
                    | "enum"
                    | "let"
                    | "params"
                    | "metadata"
                    | "settings"
                    | "theme"
                    | "numbering"
                    | "bibliography"
                    | "data_store"
                    | "blocks"
                    | "inline"
                    | "paragraph"
                    | "character"
                    | "table"
                    | "page"
                    | "doc_grid"
                    | "true"
                    | "false"
                    | "in"
                    | "none"
                    | "some"
                    | "and"
                    | "or"
                    | "not"
            ),
            Self::Python => matches!(
                word,
                "and"
                    | "as"
                    | "assert"
                    | "async"
                    | "await"
                    | "break"
                    | "case"
                    | "class"
                    | "continue"
                    | "def"
                    | "del"
                    | "elif"
                    | "else"
                    | "except"
                    | "False"
                    | "finally"
                    | "for"
                    | "from"
                    | "global"
                    | "if"
                    | "import"
                    | "in"
                    | "is"
                    | "lambda"
                    | "match"
                    | "None"
                    | "nonlocal"
                    | "not"
                    | "or"
                    | "pass"
                    | "raise"
                    | "return"
                    | "True"
                    | "try"
                    | "while"
                    | "with"
                    | "yield"
            ),
            Self::C | Self::Cpp => matches!(
                word,
                "auto"
                    | "break"
                    | "case"
                    | "catch"
                    | "class"
                    | "const"
                    | "constexpr"
                    | "continue"
                    | "default"
                    | "delete"
                    | "do"
                    | "else"
                    | "enum"
                    | "explicit"
                    | "extern"
                    | "false"
                    | "for"
                    | "friend"
                    | "goto"
                    | "if"
                    | "inline"
                    | "namespace"
                    | "new"
                    | "noexcept"
                    | "nullptr"
                    | "operator"
                    | "override"
                    | "private"
                    | "protected"
                    | "public"
                    | "return"
                    | "sizeof"
                    | "static"
                    | "struct"
                    | "switch"
                    | "template"
                    | "this"
                    | "throw"
                    | "true"
                    | "try"
                    | "typedef"
                    | "typename"
                    | "union"
                    | "using"
                    | "virtual"
                    | "volatile"
                    | "while"
            ),
            Self::Java => matches!(
                word,
                "abstract"
                    | "boolean"
                    | "break"
                    | "case"
                    | "catch"
                    | "class"
                    | "continue"
                    | "default"
                    | "do"
                    | "else"
                    | "enum"
                    | "extends"
                    | "false"
                    | "final"
                    | "finally"
                    | "for"
                    | "if"
                    | "implements"
                    | "import"
                    | "instanceof"
                    | "interface"
                    | "new"
                    | "null"
                    | "package"
                    | "private"
                    | "protected"
                    | "public"
                    | "record"
                    | "return"
                    | "sealed"
                    | "static"
                    | "super"
                    | "switch"
                    | "this"
                    | "throw"
                    | "throws"
                    | "true"
                    | "try"
                    | "var"
                    | "void"
                    | "while"
            ),
            Self::JavaScript | Self::TypeScript => matches!(
                word,
                "as" | "async"
                    | "await"
                    | "break"
                    | "case"
                    | "catch"
                    | "class"
                    | "const"
                    | "continue"
                    | "default"
                    | "delete"
                    | "do"
                    | "else"
                    | "enum"
                    | "export"
                    | "extends"
                    | "false"
                    | "finally"
                    | "for"
                    | "from"
                    | "function"
                    | "if"
                    | "implements"
                    | "import"
                    | "in"
                    | "instanceof"
                    | "interface"
                    | "let"
                    | "new"
                    | "null"
                    | "of"
                    | "private"
                    | "protected"
                    | "public"
                    | "readonly"
                    | "return"
                    | "static"
                    | "super"
                    | "switch"
                    | "this"
                    | "throw"
                    | "true"
                    | "try"
                    | "type"
                    | "typeof"
                    | "undefined"
                    | "var"
                    | "void"
                    | "while"
                    | "yield"
            ),
            Self::Go => matches!(
                word,
                "break"
                    | "case"
                    | "chan"
                    | "const"
                    | "continue"
                    | "default"
                    | "defer"
                    | "else"
                    | "fallthrough"
                    | "false"
                    | "for"
                    | "func"
                    | "go"
                    | "goto"
                    | "if"
                    | "import"
                    | "interface"
                    | "map"
                    | "nil"
                    | "package"
                    | "range"
                    | "return"
                    | "select"
                    | "struct"
                    | "switch"
                    | "true"
                    | "type"
                    | "var"
            ),
            Self::Sql => {
                let upper = word.to_ascii_uppercase();
                matches!(
                    upper.as_str(),
                    "SELECT"
                        | "FROM"
                        | "WHERE"
                        | "JOIN"
                        | "INNER"
                        | "LEFT"
                        | "RIGHT"
                        | "OUTER"
                        | "FULL"
                        | "CROSS"
                        | "ON"
                        | "AS"
                        | "AND"
                        | "OR"
                        | "NOT"
                        | "IN"
                        | "IS"
                        | "NULL"
                        | "LIKE"
                        | "BETWEEN"
                        | "GROUP"
                        | "BY"
                        | "HAVING"
                        | "ORDER"
                        | "ASC"
                        | "DESC"
                        | "LIMIT"
                        | "OFFSET"
                        | "DISTINCT"
                        | "INSERT"
                        | "INTO"
                        | "VALUES"
                        | "UPDATE"
                        | "SET"
                        | "DELETE"
                        | "CREATE"
                        | "ALTER"
                        | "DROP"
                        | "TABLE"
                        | "INDEX"
                        | "VIEW"
                        | "PRIMARY"
                        | "FOREIGN"
                        | "KEY"
                        | "REFERENCES"
                        | "UNION"
                        | "ALL"
                        | "CASE"
                        | "WHEN"
                        | "THEN"
                        | "ELSE"
                        | "END"
                        | "WITH"
                        | "TRUE"
                        | "FALSE"
                )
            }
            Self::Bash => matches!(
                word,
                "if" | "then"
                    | "else"
                    | "elif"
                    | "fi"
                    | "for"
                    | "in"
                    | "do"
                    | "done"
                    | "while"
                    | "until"
                    | "case"
                    | "esac"
                    | "function"
                    | "local"
                    | "export"
                    | "return"
                    | "exit"
                    | "set"
                    | "unset"
                    | "readonly"
                    | "true"
                    | "false"
            ),
            Self::Json | Self::Toml | Self::Yaml => {
                matches!(word, "true" | "false" | "null" | "nil")
            }
            Self::Xml | Self::Latex | Self::Plain => false,
        }
    }

    fn is_builtin_type(self, word: &str) -> bool {
        match self {
            Self::Rust => matches!(
                word,
                "bool"
                    | "char"
                    | "str"
                    | "i8"
                    | "i16"
                    | "i32"
                    | "i64"
                    | "i128"
                    | "isize"
                    | "u8"
                    | "u16"
                    | "u32"
                    | "u64"
                    | "u128"
                    | "usize"
                    | "f32"
                    | "f64"
                    | "Option"
                    | "Result"
                    | "Vec"
                    | "String"
                    | "Box"
                    | "Rc"
                    | "Arc"
            ),
            Self::WordDsl => matches!(
                word,
                "string" | "int" | "decimal" | "bool" | "list" | "option" | "record"
            ),
            Self::Python => matches!(
                word,
                "int"
                    | "float"
                    | "str"
                    | "bool"
                    | "bytes"
                    | "list"
                    | "dict"
                    | "set"
                    | "tuple"
                    | "object"
                    | "Any"
                    | "Optional"
                    | "Union"
                    | "List"
                    | "Dict"
                    | "Tuple"
            ),
            Self::C | Self::Cpp => matches!(
                word,
                "void"
                    | "bool"
                    | "char"
                    | "short"
                    | "int"
                    | "long"
                    | "float"
                    | "double"
                    | "signed"
                    | "unsigned"
                    | "size_t"
                    | "int8_t"
                    | "int16_t"
                    | "int32_t"
                    | "int64_t"
                    | "uint8_t"
                    | "uint16_t"
                    | "uint32_t"
                    | "uint64_t"
                    | "string"
                    | "vector"
            ),
            Self::Java => matches!(
                word,
                "byte" | "short" | "int" | "long" | "float" | "double" | "char" | "String"
            ),
            Self::TypeScript => matches!(
                word,
                "string" | "number" | "boolean" | "any" | "unknown" | "never" | "object" | "symbol"
            ),
            Self::Go => matches!(
                word,
                "bool"
                    | "byte"
                    | "rune"
                    | "string"
                    | "int"
                    | "int8"
                    | "int16"
                    | "int32"
                    | "int64"
                    | "uint"
                    | "uint8"
                    | "uint16"
                    | "uint32"
                    | "uint64"
                    | "uintptr"
                    | "float32"
                    | "float64"
                    | "error"
                    | "any"
            ),
            Self::Sql => {
                let upper = word.to_ascii_uppercase();
                matches!(
                    upper.as_str(),
                    "INT"
                        | "INTEGER"
                        | "BIGINT"
                        | "SMALLINT"
                        | "VARCHAR"
                        | "CHAR"
                        | "TEXT"
                        | "BOOLEAN"
                        | "BOOL"
                        | "FLOAT"
                        | "DOUBLE"
                        | "DECIMAL"
                        | "NUMERIC"
                        | "DATE"
                        | "TIMESTAMP"
                        | "JSON"
                        | "JSONB"
                        | "UUID"
                )
            }
            _ => false,
        }
    }

    const fn uses_slash_comments(self) -> bool {
        matches!(
            self,
            Self::Rust
                | Self::WordDsl
                | Self::C
                | Self::Cpp
                | Self::Java
                | Self::JavaScript
                | Self::TypeScript
                | Self::Go
                | Self::Json
        )
    }

    const fn uses_block_comments(self) -> bool {
        matches!(
            self,
            Self::Rust
                | Self::WordDsl
                | Self::C
                | Self::Cpp
                | Self::Java
                | Self::JavaScript
                | Self::TypeScript
                | Self::Go
                | Self::Sql
        )
    }

    const fn uses_hash_comments(self) -> bool {
        matches!(self, Self::Python | Self::Bash | Self::Toml | Self::Yaml)
    }
}

/// Semantic syntax category mapped to a theme color and emphasis style.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CodeTokenKind {
    Plain,
    Keyword,
    Type,
    Function,
    String,
    Number,
    Comment,
    Directive,
    Operator,
}

/// Color theme for `@code` blocks.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum CodeTheme {
    /// Clean Typst-inspired light theme (default): neutral off-white card, hairline border,
    /// and Typst's restrained syntax palette without heavy bolding or accent bars.
    Light,
    /// Monochrome academic print theme for black-and-white papers and theses.
    Mono,
    /// Refined dark theme with subtle surface contrast and muted pastel syntax tokens.
    Dark,
}

/// Concrete RGB palette for a [`CodeTheme`].
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct CodeThemePalette {
    background: RgbColor,
    header_background: RgbColor,
    highlight_background: RgbColor,
    frame_border: RgbColor,
    gutter: RgbColor,
    title: RgbColor,
    plain: RgbColor,
    keyword: RgbColor,
    keyword_bold: bool,
    type_name: RgbColor,
    function: RgbColor,
    string: RgbColor,
    number: RgbColor,
    comment: RgbColor,
    directive: RgbColor,
    operator: RgbColor,
}

impl CodeTheme {
    pub(crate) const fn palette(self) -> CodeThemePalette {
        match self {
            // Mirrors Typst's built-in `RAW_THEME` and clean `rect(fill: luma(248), stroke: 0.5pt + luma(228))` style.
            Self::Light => CodeThemePalette {
                background: RgbColor::new(0xF8_F8_FA).expect("valid RGB"),
                header_background: RgbColor::new(0xF1_F1_F4).expect("valid RGB"),
                highlight_background: RgbColor::new(0xEC_EF_F4).expect("valid RGB"),
                frame_border: RgbColor::new(0xE4_E4_E7).expect("valid RGB"),
                gutter: RgbColor::new(0xA1_A1_AA).expect("valid RGB"),
                title: RgbColor::new(0x52_52_5B).expect("valid RGB"),
                plain: RgbColor::new(0x1F_23_28).expect("valid RGB"),
                keyword: RgbColor::new(0xB6_01_57).expect("valid RGB"),
                keyword_bold: false,
                type_name: RgbColor::new(0x8B_41_B1).expect("valid RGB"),
                function: RgbColor::new(0x4B_69_C6).expect("valid RGB"),
                string: RgbColor::new(0x29_8E_0D).expect("valid RGB"),
                number: RgbColor::new(0x1D_6C_76).expect("valid RGB"),
                comment: RgbColor::new(0x8A_8A_8A).expect("valid RGB"),
                directive: RgbColor::new(0x1D_6C_76).expect("valid RGB"),
                operator: RgbColor::new(0x1F_23_28).expect("valid RGB"),
            },
            Self::Mono => CodeThemePalette {
                background: RgbColor::new(0xF8_F8_F8).expect("valid RGB"),
                header_background: RgbColor::new(0xF0_F0_F0).expect("valid RGB"),
                highlight_background: RgbColor::new(0xEA_EA_EA).expect("valid RGB"),
                frame_border: RgbColor::new(0xDC_DC_DC).expect("valid RGB"),
                gutter: RgbColor::new(0x9E_9E_9E).expect("valid RGB"),
                title: RgbColor::new(0x4A_4A_4A).expect("valid RGB"),
                plain: RgbColor::new(0x1A_1A_1A).expect("valid RGB"),
                keyword: RgbColor::new(0x1A_1A_1A).expect("valid RGB"),
                keyword_bold: true,
                type_name: RgbColor::new(0x26_26_26).expect("valid RGB"),
                function: RgbColor::new(0x1A_1A_1A).expect("valid RGB"),
                string: RgbColor::new(0x4A_4A_4A).expect("valid RGB"),
                number: RgbColor::new(0x33_33_33).expect("valid RGB"),
                comment: RgbColor::new(0x8A_8A_8A).expect("valid RGB"),
                directive: RgbColor::new(0x33_33_33).expect("valid RGB"),
                operator: RgbColor::new(0x1A_1A_1A).expect("valid RGB"),
            },
            Self::Dark => CodeThemePalette {
                background: RgbColor::new(0x1E2028).expect("valid RGB"),
                header_background: RgbColor::new(0x252832).expect("valid RGB"),
                highlight_background: RgbColor::new(0x2B303D).expect("valid RGB"),
                frame_border: RgbColor::new(0x323644).expect("valid RGB"),
                gutter: RgbColor::new(0x6C_73_86).expect("valid RGB"),
                title: RgbColor::new(0xB4_BC_CB).expect("valid RGB"),
                plain: RgbColor::new(0xE4_E7_EE).expect("valid RGB"),
                keyword: RgbColor::new(0xE5_7A_9E).expect("valid RGB"),
                keyword_bold: false,
                type_name: RgbColor::new(0xC3_9B_E8).expect("valid RGB"),
                function: RgbColor::new(0x8C_A6_F2).expect("valid RGB"),
                string: RgbColor::new(0x88_C9_7E).expect("valid RGB"),
                number: RgbColor::new(0x6E_C2_CC).expect("valid RGB"),
                comment: RgbColor::new(0x7B_82_94).expect("valid RGB"),
                directive: RgbColor::new(0x6E_C2_CC).expect("valid RGB"),
                operator: RgbColor::new(0xC8_CE_DA).expect("valid RGB"),
            },
        }
    }
}

impl CodeThemePalette {
    pub(crate) const fn background(self) -> RgbColor {
        self.background
    }

    pub(crate) const fn header_background(self) -> RgbColor {
        self.header_background
    }

    pub(crate) const fn highlight_background(self) -> RgbColor {
        self.highlight_background
    }

    pub(crate) const fn frame_border(self) -> RgbColor {
        self.frame_border
    }

    pub(crate) const fn gutter(self) -> RgbColor {
        self.gutter
    }

    pub(crate) const fn title(self) -> RgbColor {
        self.title
    }

    pub(crate) const fn token_style(self, kind: CodeTokenKind) -> (RgbColor, bool, bool) {
        match kind {
            CodeTokenKind::Plain => (self.plain, false, false),
            CodeTokenKind::Keyword => (self.keyword, self.keyword_bold, false),
            CodeTokenKind::Type => (self.type_name, false, false),
            CodeTokenKind::Function => (self.function, false, false),
            CodeTokenKind::String => (self.string, false, false),
            CodeTokenKind::Number => (self.number, false, false),
            CodeTokenKind::Comment => (self.comment, false, false),
            CodeTokenKind::Directive => (self.directive, false, false),
            CodeTokenKind::Operator => (self.operator, false, false),
        }
    }
}

/// One highlighted slice within a single source line.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct CodeSpan {
    kind: CodeTokenKind,
    text: String,
}

impl CodeSpan {
    pub(crate) const fn kind(&self) -> CodeTokenKind {
        self.kind
    }

    pub(crate) fn text(&self) -> &str {
        &self.text
    }
}

/// Cross-line lexical state maintained while scanning consecutive lines.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
enum LineLexerState {
    #[default]
    Normal,
    BlockComment {
        depth: usize,
    },
    XmlComment,
    TripleString {
        quote: u8,
    },
}

/// Stateful line-by-line syntax highlighter.
pub(crate) struct CodeHighlighter {
    language: CodeLanguage,
    state: LineLexerState,
}

impl CodeHighlighter {
    /// Normalizes line endings, removes opening/closing brace-padding newlines,
    /// expands tabs, and dedents common leading indentation.
    pub(crate) fn dedent_and_split_lines(raw: &str, tab_width: u8) -> Vec<String> {
        let normalized = raw.replace("\r\n", "\n").replace('\r', "\n");
        let mut slice = normalized.as_str();
        if let Some(newline_pos) = slice.find('\n')
            && slice[..newline_pos]
                .bytes()
                .all(|b| b == b' ' || b == b'\t')
        {
            slice = &slice[newline_pos + 1..];
        }
        if let Some(newline_pos) = slice.rfind('\n')
            && slice[newline_pos + 1..]
                .bytes()
                .all(|b| b == b' ' || b == b'\t')
        {
            slice = &slice[..newline_pos];
        }

        let spaces = " ".repeat(usize::from(tab_width));
        let expanded: Vec<String> = slice
            .split('\n')
            .map(|line| line.replace('\t', &spaces))
            .collect();

        let min_indent = expanded
            .iter()
            .filter(|line| !line.trim().is_empty())
            .map(|line| line.bytes().take_while(|&b| b == b' ').count())
            .min()
            .unwrap_or(0);

        let lines: Vec<String> = expanded
            .into_iter()
            .map(|line| {
                if line.trim().is_empty() {
                    String::new()
                } else {
                    line[min_indent.min(line.len())..].to_owned()
                }
            })
            .collect();

        if lines.is_empty() {
            vec![String::new()]
        } else {
            lines
        }
    }

    /// Highlights every line in `lines`, coalescing adjacent runs of the same token kind.
    pub(crate) fn highlight_lines(language: CodeLanguage, lines: &[String]) -> Vec<Vec<CodeSpan>> {
        let mut highlighter = Self {
            language,
            state: LineLexerState::Normal,
        };
        lines
            .iter()
            .map(|line| highlighter.highlight_line(line))
            .collect()
    }

    fn highlight_line(&mut self, line: &str) -> Vec<CodeSpan> {
        if line.is_empty() {
            return Vec::new();
        }
        if self.language == CodeLanguage::Plain {
            return vec![CodeSpan {
                kind: CodeTokenKind::Plain,
                text: line.to_owned(),
            }];
        }

        let mut spans: Vec<CodeSpan> = Vec::new();
        match self.language {
            CodeLanguage::Xml => self.highlight_xml_line(line, &mut spans),
            CodeLanguage::Latex => self.highlight_latex_line(line, &mut spans),
            _ => self.highlight_general_line(line, &mut spans),
        }
        spans
    }

    fn push_span(spans: &mut Vec<CodeSpan>, kind: CodeTokenKind, text: &str) {
        if text.is_empty() {
            return;
        }
        if let Some(last) = spans.last_mut()
            && last.kind == kind
        {
            last.text.push_str(text);
        } else {
            spans.push(CodeSpan {
                kind,
                text: text.to_owned(),
            });
        }
    }

    fn highlight_xml_line(&mut self, line: &str, spans: &mut Vec<CodeSpan>) {
        let bytes = line.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            if self.state == LineLexerState::XmlComment {
                if let Some(end_rel) = line[i..].find("-->") {
                    let end = i + end_rel + 3;
                    Self::push_span(spans, CodeTokenKind::Comment, &line[i..end]);
                    i = end;
                    self.state = LineLexerState::Normal;
                } else {
                    Self::push_span(spans, CodeTokenKind::Comment, &line[i..]);
                    return;
                }
                continue;
            }

            if line[i..].starts_with("<!--") {
                if let Some(end_rel) = line[i + 4..].find("-->") {
                    let end = i + 4 + end_rel + 3;
                    Self::push_span(spans, CodeTokenKind::Comment, &line[i..end]);
                    i = end;
                } else {
                    Self::push_span(spans, CodeTokenKind::Comment, &line[i..]);
                    self.state = LineLexerState::XmlComment;
                    return;
                }
                continue;
            }

            if line[i..].starts_with("<?") || line[i..].starts_with("<!") {
                let end = line[i..].find('>').map_or(bytes.len(), |rel| i + rel + 1);
                Self::push_span(spans, CodeTokenKind::Directive, &line[i..end]);
                i = end;
                continue;
            }

            if bytes[i] == b'<' {
                let tag_start = i;
                i += 1;
                if i < bytes.len() && bytes[i] == b'/' {
                    i += 1;
                }
                Self::push_span(spans, CodeTokenKind::Operator, &line[tag_start..i]);
                let name_start = i;
                while i < bytes.len() && Self::is_xml_name_byte(bytes[i]) {
                    i += 1;
                }
                Self::push_span(spans, CodeTokenKind::Keyword, &line[name_start..i]);
                while i < bytes.len() && bytes[i] != b'>' {
                    if bytes[i] == b'"' || bytes[i] == b'\'' {
                        let quote = bytes[i];
                        let str_start = i;
                        i += 1;
                        while i < bytes.len() && bytes[i] != quote {
                            i += 1;
                        }
                        if i < bytes.len() {
                            i += 1;
                        }
                        Self::push_span(spans, CodeTokenKind::String, &line[str_start..i]);
                    } else if Self::is_xml_name_start_byte(bytes[i]) {
                        let attr_start = i;
                        while i < bytes.len() && Self::is_xml_name_byte(bytes[i]) {
                            i += 1;
                        }
                        Self::push_span(spans, CodeTokenKind::Type, &line[attr_start..i]);
                    } else if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'>' {
                        Self::push_span(spans, CodeTokenKind::Operator, "/>");
                        i += 2;
                        break;
                    } else {
                        let ch_len = line[i..].chars().next().map_or(1, char::len_utf8);
                        Self::push_span(spans, CodeTokenKind::Plain, &line[i..i + ch_len]);
                        i += ch_len;
                    }
                }
                if i < bytes.len() && bytes[i] == b'>' {
                    Self::push_span(spans, CodeTokenKind::Operator, ">");
                    i += 1;
                }
                continue;
            }

            let next_lt = line[i..].find('<').map_or(bytes.len(), |rel| i + rel);
            Self::push_span(spans, CodeTokenKind::Plain, &line[i..next_lt]);
            i = next_lt;
        }
    }

    fn highlight_latex_line(&mut self, line: &str, spans: &mut Vec<CodeSpan>) {
        let bytes = line.as_bytes();
        let mut i = 0usize;
        while i < bytes.len() {
            let b = bytes[i];
            if b == b'%' {
                Self::push_span(spans, CodeTokenKind::Comment, &line[i..]);
                return;
            }
            if b == b'\\' {
                let start = i;
                i += 1;
                if i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                    while i < bytes.len() && bytes[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                } else if i < bytes.len() {
                    i += line[i..].chars().next().map_or(1, char::len_utf8);
                }
                Self::push_span(spans, CodeTokenKind::Keyword, &line[start..i]);
                continue;
            }
            if matches!(b, b'{' | b'}' | b'[' | b']' | b'$' | b'&' | b'^' | b'_') {
                Self::push_span(spans, CodeTokenKind::Operator, &line[i..i + 1]);
                i += 1;
                continue;
            }
            if b.is_ascii_digit() {
                let start = i;
                i = Self::scan_number(bytes, i, false);
                Self::push_span(spans, CodeTokenKind::Number, &line[start..i]);
                continue;
            }
            let ch_len = line[i..].chars().next().map_or(1, char::len_utf8);
            Self::push_span(spans, CodeTokenKind::Plain, &line[i..i + ch_len]);
            i += ch_len;
        }
    }

    fn highlight_general_line(&mut self, line: &str, spans: &mut Vec<CodeSpan>) {
        let bytes = line.as_bytes();
        let mut i = 0usize;
        let line_trimmed = line.trim_start();
        let leading_ws = line.len() - line_trimmed.len();

        // Line-start directives for specific languages (only in Normal state).
        if self.state == LineLexerState::Normal {
            if matches!(self.language, CodeLanguage::C | CodeLanguage::Cpp)
                && line_trimmed.starts_with('#')
            {
                Self::push_span(spans, CodeTokenKind::Plain, &line[..leading_ws]);
                let mut end = leading_ws + 1;
                while end < bytes.len() && bytes[end].is_ascii_whitespace() {
                    end += 1;
                }
                while end < bytes.len()
                    && (bytes[end].is_ascii_alphanumeric() || bytes[end] == b'_')
                {
                    end += 1;
                }
                Self::push_span(spans, CodeTokenKind::Directive, &line[leading_ws..end]);
                i = end;
            } else if self.language == CodeLanguage::Toml && line_trimmed.starts_with('[') {
                Self::push_span(spans, CodeTokenKind::Plain, &line[..leading_ws]);
                let end = line[leading_ws..]
                    .find('#')
                    .map_or(bytes.len(), |rel| leading_ws + rel);
                Self::push_span(spans, CodeTokenKind::Directive, &line[leading_ws..end]);
                if end < bytes.len() {
                    Self::push_span(spans, CodeTokenKind::Comment, &line[end..]);
                }
                return;
            } else if self.language == CodeLanguage::WordDsl && line_trimmed == "---" {
                Self::push_span(spans, CodeTokenKind::Plain, &line[..leading_ws]);
                Self::push_span(spans, CodeTokenKind::Directive, "---");
                return;
            }
        }

        while i < bytes.len() {
            match self.state {
                LineLexerState::BlockComment { mut depth } => {
                    let start = i;
                    let nested = self.language == CodeLanguage::Rust;
                    while i < bytes.len() {
                        if nested && i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*'
                        {
                            depth += 1;
                            i += 2;
                        } else if i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                            depth -= 1;
                            i += 2;
                            if depth == 0 {
                                self.state = LineLexerState::Normal;
                                break;
                            }
                        } else {
                            i += line[i..].chars().next().map_or(1, char::len_utf8);
                        }
                    }
                    if depth > 0 {
                        self.state = LineLexerState::BlockComment { depth };
                    }
                    Self::push_span(spans, CodeTokenKind::Comment, &line[start..i]);
                    continue;
                }
                LineLexerState::TripleString { quote } => {
                    let start = i;
                    let mut closed = false;
                    while i < bytes.len() {
                        if bytes[i] == b'\\' && i + 1 < bytes.len() {
                            i += 2;
                        } else if i + 2 < bytes.len()
                            && bytes[i] == quote
                            && bytes[i + 1] == quote
                            && bytes[i + 2] == quote
                        {
                            i += 3;
                            closed = true;
                            break;
                        } else {
                            i += line[i..].chars().next().map_or(1, char::len_utf8);
                        }
                    }
                    if closed {
                        self.state = LineLexerState::Normal;
                    }
                    Self::push_span(spans, CodeTokenKind::String, &line[start..i]);
                    continue;
                }
                LineLexerState::XmlComment | LineLexerState::Normal => {}
            }

            let b = bytes[i];

            // Whitespace
            if b == b' ' || b == b'\t' {
                let start = i;
                while i < bytes.len() && (bytes[i] == b' ' || bytes[i] == b'\t') {
                    i += 1;
                }
                Self::push_span(spans, CodeTokenKind::Plain, &line[start..i]);
                continue;
            }

            // Line comments
            if self.language.uses_slash_comments()
                && i + 1 < bytes.len()
                && b == b'/'
                && bytes[i + 1] == b'/'
            {
                Self::push_span(spans, CodeTokenKind::Comment, &line[i..]);
                return;
            }
            if self.language.uses_hash_comments() && b == b'#' {
                Self::push_span(spans, CodeTokenKind::Comment, &line[i..]);
                return;
            }
            if self.language == CodeLanguage::Sql
                && i + 1 < bytes.len()
                && b == b'-'
                && bytes[i + 1] == b'-'
            {
                Self::push_span(spans, CodeTokenKind::Comment, &line[i..]);
                return;
            }

            // Block comments
            if self.language.uses_block_comments()
                && i + 1 < bytes.len()
                && b == b'/'
                && bytes[i + 1] == b'*'
            {
                let start = i;
                i += 2;
                self.state = LineLexerState::BlockComment { depth: 1 };
                let nested = self.language == CodeLanguage::Rust;
                let mut depth = 1usize;
                while i < bytes.len() {
                    if nested && i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
                        depth += 1;
                        i += 2;
                    } else if i + 1 < bytes.len() && bytes[i] == b'*' && bytes[i + 1] == b'/' {
                        depth -= 1;
                        i += 2;
                        if depth == 0 {
                            self.state = LineLexerState::Normal;
                            break;
                        }
                    } else {
                        i += line[i..].chars().next().map_or(1, char::len_utf8);
                    }
                }
                if depth > 0 {
                    self.state = LineLexerState::BlockComment { depth };
                }
                Self::push_span(spans, CodeTokenKind::Comment, &line[start..i]);
                continue;
            }

            // Rust attributes #[...] / #![...]
            if self.language == CodeLanguage::Rust
                && b == b'#'
                && ((i + 1 < bytes.len() && bytes[i + 1] == b'[')
                    || (i + 2 < bytes.len() && bytes[i + 1] == b'!' && bytes[i + 2] == b'['))
            {
                let start = i;
                let mut bracket_depth = 0usize;
                while i < bytes.len() {
                    if bytes[i] == b'[' {
                        bracket_depth += 1;
                    } else if bytes[i] == b']' {
                        bracket_depth = bracket_depth.saturating_sub(1);
                        if bracket_depth == 0 {
                            i += 1;
                            break;
                        }
                    }
                    i += line[i..].chars().next().map_or(1, char::len_utf8);
                }
                Self::push_span(spans, CodeTokenKind::Directive, &line[start..i]);
                continue;
            }

            // Word DSL hex color (#RRGGBB)
            if self.language == CodeLanguage::WordDsl
                && b == b'#'
                && i + 1 < bytes.len()
                && bytes[i + 1].is_ascii_hexdigit()
            {
                let start = i;
                i += 1;
                while i < bytes.len() && bytes[i].is_ascii_hexdigit() {
                    i += 1;
                }
                Self::push_span(spans, CodeTokenKind::Number, &line[start..i]);
                continue;
            }

            // Word DSL directives (@table, @word.page, @tpl.foo) & Python/Java decorators (@foo)
            if b == b'@'
                && matches!(
                    self.language,
                    CodeLanguage::WordDsl
                        | CodeLanguage::Python
                        | CodeLanguage::Java
                        | CodeLanguage::TypeScript
                )
            {
                let start = i;
                i += 1;
                while i < bytes.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'.')
                {
                    i += 1;
                }
                Self::push_span(spans, CodeTokenKind::Directive, &line[start..i]);
                continue;
            }

            // Word DSL dot variants (.fixed, .center, .小四)
            if self.language == CodeLanguage::WordDsl
                && b == b'.'
                && !Self::prev_byte_is_ident(bytes, i)
                && i + 1 < bytes.len()
            {
                let next_ch = line[i + 1..].chars().next();
                if next_ch.is_some_and(|ch| ch.is_alphabetic() || ch == '_') {
                    let start = i;
                    i += 1;
                    while i < bytes.len() {
                        if let Some(ch) = line[i..].chars().next()
                            && (ch.is_alphanumeric() || ch == '_')
                        {
                            i += ch.len_utf8();
                        } else {
                            break;
                        }
                    }
                    Self::push_span(spans, CodeTokenKind::Type, &line[start..i]);
                    continue;
                }
            }

            // Bash variables $VAR / ${VAR}
            if self.language == CodeLanguage::Bash && b == b'$' {
                let start = i;
                i += 1;
                if i < bytes.len() && bytes[i] == b'{' {
                    while i < bytes.len() && bytes[i] != b'}' {
                        i += 1;
                    }
                    if i < bytes.len() {
                        i += 1;
                    }
                } else {
                    while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_')
                    {
                        i += 1;
                    }
                }
                Self::push_span(spans, CodeTokenKind::Directive, &line[start..i]);
                continue;
            }

            // Python triple-quoted strings
            if self.language == CodeLanguage::Python
                && (b == b'"' || b == b'\'')
                && i + 2 < bytes.len()
                && bytes[i + 1] == b
                && bytes[i + 2] == b
            {
                let start = i;
                let quote = b;
                i += 3;
                let mut closed = false;
                while i < bytes.len() {
                    if bytes[i] == b'\\' && i + 1 < bytes.len() {
                        i += 2;
                    } else if i + 2 < bytes.len()
                        && bytes[i] == quote
                        && bytes[i + 1] == quote
                        && bytes[i + 2] == quote
                    {
                        i += 3;
                        closed = true;
                        break;
                    } else {
                        i += line[i..].chars().next().map_or(1, char::len_utf8);
                    }
                }
                if !closed {
                    self.state = LineLexerState::TripleString { quote };
                }
                Self::push_span(spans, CodeTokenKind::String, &line[start..i]);
                continue;
            }

            // Double-quoted strings (plus JSON object key detection)
            if b == b'"' {
                let start = i;
                i = Self::scan_quoted_string(line, i, b'"');
                let kind = if self.language == CodeLanguage::Json
                    && Self::next_non_space_byte(bytes, i) == Some(b':')
                {
                    CodeTokenKind::Directive
                } else {
                    CodeTokenKind::String
                };
                Self::push_span(spans, kind, &line[start..i]);
                continue;
            }

            // Backtick strings in JS/TS/Go
            if b == b'`'
                && matches!(
                    self.language,
                    CodeLanguage::JavaScript | CodeLanguage::TypeScript | CodeLanguage::Go
                )
            {
                let start = i;
                i = Self::scan_quoted_string(line, i, b'`');
                Self::push_span(spans, CodeTokenKind::String, &line[start..i]);
                continue;
            }

            // Single-quoted strings, char literals, or Rust lifetimes
            if b == b'\'' {
                if self.language == CodeLanguage::Rust {
                    if let Some(end) = Self::scan_rust_char_literal(line, i) {
                        Self::push_span(spans, CodeTokenKind::String, &line[i..end]);
                        i = end;
                    } else if i + 1 < bytes.len()
                        && (bytes[i + 1].is_ascii_alphabetic() || bytes[i + 1] == b'_')
                    {
                        let start = i;
                        i += 1;
                        while i < bytes.len()
                            && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_')
                        {
                            i += 1;
                        }
                        Self::push_span(spans, CodeTokenKind::Type, &line[start..i]);
                    } else {
                        Self::push_span(spans, CodeTokenKind::Plain, "'");
                        i += 1;
                    }
                    continue;
                }
                if !matches!(self.language, CodeLanguage::WordDsl | CodeLanguage::Json) {
                    let start = i;
                    i = Self::scan_quoted_string(line, i, b'\'');
                    Self::push_span(spans, CodeTokenKind::String, &line[start..i]);
                    continue;
                }
            }

            // Numbers (including Word DSL length units like `1.5pt`, `100%`)
            if b.is_ascii_digit() {
                let start = i;
                i = Self::scan_number(bytes, i, self.language == CodeLanguage::WordDsl);
                Self::push_span(spans, CodeTokenKind::Number, &line[start..i]);
                continue;
            }

            // Identifiers, keywords, types, macros, function calls, YAML/TOML keys
            if b.is_ascii_alphabetic() || b == b'_' {
                let start = i;
                while i < bytes.len() && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_') {
                    i += 1;
                }
                let word = &line[start..i];

                // Python string prefix (f"...", r"...", b"...")
                if self.language == CodeLanguage::Python
                    && matches!(word, "f" | "r" | "b" | "u" | "rb" | "br" | "fr" | "rf")
                    && i < bytes.len()
                    && (bytes[i] == b'"' || bytes[i] == b'\'')
                {
                    let quote = bytes[i];
                    i = Self::scan_quoted_string(line, i, quote);
                    Self::push_span(spans, CodeTokenKind::String, &line[start..i]);
                    continue;
                }

                // Rust raw string literal `r#"..."#` / `r"..."`
                if self.language == CodeLanguage::Rust
                    && matches!(word, "r" | "b" | "br")
                    && i < bytes.len()
                    && (bytes[i] == b'"' || bytes[i] == b'#')
                    && let Some(end) = Self::scan_rust_raw_or_byte_string(line, start, i)
                {
                    Self::push_span(spans, CodeTokenKind::String, &line[start..end]);
                    i = end;
                    continue;
                }

                // Rust macro invocation `foo!`
                if self.language == CodeLanguage::Rust && i < bytes.len() && bytes[i] == b'!' {
                    i += 1;
                    Self::push_span(spans, CodeTokenKind::Directive, &line[start..i]);
                    continue;
                }

                let kind = if self.language.is_keyword(word) {
                    CodeTokenKind::Keyword
                } else if self.language.is_builtin_type(word) {
                    CodeTokenKind::Type
                } else if matches!(self.language, CodeLanguage::Toml | CodeLanguage::Yaml)
                    && matches!(Self::next_non_space_byte(bytes, i), Some(b'=' | b':'))
                {
                    CodeTokenKind::Directive
                } else if Self::next_non_space_byte(bytes, i) == Some(b'(') {
                    CodeTokenKind::Function
                } else if word.len() >= 2
                    && word.as_bytes()[0].is_ascii_uppercase()
                    && word.bytes().any(|c| c.is_ascii_lowercase())
                {
                    CodeTokenKind::Type
                } else {
                    CodeTokenKind::Plain
                };
                Self::push_span(spans, kind, word);
                continue;
            }

            // Punctuation / operators / non-ASCII text
            let ch_len = line[i..].chars().next().map_or(1, char::len_utf8);
            Self::push_span(spans, CodeTokenKind::Plain, &line[i..i + ch_len]);
            i += ch_len;
        }
    }

    fn scan_quoted_string(line: &str, start: usize, quote: u8) -> usize {
        let bytes = line.as_bytes();
        let mut i = start + 1;
        while i < bytes.len() {
            if bytes[i] == b'\\' && i + 1 < bytes.len() {
                i += 2;
            } else if bytes[i] == quote {
                return i + 1;
            } else {
                i += line[i..].chars().next().map_or(1, char::len_utf8);
            }
        }
        bytes.len()
    }

    fn scan_rust_char_literal(line: &str, start: usize) -> Option<usize> {
        let bytes = line.as_bytes();
        let mut i = start + 1;
        if i >= bytes.len() {
            return None;
        }
        if bytes[i] == b'\\' {
            i += 1;
            if i >= bytes.len() {
                return None;
            }
            match bytes[i] {
                b'n' | b'r' | b't' | b'\\' | b'\'' | b'"' | b'0' => i += 1,
                b'x' => i = (i + 3).min(bytes.len()),
                b'u' => {
                    while i < bytes.len() && bytes[i] != b'}' && bytes[i] != b'\'' {
                        i += 1;
                    }
                    if i < bytes.len() && bytes[i] == b'}' {
                        i += 1;
                    }
                }
                _ => i += 1,
            }
        } else {
            let ch = line[i..].chars().next()?;
            if ch == '\'' {
                return None;
            }
            i += ch.len_utf8();
        }
        if i < bytes.len() && bytes[i] == b'\'' {
            Some(i + 1)
        } else {
            None
        }
    }

    fn scan_rust_raw_or_byte_string(line: &str, word_start: usize, mut i: usize) -> Option<usize> {
        let bytes = line.as_bytes();
        let prefix = &line[word_start..i];
        if prefix == "b" {
            if i < bytes.len() && bytes[i] == b'"' {
                return Some(Self::scan_quoted_string(line, i, b'"'));
            }
            return None;
        }
        let mut hashes = 0usize;
        while i < bytes.len() && bytes[i] == b'#' {
            hashes += 1;
            i += 1;
        }
        if i >= bytes.len() || bytes[i] != b'"' {
            return None;
        }
        i += 1;
        while i < bytes.len() {
            if bytes[i] == b'"' {
                let mut matched = 0usize;
                while matched < hashes
                    && i + 1 + matched < bytes.len()
                    && bytes[i + 1 + matched] == b'#'
                {
                    matched += 1;
                }
                if matched == hashes {
                    return Some(i + 1 + hashes);
                }
            }
            i += line[i..].chars().next().map_or(1, char::len_utf8);
        }
        Some(bytes.len())
    }

    fn scan_number(bytes: &[u8], start: usize, allow_wdsl_units: bool) -> usize {
        let mut i = start;
        if bytes[i] == b'0'
            && i + 1 < bytes.len()
            && matches!(bytes[i + 1], b'x' | b'X' | b'b' | b'B' | b'o' | b'O')
        {
            i += 2;
            while i < bytes.len() && (bytes[i].is_ascii_hexdigit() || bytes[i] == b'_') {
                i += 1;
            }
            return i;
        }
        while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
            i += 1;
        }
        if i + 1 < bytes.len() && bytes[i] == b'.' && bytes[i + 1].is_ascii_digit() {
            i += 1;
            while i < bytes.len() && (bytes[i].is_ascii_digit() || bytes[i] == b'_') {
                i += 1;
            }
        }
        if allow_wdsl_units && i < bytes.len() {
            if bytes[i] == b'%' {
                return i + 1;
            }
            if i + 2 <= bytes.len() {
                let unit = &bytes[i..i + 2];
                if matches!(unit, b"pt" | b"mm" | b"cm" | b"in" | b"px")
                    && (i + 2 == bytes.len() || !bytes[i + 2].is_ascii_alphanumeric())
                {
                    return i + 2;
                }
            }
        }
        i
    }

    fn prev_byte_is_ident(bytes: &[u8], idx: usize) -> bool {
        idx > 0 && (bytes[idx - 1].is_ascii_alphanumeric() || bytes[idx - 1] == b'_')
    }

    fn next_non_space_byte(bytes: &[u8], mut idx: usize) -> Option<u8> {
        while idx < bytes.len() && (bytes[idx] == b' ' || bytes[idx] == b'\t') {
            idx += 1;
        }
        bytes.get(idx).copied()
    }

    const fn is_xml_name_start_byte(b: u8) -> bool {
        b.is_ascii_alphabetic() || b == b'_' || b == b':'
    }

    const fn is_xml_name_byte(b: u8) -> bool {
        b.is_ascii_alphanumeric() || matches!(b, b'_' | b':' | b'-' | b'.')
    }
}
