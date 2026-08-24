use super::Parse;
use crate::DiagnosticCode;

#[test]
fn cst_retains_every_source_byte() {
    let source = "// lead\r\ndocument {\n  // body\n  paragraph [ 你好 // literal ]\n}\n";
    let parse = Parse::new(source);

    assert!(parse.diagnostics().is_empty());
    assert_eq!(parse.syntax().text().to_string(), source);
}

#[test]
fn parser_recovers_at_end_of_unclosed_paragraph_and_document() {
    let source = "document {\n  paragraph [Hello\n}";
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
    let source = "document {\r\nparagraph [未闭合\r\n// 注释后还有正文";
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

struct UnicodeCorpus {
    state: u64,
}

impl UnicodeCorpus {
    const ATOMS: [&'static str; 24] = [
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
        "\\",
        "/",
        "//",
        "document",
        "paragraph",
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
