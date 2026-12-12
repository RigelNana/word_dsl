use super::{Block, ComponentKind, Inline, ListComprehension, Parse, SyntaxKind};
use crate::DiagnosticCode;

#[test]
fn cst_retains_every_source_byte() {
    let source = "// lead\r\n@document {\n  // body\n  @p [ 你好 // literal ]\n}\n";
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
}

#[test]
fn explicit_sections_are_lossless_and_expose_typed_arguments_and_blocks() {
    let source = concat!(
        "@section (\n",
        "  page : { size : .a4, margin : 25mm, },\n",
        "  columns : 2,\n",
        ") {\n",
        "  @p [Two columns]\n",
        "}\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let document = parse.document().expect("valid source has a document");
    assert!(document.blocks().next().is_none());
    let section = document.sections().next().expect("one explicit section");
    let arguments: Vec<_> = section.arguments().collect();
    assert_eq!(arguments.len(), 2);
    assert_eq!(
        arguments
            .iter()
            .map(|argument| argument.name().expect("argument name").text().to_string())
            .collect::<Vec<_>>(),
        ["page", "columns"]
    );
    let page = arguments[0]
        .value()
        .expect("page value")
        .record()
        .expect("page record");
    assert_eq!(
        page.arguments()
            .map(|field| field.name().expect("field name").text().to_string())
            .collect::<Vec<_>>(),
        ["size", "margin"]
    );
    assert!(matches!(section.blocks().next(), Some(Block::Paragraph(_))));
}

#[test]
fn heading_forms_are_lossless_and_expose_typed_levels() {
    let source =
        "@document {\r\n  ##  标题 **粗体**\r\n  @heading ( level : 9 ) [显式标题]\r\n}\r\n";
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let document = parse.document().expect("valid source has a document");
    let mut blocks = document.blocks();
    let Some(Block::Heading(markdown)) = blocks.next() else {
        panic!("first block was not a Markdown heading");
    };
    assert!(markdown.is_markdown());
    assert_eq!(markdown.level_token().expect("heading level").text(), "##");
    let Some(Block::Heading(explicit)) = blocks.next() else {
        panic!("second block was not an explicit heading");
    };
    assert!(!explicit.is_markdown());
    assert_eq!(explicit.level_token().expect("heading level").text(), "9");
    assert!(blocks.next().is_none());
}

#[test]
fn empty_heading_content_reports_exact_syntax_errors_losslessly() {
    let source = "# \n@heading(level: 1) []\n";
    let parse = Parse::new(source);

    assert_eq!(parse.syntax().text().to_string(), source);
    assert_eq!(parse.diagnostics().len(), 2);
    assert!(
        parse
            .diagnostics()
            .iter()
            .all(
                |diagnostic| diagnostic.code() == DiagnosticCode::ExpectedSyntax
                    && diagnostic.message() == "expected inline content"
            )
    );
    assert_eq!(parse.diagnostics()[0].primary_span().start(), 2);
    assert_eq!(
        parse.diagnostics()[1].primary_span().start(),
        source.find(']').expect("explicit heading has a closer") as u32
    );
}

#[test]
fn non_heading_hash_lines_remain_one_prose_paragraph() {
    let source = "#not_heading\n####### still prose\n\\# forced prose\n";
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty());
    let document = parse.document().expect("valid prose has a document");
    let mut blocks = document.blocks();
    assert!(matches!(blocks.next(), Some(Block::Prose(_))));
    assert!(blocks.next().is_none());
}

#[test]
fn list_forms_are_lossless_grouped_and_expose_typed_markers() {
    let source = "@document {\r\n  - first\r\n  - **second**\r\n  3. third\r\n  1. fourth\r\n  @p [break]\r\n  @list ( kind : .unordered ) {\r\n    @item [explicit]\r\n  }\r\n}\r\n";
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let document = parse.document().expect("valid source has a document");
    let mut blocks = document.blocks();
    let Some(Block::List(unordered)) = blocks.next() else {
        panic!("first block was not an unordered list");
    };
    assert!(unordered.is_markdown());
    assert_eq!(unordered.kind_token().expect("list kind").text(), "-");
    assert_eq!(unordered.items().count(), 2);
    let Some(Block::List(ordered)) = blocks.next() else {
        panic!("second block was not an ordered list");
    };
    assert!(ordered.is_markdown());
    assert_eq!(ordered.kind_token().expect("list kind").text(), "3");
    assert_eq!(ordered.start_token().expect("list start").text(), "3");
    assert_eq!(ordered.items().count(), 2);
    assert!(matches!(blocks.next(), Some(Block::Paragraph(_))));
    let Some(Block::List(explicit)) = blocks.next() else {
        panic!("last block was not an explicit list");
    };
    assert!(!explicit.is_markdown());
    assert_eq!(
        explicit.kind_token().expect("list kind").text(),
        "unordered"
    );
    assert!(explicit.start_token().is_none());
    assert_eq!(explicit.items().count(), 1);
    assert!(blocks.next().is_none());
}

#[test]
fn table_expression_is_lossless_and_exposes_typed_rows_and_cells() {
    let source = concat!(
        "@document {\r\n",
        "  @table(\r\n",
        "    columns: [40mm, 2.5cm, 1in,], // fixed grid\r\n",
        "  ) {\r\n",
        "    @thead { @cell[区域] @cell[金额] @cell[增长] }\r\n",
        "    @row { @cell[华东] @cell[1200] @cell[8%] }\r\n",
        "    @row { @cell[华南] @cell[900] @cell[5%] }\r\n",
        "  }\r\n",
        "}\r\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let document = parse.document().expect("valid source has a document");
    let Some(Block::Table(table)) = document.blocks().next() else {
        panic!("document block was not a table");
    };
    let arguments: Vec<_> = table.arguments().collect();
    assert_eq!(arguments.len(), 1);
    assert_eq!(
        arguments[0].name().expect("argument name").text(),
        "columns"
    );
    let columns = arguments[0]
        .value()
        .expect("columns value")
        .list()
        .expect("columns list");
    assert_eq!(
        columns
            .items()
            .map(|item| item
                .scalar_token()
                .expect("column width")
                .text()
                .to_string())
            .collect::<Vec<_>>(),
        ["40mm", "2.5cm", "1in"]
    );
    assert_eq!(table.items().count(), 3);
}

#[test]
fn image_expression_is_lossless_and_exposes_typed_named_arguments() {
    let source = concat!(
        "@document {\r\n",
        "  @image ( // inline resource\r\n",
        "    source : \"assets/logo.png\",\r\n",
        "    size : { width : 40mm, height : 20mm, },\r\n",
        "    alt : \"公司标志\",\r\n",
        "  )\r\n",
        "}\r\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let document = parse.document().expect("valid source has a document");
    let Some(Block::Image(image)) = document.blocks().next() else {
        panic!("document block was not an image");
    };
    let arguments: Vec<_> = image.arguments().collect();
    assert_eq!(
        arguments
            .iter()
            .map(|argument| argument.name().expect("argument name").text().to_string())
            .collect::<Vec<_>>(),
        ["source", "size", "alt"]
    );
    let dimensions: Vec<_> = arguments[1]
        .value()
        .expect("size value")
        .record()
        .expect("size record")
        .arguments()
        .map(|argument| argument.name().expect("dimension name").text().to_string())
        .collect();
    assert_eq!(dimensions, ["width", "height"]);
}
#[test]
fn field_surface_is_lossless_and_exposes_typed_calls_and_ranges() {
    let source = concat!(
        "@p [第 @word.page() 页，共 @word.pages() 页]\n",
        "@word.toc(\n",
        "  levels: 1..=3,\n",
        "  include_page_numbers: true,\n",
        "  hyperlinks: true,\n",
        ")\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let document = parse.document().expect("valid source has a document");
    let mut blocks = document.blocks();
    let Some(Block::Paragraph(paragraph)) = blocks.next() else {
        panic!("first block was not a paragraph");
    };
    let fields: Vec<_> = paragraph
        .content()
        .expect("paragraph content")
        .items()
        .filter_map(|inline| match inline {
            Inline::Field(field) => Some(field),
            Inline::Text(_)
            | Inline::Value(_)
            | Inline::Strong(_)
            | Inline::Emphasis(_)
            | Inline::Underline(_)
            | Inline::Superscript(_)
            | Inline::Subscript(_)
            | Inline::Strikethrough(_)
            | Inline::Span(_)
            | Inline::Bookmark(_)
            | Inline::Comment(_)
            | Inline::Revision(_)
            | Inline::Note(_)
            | Inline::ContentControl(_)
            | Inline::Break(_)
            | Inline::Tab(_)
            | Inline::Symbol(_)
            | Inline::Link(_)
            | Inline::Image(_)
            | Inline::Math(_)
            | Inline::Cite(_) => None,
        })
        .collect();
    assert_eq!(fields.len(), 2);
    assert_eq!(
        fields[0]
            .call()
            .expect("field call")
            .identifiers()
            .map(|token| token.text().to_owned())
            .collect::<Vec<_>>(),
        ["word", "page"]
    );

    let Some(Block::Toc(toc)) = blocks.next() else {
        panic!("second block was not a TOC");
    };
    let arguments: Vec<_> = toc.arguments().collect();
    assert_eq!(
        arguments
            .iter()
            .map(|argument| argument.name().expect("argument name").text().to_owned())
            .collect::<Vec<_>>(),
        ["levels", "include_page_numbers", "hyperlinks"]
    );
    let bounds = arguments[0]
        .value()
        .expect("levels value")
        .integer_range()
        .expect("integer range")
        .bounds()
        .expect("range bounds");
    assert_eq!((bounds.0.text(), bounds.1.text()), ("1", "3"));
}

#[test]
fn textbox_surface_is_lossless_and_exposes_typed_arguments_and_blocks() {
    let source = concat!(
        "@document {\r\n",
        "  @textbox ( // floating note\r\n",
        "    width : 100pt,\r\n",
        "    height : 50pt,\r\n",
        "    x : -10pt,\r\n",
        "    wrap : .tight,\r\n",
        "    margins : {top: 1pt, right: 2pt, bottom: 1pt, left: 2pt,},\r\n",
        "  ) {\r\n",
        "    @p [Box **body**]\r\n",
        "    @table(columns: [1in]) { @row { @cell[Cell] } }\r\n",
        "  }\r\n",
        "}\r\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let document = parse.document().expect("valid source has a document");
    let Some(Block::Textbox(textbox)) = document.blocks().next() else {
        panic!("document block was not a textbox");
    };
    let arguments: Vec<_> = textbox.arguments().collect();
    assert_eq!(
        arguments
            .iter()
            .map(|argument| argument.name().expect("argument name").text().to_string())
            .collect::<Vec<_>>(),
        ["width", "height", "x", "wrap", "margins"]
    );
    let x_value = arguments[2].value().expect("x value");
    let x_token = x_value.scalar_token().expect("x token");
    assert_eq!(x_token.text(), "10pt");
    assert!(x_value.is_negative());
    let margins = arguments[4]
        .value()
        .expect("margins value")
        .record()
        .expect("margins record");
    assert_eq!(margins.arguments().count(), 4);
    let blocks: Vec<_> = textbox.blocks().collect();
    assert_eq!(blocks.len(), 2);
    assert!(matches!(blocks[0], Block::Paragraph(_)));
    assert!(matches!(blocks[1], Block::Table(_)));
}

#[test]
fn inline_note_surface_is_lossless_and_exposes_typed_kind_and_blocks() {
    let source = concat!(
        "@p [Before @footnote {\n",
        "  @p [Rich **body**]\n",
        "  @list(.unordered) { @item [one] }\n",
        "} after]\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let document = parse.document().expect("valid source has a document");
    let Some(Block::Paragraph(paragraph)) = document.blocks().next() else {
        panic!("note source did not parse as a paragraph");
    };
    let note = paragraph
        .content()
        .expect("paragraph content")
        .items()
        .find_map(|inline| match inline {
            Inline::Note(note) => Some(note),
            Inline::Text(_)
            | Inline::Value(_)
            | Inline::Strong(_)
            | Inline::Emphasis(_)
            | Inline::Field(_)
            | Inline::Underline(_)
            | Inline::Superscript(_)
            | Inline::Subscript(_)
            | Inline::Strikethrough(_)
            | Inline::Span(_)
            | Inline::Comment(_)
            | Inline::Revision(_)
            | Inline::Bookmark(_)
            | Inline::ContentControl(_)
            | Inline::Break(_)
            | Inline::Tab(_)
            | Inline::Symbol(_)
            | Inline::Link(_)
            | Inline::Image(_)
            | Inline::Math(_)
            | Inline::Cite(_) => None,
        })
        .expect("paragraph contains a typed note");
    assert_eq!(note.kind_token().expect("note kind").text(), "footnote");
    let blocks: Vec<_> = note.blocks().collect();
    assert_eq!(blocks.len(), 2);
    assert!(matches!(blocks[0], Block::Paragraph(_)));
    assert!(matches!(blocks[1], Block::List(_)));
}

#[test]
fn inline_comment_surface_is_lossless_and_exposes_arguments_anchor_and_body() {
    let source = concat!(
        "@p [Before @comment(author: \"Alice\", initials: \"AL\")[reviewed **text**]{\n",
        "  @p [Please revise.]\n",
        "  @table(columns: [1in]) { @row { @cell[Cell] } }\n",
        "} after]\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let document = parse.document().expect("valid source has a document");
    let Some(Block::Paragraph(paragraph)) = document.blocks().next() else {
        panic!("comment source did not parse as a paragraph");
    };
    let comment = paragraph
        .content()
        .expect("paragraph content")
        .items()
        .find_map(|inline| match inline {
            Inline::Comment(comment) => Some(comment),
            Inline::Text(_)
            | Inline::Value(_)
            | Inline::Strong(_)
            | Inline::Emphasis(_)
            | Inline::Field(_)
            | Inline::Underline(_)
            | Inline::Superscript(_)
            | Inline::Subscript(_)
            | Inline::Strikethrough(_)
            | Inline::Span(_)
            | Inline::Bookmark(_)
            | Inline::Revision(_)
            | Inline::Note(_)
            | Inline::ContentControl(_)
            | Inline::Break(_)
            | Inline::Tab(_)
            | Inline::Symbol(_)
            | Inline::Link(_)
            | Inline::Image(_)
            | Inline::Math(_)
            | Inline::Cite(_) => None,
        })
        .expect("paragraph contains a typed comment");
    let arguments: Vec<_> = comment.arguments().collect();
    assert_eq!(arguments.len(), 2);
    assert_eq!(arguments[0].name().expect("author name").text(), "author");
    assert_eq!(
        arguments[0]
            .value()
            .expect("author value")
            .scalar_token()
            .expect("author token")
            .text(),
        "\"Alice\""
    );
    assert_eq!(
        arguments[1].name().expect("initials name").text(),
        "initials"
    );
    let anchor: Vec<_> = comment.content().expect("comment anchor").items().collect();
    assert_eq!(anchor.len(), 2);
    assert!(matches!(anchor[0], Inline::Text(_)));
    assert!(matches!(anchor[1], Inline::Strong(_)));
    let blocks: Vec<_> = comment.blocks().collect();
    assert_eq!(blocks.len(), 2);
    assert!(matches!(blocks[0], Block::Paragraph(_)));
    assert!(matches!(blocks[1], Block::Table(_)));
}

#[test]
fn inline_bookmark_surface_is_lossless_and_exposes_argument_and_content() {
    let source = concat!(
        "@p [Before @bookmark(\"gross_margin\")[**Gross** __margin__] after]\n",
        "@p [@word.ref(\"gross_margin\")]\n",
    );
    let parse = Parse::new(source);

    assert!(
        parse.diagnostics().is_empty(),
        "tokens: {:#?}\ndiagnostics: {:#?}",
        super::lexer::Lexer::new(source).lex(),
        parse.diagnostics()
    );
    assert_eq!(parse.syntax().text().to_string(), source);
    let document = parse.document().expect("valid source has a document");
    let Some(Block::Paragraph(paragraph)) = document.blocks().next() else {
        panic!("bookmark source did not parse as a paragraph");
    };
    let bookmark = paragraph
        .content()
        .expect("paragraph content")
        .items()
        .find_map(|inline| match inline {
            Inline::Bookmark(bookmark) => Some(bookmark),
            _ => None,
        })
        .expect("paragraph contains a typed bookmark");
    let arguments: Vec<_> = bookmark.call_arguments().collect();
    assert_eq!(arguments.len(), 1);
    assert!(arguments[0].name().is_none());
    let content: Vec<_> = bookmark
        .content()
        .expect("bookmark content")
        .items()
        .collect();
    assert!(
        content
            .iter()
            .any(|inline| matches!(inline, Inline::Strong(_)))
    );
    assert!(
        content
            .iter()
            .any(|inline| matches!(inline, Inline::Underline(_)))
    );
}
#[test]
fn inline_span_surface_is_lossless_and_exposes_typed_style_argument_and_content() {
    let source = concat!(
        "@document {\r\n",
        "  @p [Before @span(style: styles.code_char) [typed **nested** content] after]\r\n",
        "}\r\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let document = parse.document().expect("valid source has a document");
    let Some(Block::Paragraph(paragraph)) = document.blocks().next() else {
        panic!("span source did not parse as a paragraph");
    };
    let items: Vec<_> = paragraph
        .content()
        .expect("paragraph content")
        .items()
        .collect();
    assert!(matches!(items[0], Inline::Text(_)));
    let Inline::Span(span) = &items[1] else {
        panic!("second inline item was not a span");
    };
    let arguments: Vec<_> = span.call_arguments().collect();
    assert_eq!(arguments.len(), 1);
    assert_eq!(arguments[0].name().expect("argument name").text(), "style");
    let style_tokens: Vec<_> = arguments[0]
        .value()
        .expect("argument value")
        .qualified_name()
        .expect("qualified style name")
        .into_iter()
        .map(|token| token.text().to_string())
        .collect();
    assert_eq!(style_tokens, ["styles", "code_char"]);
    let content: Vec<_> = span.content().expect("span content").items().collect();
    assert_eq!(content.len(), 3);
    assert!(matches!(content[0], Inline::Text(_)));
    assert!(matches!(content[1], Inline::Strong(_)));
    assert!(matches!(content[2], Inline::Text(_)));
    assert!(matches!(items[2], Inline::Text(_)));
}

#[test]
fn inline_revision_surface_is_lossless_and_exposes_arguments_and_content() {
    let source = concat!(
        "@p [Before @del(author: \"Alice\", ",
        "date: \"2026-08-25T10:30:00Z\")[old **text**] after]\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let document = parse.document().expect("valid source has a document");
    let Some(Block::Paragraph(paragraph)) = document.blocks().next() else {
        panic!("revision source did not parse as a paragraph");
    };
    let revision = paragraph
        .content()
        .expect("paragraph content")
        .items()
        .find_map(|inline| match inline {
            Inline::Revision(revision) => Some(revision),
            _ => None,
        })
        .expect("paragraph contains a typed revision");
    assert_eq!(revision.kind_token().expect("revision kind").text(), "del");
    let arguments: Vec<_> = revision.arguments().collect();
    assert_eq!(arguments.len(), 2);
    assert_eq!(arguments[0].name().expect("author name").text(), "author");
    assert_eq!(arguments[1].name().expect("date name").text(), "date");
    let content: Vec<_> = revision
        .content()
        .expect("revision content")
        .items()
        .collect();
    assert_eq!(content.len(), 2);
    assert!(matches!(content[0], Inline::Text(_)));
    assert!(matches!(content[1], Inline::Strong(_)));
}

#[test]
fn empty_list_items_report_exact_syntax_errors_losslessly() {
    let source = "- \n@list(.ordered) {\n  @item []\n}\n";
    let parse = Parse::new(source);

    assert_eq!(parse.syntax().text().to_string(), source);
    assert_eq!(parse.diagnostics().len(), 2);
    assert!(parse.diagnostics().iter().all(|diagnostic| {
        diagnostic.code() == DiagnosticCode::ExpectedSyntax
            && diagnostic.message() == "expected inline content"
    }));
}

#[test]
fn incomplete_and_escaped_list_markers_remain_one_prose_paragraph() {
    let source = "-not a list\n1.not a list\n\\- forced prose\n";
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty());
    assert_eq!(parse.syntax().text().to_string(), source);
    let document = parse.document().expect("valid prose has a document");
    let mut blocks = document.blocks();
    assert!(matches!(blocks.next(), Some(Block::Prose(_))));
    assert!(blocks.next().is_none());
}

#[test]
fn parser_recovers_at_end_of_unclosed_paragraph_and_document() {
    let source = "@document {\n  @p [Hello\n}";
    let parse = Parse::new(source);

    assert_eq!(parse.syntax().text().to_string(), source);
    assert_eq!(parse.diagnostics().len(), 2);
    assert!(
        parse
            .diagnostics()
            .iter()
            .all(|diagnostic| diagnostic.code() == DiagnosticCode::ExpectedSyntax)
    );
    assert_eq!(parse.diagnostics()[0].message(), "expected `]`");
    assert_eq!(parse.diagnostics()[1].message(), "expected `}`");
    assert!(
        parse
            .diagnostics()
            .iter()
            .all(|diagnostic| diagnostic.primary_span().start() == source.len() as u32)
    );
}

#[test]
fn cst_retains_every_source_byte_after_recovery() {
    let source = "@document {\r\n@p [未闭合\r\n// 注释后还有正文";
    let parse = Parse::new(source);

    assert!(!parse.diagnostics().is_empty());
    assert_eq!(parse.syntax().text().to_string(), source);
}

#[test]
fn arbitrary_unicode_is_lossless_and_does_not_panic() {
    let mut corpus = UnicodeCorpus::new(0x8e4d_9a17_d326_4bc1);
    for _ in 0..2_000 {
        let source = corpus.next_source();
        let parse = Parse::new(&source);
        assert_eq!(parse.syntax().text().to_string(), source);
    }
}

#[test]
fn malformed_multiline_expression_recovers_at_end_of_source() {
    let source = "} documentparagraph){文α]{)\nheading(](//a\r\npara\r\npara\r\npara\r\n";
    let parse = Parse::new(source);
    assert_eq!(parse.syntax().text().to_string(), source);
}

struct UnicodeCorpus {
    state: u64,
}

impl UnicodeCorpus {
    const ATOMS: [&'static str; 32] = [
        "",
        "a",
        "文",
        "α",
        "😀",
        "\u{0}",
        "\u{202e}",
        " ",
        "\t",
        "\n",
        "\r\n",
        "{",
        "}",
        "[",
        "]",
        "(",
        ")",
        ":",
        "\\",
        "/",
        "//",
        "# ",
        "---",
        "@",
        "@document",
        "@p",
        "@heading",
        "level",
        "doc",
        "para",
        "\u{301}",
        "é",
    ];

    const fn new(seed: u64) -> Self {
        Self { state: seed }
    }

    fn next_source(&mut self) -> String {
        let atom_count = (self.next_u64() % 40) as usize;
        let mut source = String::new();
        for _ in 0..atom_count {
            let index = (self.next_u64() % Self::ATOMS.len() as u64) as usize;
            source.push_str(Self::ATOMS[index]);
        }
        source
    }

    fn next_u64(&mut self) -> u64 {
        self.state = self
            .state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        self.state
    }
}

#[test]
fn recursive_param_types_collection_literals_and_for_blocks_are_lossless_and_typed() {
    let source = concat!(
        "---\n",
        "params {\n",
        "  rows: list<{\n",
        "    name: string,\n",
        "    cells: list<decimal>,\n",
        "  }>\n",
        "}\n",
        "let defaults = [{ name: \"fallback\", cells: [1.25] }]\n",
        "---\n",
        "@document {\n",
        "  @for row in params.rows {\n",
        "    @for cell in row.cells {\n",
        "      @p [@row.name: @cell]\n",
        "    }\n",
        "  }\n",
        "}\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);

    let params = parse.params().next().expect("one params declaration");
    let property = params.properties().next().expect("one parameter");
    let rows_type = property.param_type().expect("rows has a type");
    assert_eq!(rows_type.name().expect("list type name").text(), "list");
    let row_type = rows_type.item_type().expect("list has an item type");
    assert!(row_type.is_record());
    assert_eq!(
        row_type
            .fields()
            .map(|(name, _)| name.text().to_owned())
            .collect::<Vec<_>>(),
        ["name", "cells"]
    );

    let defaults = parse
        .lets()
        .next()
        .and_then(|binding| binding.value())
        .and_then(|value| value.list())
        .expect("let value is a typed list expression");
    assert_eq!(defaults.items().count(), 1);

    let document = parse.document().expect("valid source has a document");
    let Some(Block::For(rows)) = document.blocks().next() else {
        panic!("document body did not expose the outer for block");
    };
    assert_eq!(rows.binding().expect("row binding").text(), "row");
    assert_eq!(
        rows.iterable()
            .and_then(|iterable| iterable.qualified_name())
            .expect("qualified iterable")
            .iter()
            .map(|token| token.text())
            .collect::<Vec<_>>(),
        ["params", "rows"]
    );
    let Some(Block::For(cells)) = rows.blocks().next() else {
        panic!("outer for body did not expose the inner for block");
    };
    assert_eq!(cells.binding().expect("cell binding").text(), "cell");
    assert!(matches!(cells.blocks().next(), Some(Block::Paragraph(_))));
}

#[test]
fn malformed_recursive_types_and_for_heads_recover_without_losing_following_blocks() {
    let cases = [
        concat!(
            "---\n",
            "params { rows: list<> }\n",
            "---\n",
            "@p [after malformed type]\n",
        ),
        concat!(
            "@for row in params. { @p [inside] }\n",
            "@p [after malformed for]\n",
        ),
    ];

    for source in cases {
        let parse = Parse::new(source);
        assert_eq!(parse.syntax().text().to_string(), source);
        assert!(
            !parse.diagnostics().is_empty(),
            "source unexpectedly parsed: {source}"
        );
        let document = parse
            .document()
            .expect("recovered source retains a document");
        assert!(
            document
                .blocks()
                .any(|block| matches!(block, Block::Paragraph(_))),
            "following paragraph was lost: {source}"
        );
    }
}

#[test]
fn callable_declarations_calls_and_expression_bodies_are_lossless_and_typed() {
    let source = concat!(
        "---\n",
        "fn double(value: int) -> int = value * 2\n",
        "fn quadruple(value: int) -> int = double(value) + double(value)\n",
        "component badge(label: string) -> inline [**@label**]\n",
        "component line(label: string, amount: int = 3) -> blocks {\n",
        "  @p [@badge(label) @quadruple(amount)]\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @line(label: \"Total\")\n",
        "}\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let functions = parse.functions().collect::<Vec<_>>();
    assert_eq!(functions.len(), 2);
    assert_eq!(functions[0].name().expect("function name").text(), "double");
    assert_eq!(functions[0].parameters().count(), 1);
    assert_eq!(
        functions[1].body().expect("function body").calls().count(),
        2
    );

    let components = parse.components().collect::<Vec<_>>();
    assert_eq!(components.len(), 2);
    assert_eq!(components[0].kind(), Some(ComponentKind::Inline));
    assert!(components[0].inline_body().is_some());
    assert_eq!(components[1].kind(), Some(ComponentKind::Blocks));
    assert_eq!(components[1].parameters().count(), 2);

    let document = parse.document().expect("document");
    let Some(Block::Call(call)) = document.blocks().next() else {
        panic!("document call was not exposed as a typed block");
    };
    assert_eq!(
        call.call()
            .and_then(|call| call.callee())
            .expect("callee")
            .text(),
        "line"
    );
    assert!(
        parse
            .syntax()
            .descendants()
            .any(|node| node.kind() == SyntaxKind::CallExpression)
    );
}

#[test]
fn list_comprehension_is_lossless_and_exposes_typed_parts() {
    let source = concat!(
        "---\n",
        "let active = [\n",
        "  office.name\n",
        "  for office in params.offices\n",
        "  if office.active\n",
        "]\n",
        "---\n",
        "@p [x]\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let comprehension = parse
        .syntax()
        .descendants()
        .find_map(ListComprehension::cast)
        .expect("one list comprehension");
    assert_eq!(comprehension.binding().expect("binding").text(), "office");
    let expression_text = |expression: super::Expression| {
        let origin = expression.origin();
        &source[origin.start() as usize..origin.end() as usize]
    };
    assert_eq!(
        expression_text(comprehension.element().expect("element")),
        "office.name"
    );
    assert_eq!(
        expression_text(comprehension.iterable().expect("iterable")),
        "params.offices"
    );
    assert_eq!(
        expression_text(comprehension.filter().expect("filter")),
        "office.active"
    );
}

#[test]
fn enum_option_and_match_forms_are_lossless_and_typed() {
    let source = concat!(
        "---\n",
        "enum Trend { up, flat, down }\n",
        "params { trend: Trend = .up, nickname: option<string> }\n",
        "let label = match params.trend {\n",
        "  .up => \"Rising\"\n",
        "  Trend.flat => \"Steady\"\n",
        "  .down => \"Falling\"\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @match params.trend {\n",
        "    .up => { @p [@label] }\n",
        "    _ => { @p [Other] }\n",
        "  }\n",
        "}\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    assert_eq!(parse.enums().count(), 1);
    assert_eq!(
        parse
            .syntax()
            .descendants()
            .filter(|node| node.kind() == SyntaxKind::MatchExpression)
            .count(),
        1
    );
    assert_eq!(
        parse
            .syntax()
            .descendants()
            .filter(|node| node.kind() == SyntaxKind::MatchBlock)
            .count(),
        1
    );
}

#[test]
fn dynamic_table_row_and_cell_bodies_are_lossless_and_typed() {
    let source = concat!(
        "---\n",
        "params { show: bool, rows: list<string> }\n",
        "---\n",
        "@table(columns: [1in, 1in]) {\n",
        "  @thead {\n",
        "    @cell [Name]\n",
        "    @if params.show { @cell [Value] } @else { @cell [Hidden] }\n",
        "  }\n",
        "  @for item in params.rows {\n",
        "    @row(sdt: { kind: .rich_text }) {\n",
        "      @cell { @p [@item] }\n",
        "      @match params.show {\n",
        "        .yes => { @cell(column_span: 1) [Shown] }\n",
        "        _ => { @cell [Hidden] }\n",
        "      }\n",
        "    }\n",
        "  }\n",
        "}\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let count = |kind| {
        parse
            .syntax()
            .descendants()
            .filter(|node| node.kind() == kind)
            .count()
    };
    assert_eq!(count(SyntaxKind::Table), 1);
    assert_eq!(count(SyntaxKind::TableHeader), 1);
    assert_eq!(count(SyntaxKind::TableRow), 1);
    assert_eq!(count(SyntaxKind::TableCell), 6);
    assert_eq!(count(SyntaxKind::IfBlock), 1);
    assert_eq!(count(SyntaxKind::ForBlock), 1);
    assert_eq!(count(SyntaxKind::MatchBlock), 1);
}

#[test]
fn markup_prose_supports_all_inline_directives_balanced_brackets_and_emails() {
    let source = concat!(
        "# Report for @params.company @span(color: #1F4E79)[Q@{params.quarter}]\n",
        "\n",
        "Contact alice@example.com or see @bookmark(\"details\")[details [1]]@footnote{ Footnote with {braces} }.\n",
        "- Item with @ins(author: \"Bob\")[added] and @del(author: \"Alice\")[old] and @sdt.plain_text(alias: \"Code\")[A-1].\n",
        "第@word.page()页/共@word.pages()页，字面量 \\@mention 和 \\*star\\*。\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let count = |kind| {
        parse
            .syntax()
            .descendants()
            .filter(|node| node.kind() == kind)
            .count()
    };
    assert_eq!(count(SyntaxKind::Heading), 1);
    assert_eq!(count(SyntaxKind::Span), 1);
    assert_eq!(count(SyntaxKind::Bookmark), 1);
    assert_eq!(count(SyntaxKind::Note), 1);
    assert_eq!(count(SyntaxKind::Revision), 2);
    assert_eq!(count(SyntaxKind::ContentControl), 1);
    assert_eq!(count(SyntaxKind::FieldInterpolation), 2);
    assert_eq!(count(SyntaxKind::ValueInterpolation), 2);
}

#[test]
fn breaks_tabs_and_links_are_lossless_and_typed() {
    let source = concat!(
        "@page_break\n",
        "@column_break()\n",
        "Line one @br()Line two @br(clear: .all)Tab @tab()and @link(\"https://example.com\", tooltip: \"Home\")[**Example**] and @link(bookmark: \"sec1\")[Section 1].\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    let count = |kind| {
        parse
            .syntax()
            .descendants()
            .filter(|node| node.kind() == kind)
            .count()
    };
    assert_eq!(count(SyntaxKind::BreakBlock), 2);
    assert_eq!(count(SyntaxKind::InlineBreak), 2);
    assert_eq!(count(SyntaxKind::InlineTab), 1);
    assert_eq!(count(SyntaxKind::Link), 2);
}

#[test]
fn numbering_declarations_nested_lists_and_block_items_are_lossless_and_typed() {
    let source = concat!(
        "---\n",
        "numbering legal {\n",
        "  apply_to_headings: true,\n",
        "  levels: [\n",
        "    { format: .decimal, text: \"%1.\" },\n",
        "    { format: .lower_letter, text: \"(%2)\", restart: 1 },\n",
        "  ]\n",
        "}\n",
        "---\n",
        "- Outer\n",
        "  - Inner\n",
        "    1. Deep\n",
        "@list(numbering.legal, id: \"main\") {\n",
        "  @item {\n",
        "    First paragraph.\n",
        "    @list {\n",
        "      @item [Child]\n",
        "    }\n",
        "  }\n",
        "}\n",
    );
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);
    assert_eq!(parse.numberings().count(), 1);
    assert_eq!(
        parse
            .numberings()
            .next()
            .and_then(|decl| decl.name())
            .map(|token| token.text().to_owned()),
        Some("legal".to_owned())
    );
    let count = |kind| {
        parse
            .syntax()
            .descendants()
            .filter(|node| node.kind() == kind)
            .count()
    };
    assert_eq!(count(SyntaxKind::Numbering), 1);
    assert_eq!(count(SyntaxKind::NumberingProperty), 2);
    assert_eq!(count(SyntaxKind::List), 5);
    assert_eq!(count(SyntaxKind::ListItem), 5);
}

#[test]
fn consecutive_at_interpolations_do_not_suppress_while_emails_stay_literal() {
    let source = concat!(
        "---\n",
        "params { a: string, b: string }\n",
        "let x = \"X\"\n",
        "let y = \"Y\"\n",
        "---\n",
        "@params.a@params.b and @x@y contact alice@example.com.\n",
        "@p[@params.a@params.b / @x@y / bob@example.org]\n",
    );
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);

    let value_interpolations: Vec<String> = parse
        .syntax()
        .descendants()
        .filter(|node| node.kind() == SyntaxKind::ValueInterpolation)
        .map(|node| node.text().to_string())
        .collect();
    assert_eq!(
        value_interpolations,
        vec![
            "@params.a",
            "@params.b",
            "@x",
            "@y",
            "@params.a",
            "@params.b",
            "@x",
            "@y",
        ]
    );
}

#[test]
fn attached_inline_directives_after_ascii_words_parse_while_emails_stay_literal() {
    let source = concat!(
        "OpenCV@cite(\"bradski2000\") and U-Net@word.ref(\"fig_1\") and PyTorch@footnote { Note. } and HFA@math[x^2] and HFA@ins(author: \"Bob\")[v2].\n",
        "Contact alice@example.com, (bob@example.org), or carol@sub.domain.net (work).\n",
        "@p[Bracket OpenCV@cite(\"bradski2000\") and dave@example.com]\n",
    );
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);

    let count = |kind| {
        parse
            .syntax()
            .descendants()
            .filter(|node| node.kind() == kind)
            .count()
    };
    assert_eq!(count(SyntaxKind::Cite), 2);
    assert_eq!(count(SyntaxKind::FieldInterpolation), 1);
    assert_eq!(count(SyntaxKind::Note), 1);
    assert_eq!(count(SyntaxKind::InlineMath), 1);
    assert_eq!(count(SyntaxKind::Revision), 1);
    assert_eq!(count(SyntaxKind::ValueInterpolation), 0);
}

#[test]
fn builtin_style_declarations_and_inline_images_are_lossless_and_typed() {
    let source = concat!(
        "---\n",
        "style word.styles.normal: paragraph { font: { size: 12pt } }\n",
        "style word.styles.heading1: paragraph { alignment: .center }\n",
        "style custom: paragraph { alignment: .left }\n",
        "---\n",
        "@image(source: \"fig.png\", size: { width: 10cm }, alt: \"block\", alignment: .center, keep_with_next: true)\n",
        "Prefix @image(source: \"icon.png\", size: { height: 12pt }, alt: \"inline\") suffix.\n",
        "@image(source: \"lead.png\", size: { width: 12pt }, alt: \"lead\") followed by prose.\n",
        "@p[Inside @image(source: \"p.png\", size: { width: 10pt }, alt: \"in-p\") and @word.style_ref(word.styles.heading1, number: true)]\n",
    );
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);

    let styles: Vec<_> = parse.styles().collect();
    assert_eq!(styles.len(), 3);
    assert!(styles[0].name().is_none());
    assert_eq!(
        styles[0].qualified_name().map(|(name, _)| name),
        Some("word.styles.normal".to_owned())
    );
    assert_eq!(
        styles[0].kind_token().map(|tok| tok.text().to_owned()),
        Some("paragraph".to_owned())
    );
    assert_eq!(
        styles[1].qualified_name().map(|(name, _)| name),
        Some("word.styles.heading1".to_owned())
    );
    assert_eq!(
        styles[2].name().map(|tok| tok.text().to_owned()),
        Some("custom".to_owned())
    );

    let document = parse.document().expect("valid source has document");
    let blocks: Vec<_> = document.blocks().collect();
    assert_eq!(blocks.len(), 3);
    assert!(matches!(blocks[0], Block::Image(_)));
    assert!(matches!(blocks[1], Block::Prose(_)));
    assert!(matches!(blocks[2], Block::Paragraph(_)));
}

#[test]
fn settings_preamble_declaration_is_lossless_and_typed() {
    let source = concat!(
        "---\n",
        "settings {\n",
        "  punctuation_compression: .compress\n",
        "  punctuation_kerning: false\n",
        "  east_asia_layout: true\n",
        "  default_tab_stop: 21pt\n",
        "  latin_language: \"en-US\"\n",
        "  east_asia_language: \"zh-CN\"\n",
        "}\n",
        "---\n",
        "Body\n",
    );
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);

    let settings: Vec<_> = parse.settings().collect();
    assert_eq!(settings.len(), 1);
    let names: Vec<String> = settings[0]
        .properties()
        .filter_map(|prop| prop.name().map(|tok| tok.text().to_owned()))
        .collect();
    assert_eq!(
        names,
        vec![
            "punctuation_compression",
            "punctuation_kerning",
            "east_asia_layout",
            "default_tab_stop",
            "latin_language",
            "east_asia_language",
        ]
    );
}

#[test]
fn inline_symbol_is_lossless_and_typed() {
    let source = concat!(
        "@symbol(font: \"Wingdings 2\", char: \"F052\") Leading prose\n",
        "\n",
        "@p[本论文（@symbol(font: \"Wingdings 2\", char: \"F052\")在授予学位后即可）]\n",
    );
    let parse = Parse::new(source);
    assert!(parse.diagnostics().is_empty(), "{:#?}", parse.diagnostics());
    assert_eq!(parse.syntax().text().to_string(), source);

    let symbol_count = parse
        .syntax()
        .descendants()
        .filter(|node| node.kind() == SyntaxKind::InlineSymbol)
        .count();
    assert_eq!(symbol_count, 2);

    let document = parse.document().expect("valid source has document");
    let blocks: Vec<_> = document.blocks().collect();
    assert_eq!(blocks.len(), 2);
    assert!(matches!(blocks[0], Block::Prose(_)));
    assert!(matches!(blocks[1], Block::Paragraph(_)));
}
