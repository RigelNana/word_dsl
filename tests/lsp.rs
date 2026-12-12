use std::error::Error;
use std::thread;

use lsp_server::{Connection, Message, Notification, Request, RequestId};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, Exit, Initialized,
    Notification as _, PublishDiagnostics,
};
use lsp_types::request::{
    Completion, DocumentSymbolRequest, Formatting, GotoDefinition, HoverRequest, Initialize,
    Shutdown,
};
use lsp_types::{
    ClientCapabilities, CompletionParams, CompletionResponse, DidChangeTextDocumentParams,
    DidCloseTextDocumentParams, DidOpenTextDocumentParams, DocumentFormattingParams,
    DocumentSymbolParams, DocumentSymbolResponse, FormattingOptions, GotoDefinitionParams,
    GotoDefinitionResponse, Hover, HoverContents, HoverParams, InitializeParams, InitializeResult,
    InitializedParams, Position, PublishDiagnosticsParams, TextDocumentContentChangeEvent,
    TextDocumentIdentifier, TextDocumentItem, TextDocumentPositionParams, TextEdit, Uri,
    VersionedTextDocumentIdentifier,
};
use word_dsl::{Formatter, LspServer};

struct TestClient {
    connection: Connection,
    next_id: i32,
    server_thread: Option<thread::JoinHandle<Result<(), String>>>,
}

impl TestClient {
    fn start() -> Result<(Self, InitializeResult), Box<dyn Error>> {
        let (server_conn, client_conn) = Connection::memory();
        let server_thread =
            thread::spawn(move || LspServer::run(server_conn).map_err(|err| err.to_string()));

        let mut client = Self {
            connection: client_conn,
            next_id: 1,
            server_thread: Some(server_thread),
        };

        let init_params = InitializeParams {
            capabilities: ClientCapabilities::default(),
            ..InitializeParams::default()
        };
        let init_result: InitializeResult = client.request::<Initialize>(init_params)?;
        client.notify::<Initialized>(InitializedParams {})?;
        Ok((client, init_result))
    }

    fn request<R>(&mut self, params: R::Params) -> Result<R::Result, Box<dyn Error>>
    where
        R: lsp_types::request::Request,
    {
        let id = RequestId::from(self.next_id);
        self.next_id += 1;
        let request = Request::new(id.clone(), R::METHOD.to_owned(), params);
        self.connection.sender.send(Message::Request(request))?;

        loop {
            let msg = self.connection.receiver.recv()?;
            if let Message::Response(response) = msg {
                assert_eq!(response.id, id);
                match response.response_result {
                    Ok(value) => return Ok(serde_json::from_value(value)?),
                    Err(error) => {
                        return Err(format!("LSP error {}: {}", error.code, error.message).into());
                    }
                }
            }
        }
    }

    fn notify<N>(&self, params: N::Params) -> Result<(), Box<dyn Error>>
    where
        N: lsp_types::notification::Notification,
    {
        let notification = Notification::new(N::METHOD.to_owned(), params);
        self.connection
            .sender
            .send(Message::Notification(notification))?;
        Ok(())
    }

    fn next_diagnostics(&self) -> Result<PublishDiagnosticsParams, Box<dyn Error>> {
        loop {
            let msg = self.connection.receiver.recv()?;
            if let Message::Notification(notification) = msg
                && notification.method == PublishDiagnostics::METHOD
            {
                return Ok(serde_json::from_value(notification.params)?);
            }
        }
    }

    fn shutdown(mut self) -> Result<(), Box<dyn Error>> {
        let _: () = self.request::<Shutdown>(())?;
        self.notify::<Exit>(())?;
        drop(self.connection);
        if let Some(handle) = self.server_thread.take() {
            handle
                .join()
                .map_err(|_| "LSP server thread panicked")?
                .map_err(|err| format!("LSP server returned error: {err}"))?;
        }
        Ok(())
    }
}

fn test_uri(name: &str) -> Uri {
    format!("file:///tmp/{name}")
        .parse()
        .expect("valid test file URI")
}

fn path_to_uri(path: &std::path::Path) -> Uri {
    let raw = path.to_string_lossy();
    let (is_unc, normalized) = if let Some(unc) = raw.strip_prefix(r"\\?\UNC\") {
        (true, unc.replace('\\', "/"))
    } else if let Some(verbatim) = raw.strip_prefix(r"\\?\") {
        (false, verbatim.replace('\\', "/"))
    } else {
        (false, raw.replace('\\', "/"))
    };
    let mut encoded = String::with_capacity(normalized.len() + 16);
    encoded.push_str("file://");
    if !is_unc && !normalized.starts_with('/') {
        encoded.push('/');
    }
    for byte in normalized.as_bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(*byte, b'/' | b'-' | b'_' | b'.' | b'~' | b':');
        if keep {
            encoded.push(*byte as char);
        } else {
            use std::fmt::Write as _;
            let _ = write!(encoded, "%{byte:02X}");
        }
    }
    encoded.parse().expect("valid file URI")
}

#[test]
fn lsp_initialize_publishes_utf16_diagnostics_with_editor_placeholders_and_clears_on_close()
-> Result<(), Box<dyn Error>> {
    let (client, init) = TestClient::start()?;
    assert!(init.capabilities.document_formatting_provider.is_some());
    assert!(init.capabilities.completion_provider.is_some());
    assert!(init.capabilities.document_symbol_provider.is_some());
    assert!(init.capabilities.hover_provider.is_some());
    assert!(init.capabilities.definition_provider.is_some());

    let uri = test_uri("editor_diag.wdsl");
    // Notice: `params.customer` has NO default and NO params.json, yet editor placeholder
    // synthesis allows downstream semantic check to catch `styles.unknown`!
    // Also includes emoji (`🚀` = 2 UTF-16 code units) + CJK (`中` = 1 UTF-16 code unit).
    let broken_source = concat!(
        "---\n",
        "params { customer: string }\n",
        "---\n",
        "🚀中 @span(style: styles.unknown)[@params.customer]\n",
    );
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: broken_source.to_owned(),
        },
    })?;

    let published = client.next_diagnostics()?;
    assert_eq!(published.uri, uri);
    assert_eq!(published.version, Some(1));
    assert!(
        !published.diagnostics.is_empty(),
        "must report unknown style error even without params.json"
    );
    let diag = &published.diagnostics[0];
    assert_eq!(diag.source.as_deref(), Some("word-dsl"));
    assert_eq!(diag.range.start.line, 3);
    // "🚀中 @span(style: " -> 🚀(2) + 中(1) + " @span(style: "(14) = 17 UTF-16 code units
    assert_eq!(diag.range.start.character, 17);

    // Fix the document via didChange -> diagnostics clear
    let valid_source = concat!(
        "---\n",
        "params { customer: string }\n",
        "style highlight: character { font: { bold: true } }\n",
        "---\n",
        "🚀中 @span(style: styles.highlight)[@params.customer]\n",
    );
    client.notify::<DidChangeTextDocument>(DidChangeTextDocumentParams {
        text_document: VersionedTextDocumentIdentifier {
            uri: uri.clone(),
            version: 2,
        },
        content_changes: vec![TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: valid_source.to_owned(),
        }],
    })?;

    let cleared = client.next_diagnostics()?;
    assert_eq!(cleared.version, Some(2));
    assert!(
        cleared.diagnostics.is_empty(),
        "expected no diagnostics, got: {:#?}",
        cleared.diagnostics
    );

    // Close document -> server publishes empty diagnostics
    client.notify::<DidCloseTextDocument>(DidCloseTextDocumentParams {
        text_document: TextDocumentIdentifier { uri: uri.clone() },
    })?;
    let on_close = client.next_diagnostics()?;
    assert!(on_close.diagnostics.is_empty());

    client.shutdown()?;
    Ok(())
}

#[test]
fn lsp_formatting_completion_symbols_hover_and_goto_definition() -> Result<(), Box<dyn Error>> {
    let (mut client, _) = TestClient::start()?;
    let uri = test_uri("rich_nav.wdsl");

    let source = concat!(
        "---\n",
        "params { title: string }\n",
        "enum Status { Draft, Approved }\n",
        "style lead: paragraph { font: { bold: true } }\n",
        "numbering legal {\n",
        "  levels: [{ format: .decimal, text: \"%1.\" }]\n",
        "}\n",
        "---\n",
        "# @params.title\n",
        "\n",
        "@p(style: styles.lead)[状态 @bookmark(\"intro\")[引言] 与 @link(bookmark: \"intro\")[回链]]\n",
        "\n",
        "@list(numbering: numbering.legal, id: \"steps\") {\n",
        "  @item[第一步]\n",
        "}\n",
        "\n",
        "@list(continue_from: \"steps\") {\n",
        "  @item[第二步]\n",
        "}\n",
    );

    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: source.to_owned(),
        },
    })?;
    let diag = client.next_diagnostics()?;
    assert!(
        diag.diagnostics.is_empty(),
        "unexpected diagnostics: {:#?}",
        diag.diagnostics
    );

    // 1. Formatting: clean document returns None; messy document returns canonical TextEdit
    let clean_edits: Option<Vec<TextEdit>> =
        client.request::<Formatting>(DocumentFormattingParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            options: FormattingOptions::default(),
            work_done_progress_params: Default::default(),
        })?;
    let expected_formatted = Formatter::new().format(source);
    if expected_formatted == source {
        assert!(clean_edits.is_none());
    } else {
        let edits = clean_edits.expect("unformatted doc should produce edit");
        assert_eq!(edits.len(), 1);
        assert_eq!(edits[0].new_text, expected_formatted);
    }

    // 2. Document symbols
    let symbols_resp = client.request::<DocumentSymbolRequest>(DocumentSymbolParams {
        text_document: TextDocumentIdentifier { uri: uri.clone() },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let DocumentSymbolResponse::Nested(symbols) =
        symbols_resp.expect("document symbols should be returned")
    else {
        panic!("expected nested DocumentSymbolResponse");
    };
    let symbol_names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(symbol_names.contains(&"title"));
    assert!(symbol_names.contains(&"Status"));
    assert!(symbol_names.contains(&"lead"));
    assert!(symbol_names.contains(&"legal"));
    assert!(symbol_names.contains(&"intro"));

    // 3. Hover & Go-to-Definition on `styles.lead` (line 10: `@p(style: styles.lead)[...`)
    let style_pos = Position::new(10, 18); // inside `lead`
    let hover: Option<Hover> = client.request::<HoverRequest>(HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: style_pos,
        },
        work_done_progress_params: Default::default(),
    })?;
    let HoverContents::Markup(markup) = hover.expect("hover on styles.lead").contents else {
        panic!("expected markdown hover");
    };
    assert!(markup.value.contains("style lead: paragraph"));

    let def = client.request::<GotoDefinition>(GotoDefinitionParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: style_pos,
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let GotoDefinitionResponse::Scalar(loc) = def.expect("definition for styles.lead") else {
        panic!("expected scalar Location");
    };
    assert_eq!(loc.uri, uri);
    assert_eq!(loc.range.start.line, 3); // `style lead: paragraph ...`

    // 4. Go-to-Definition on `numbering.legal` (line 12: `@list(numbering: numbering.legal, ...`)
    let numbering_def = client.request::<GotoDefinition>(GotoDefinitionParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(12, 28), // inside `legal`
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let GotoDefinitionResponse::Scalar(num_loc) =
        numbering_def.expect("definition for numbering.legal")
    else {
        panic!("expected scalar Location");
    };
    assert_eq!(num_loc.range.start.line, 4);

    // 5. Go-to-Definition on `bookmark: "intro"` (line 10) -> `@bookmark("intro")`
    let line10 = source.lines().nth(10).expect("line 10");
    let link_bm_byte =
        line10.find("bookmark: \"intro\"").expect("bookmark arg") + "bookmark: \"".len();
    let link_bm_utf16 = line10[..link_bm_byte].encode_utf16().count() as u32 + 1;
    let bm_def = client.request::<GotoDefinition>(GotoDefinitionParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(10, link_bm_utf16),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let GotoDefinitionResponse::Scalar(bm_loc) = bm_def.expect("definition for bookmark intro")
    else {
        panic!("expected scalar Location");
    };
    assert_eq!(bm_loc.range.start.line, 10);
    assert!(bm_loc.range.start.character < link_bm_utf16);

    // 6. Go-to-Definition on `continue_from: "steps"` (line 16) -> `id: "steps"` (line 12)
    let line16 = source.lines().nth(16).expect("line 16");
    let cf_col = line16.find("\"steps\"").expect("steps string") as u32 + 2;
    let list_def = client.request::<GotoDefinition>(GotoDefinitionParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(16, cf_col),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let GotoDefinitionResponse::Scalar(list_loc) =
        list_def.expect("definition for continue_from steps")
    else {
        panic!("expected scalar Location");
    };
    assert_eq!(list_loc.range.start.line, 12);

    // 7. Completions across contexts: `styles.`, `numbering.`, `Status.`, `format: .`, `@`
    let completion_cases = [
        (
            concat!(
                "---\n",
                "style lead: paragraph { bold: true }\n",
                "---\n",
                "@p(style: styles.)[x]\n",
            ),
            Position::new(3, 17),
            "lead",
        ),
        (
            concat!(
                "---\n",
                "numbering legal { levels: [{ format: .decimal, text: \"%1.\" }] }\n",
                "---\n",
                "@list(kind: .ordered, numbering: numbering.) { @item[x] }\n",
            ),
            Position::new(3, 43),
            "legal",
        ),
        (
            concat!(
                "---\n",
                "enum Status { Draft, Approved }\n",
                "let x = Status.\n",
                "---\n",
                "hi\n",
            ),
            Position::new(2, 15),
            "Approved",
        ),
        (
            concat!(
                "---\n",
                "numbering legal { levels: [{ format: ., text: \"%1.\" }] }\n",
                "---\n",
                "hi\n",
            ),
            Position::new(1, 38),
            "chinese_counting_thousand",
        ),
        ("@\n", Position::new(0, 1), "page_break"),
    ];

    for (idx, (doc_text, pos, expected_label)) in completion_cases.into_iter().enumerate() {
        let comp_uri = test_uri(&format!("comp_{idx}.wdsl"));
        client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: comp_uri.clone(),
                language_id: "word-dsl".to_owned(),
                version: 1,
                text: doc_text.to_owned(),
            },
        })?;
        let _ = client.next_diagnostics()?;

        let resp = client.request::<Completion>(CompletionParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri: comp_uri },
                position: pos,
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            context: None,
        })?;
        let CompletionResponse::Array(items) = resp.expect("completion array") else {
            panic!("expected CompletionResponse::Array");
        };
        assert!(
            items.iter().any(|item| item.label == expected_label),
            "case {idx}: expected completion label `{expected_label}`, got: {:?}",
            items.iter().map(|i| &i.label).collect::<Vec<_>>()
        );
    }

    client.shutdown()?;
    Ok(())
}

#[test]
fn lsp_completes_builtins_and_string_refs_and_navigates_callables_and_enums()
-> Result<(), Box<dyn Error>> {
    let (mut client, _) = TestClient::start()?;
    let uri = test_uri("nav_extra.wdsl");

    let source = concat!(
        "---\n",
        "params { owner: string }\n",
        "enum Level { Low, High }\n",
        "let current = Level.High\n",
        "fn badge(lv: Level) -> string = match lv { Level.Low => \"L\", Level.High => \"H\" }\n",
        "component banner(text: string) -> blocks {\n",
        "  @p[@text]\n",
        "}\n",
        "---\n",
        "@banner(text: badge(current))\n",
        "@p[@params.owner @bookmark(\"anchor\")[A] @link(bookmark: \"anchor\")[B]]\n",
        "@page_break\n",
    );

    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: source.to_owned(),
        },
    })?;
    let diag = client.next_diagnostics()?;
    assert!(diag.diagnostics.is_empty(), "{:#?}", diag.diagnostics);

    // Goto-definition on `Level.High` (`High` on line 3) -> `High` variant on line 2
    let high_col = source
        .lines()
        .nth(3)
        .expect("line 3")
        .find("High")
        .expect("High") as u32
        + 1;
    let enum_def = client.request::<GotoDefinition>(GotoDefinitionParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(3, high_col),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let GotoDefinitionResponse::Scalar(enum_loc) = enum_def.expect("enum variant definition")
    else {
        panic!("expected scalar location");
    };
    assert_eq!(enum_loc.range.start.line, 2);

    // Goto-definition on `banner`, `badge`, `current` on line 9
    for (needle, expected_line) in [("banner", 5_u32), ("badge", 4_u32), ("current", 3_u32)] {
        let col = source
            .lines()
            .nth(9)
            .expect("line 9")
            .find(needle)
            .expect(needle) as u32
            + 1;
        let def = client.request::<GotoDefinition>(GotoDefinitionParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri: uri.clone() },
                position: Position::new(9, col),
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        })?;
        let GotoDefinitionResponse::Scalar(loc) = def.expect(needle) else {
            panic!("expected scalar location for {needle}");
        };
        assert_eq!(
            loc.range.start.line, expected_line,
            "wrong def line for {needle}"
        );
    }

    // Hover on built-in `@page_break` directive (line 11)
    let hover = client.request::<HoverRequest>(HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(11, 3),
        },
        work_done_progress_params: Default::default(),
    })?;
    let HoverContents::Markup(markup) = hover.expect("hover on @page_break").contents else {
        panic!("expected markdown hover");
    };
    assert!(markup.value.contains("@page_break"));

    // String & member completions: `bookmark: "`, `continue_from: "`, `word.`, `sdt.`, `params.`
    let extra_cases = [
        (
            "@p[@bookmark(\"sec_a\")[A] @link(bookmark: \"][B]]\n",
            Position::new(0, 42),
            "sec_a",
        ),
        (
            concat!(
                "@list(kind: .ordered, id: \"proc\") { @item[1] }\n",
                "@list(continue_from: \") { @item[2] }\n",
            ),
            Position::new(1, 22),
            "proc",
        ),
        ("@word.\n", Position::new(0, 6), "page_ref"),
        ("@sdt.\n", Position::new(0, 5), "rich_text"),
        (
            "---\nparams { author_name: string }\n---\n@params.\n",
            Position::new(3, 8),
            "author_name",
        ),
    ];

    for (idx, (doc_text, pos, expected)) in extra_cases.into_iter().enumerate() {
        let comp_uri = test_uri(&format!("extra_comp_{idx}.wdsl"));
        client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: comp_uri.clone(),
                language_id: "word-dsl".to_owned(),
                version: 1,
                text: doc_text.to_owned(),
            },
        })?;
        let _ = client.next_diagnostics()?;
        let resp = client.request::<Completion>(CompletionParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri: comp_uri },
                position: pos,
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            context: None,
        })?;
        let CompletionResponse::Array(items) = resp.expect("completion array") else {
            panic!("expected CompletionResponse::Array");
        };
        assert!(
            items.iter().any(|item| item.label == expected),
            "extra case {idx}: expected `{expected}`, got {:?}",
            items.iter().map(|i| &i.label).collect::<Vec<_>>()
        );
    }

    client.shutdown()?;
    Ok(())
}

#[test]
fn lsp_supports_v029_builtin_styles_style_ref_and_section_completions() -> Result<(), Box<dyn Error>>
{
    let (mut client, _) = TestClient::start()?;
    let uri = test_uri("v029_academic.wdsl");
    let source = concat!(
        "---\n",
        "style word.styles.normal: paragraph { font: { size: 12pt } }\n",
        "style word.styles.heading1: paragraph { alignment: .center }\n",
        "style caption: paragraph { alignment: .center }\n",
        "---\n",
        "@document {\n",
        "  @section(break_type: .odd_page, page_numbering: { format: .upper_roman, start: 1 }) {\n",
        "    @header { @p[@word.style_ref(word.styles.heading1) / @word.style_ref(word.styles.heading2)] }\n",
        "    # 第一章\n",
        "  }\n",
        "}\n",
    );

    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: source.to_owned(),
        },
    })?;
    let diag = client.next_diagnostics()?;
    assert!(
        diag.diagnostics.is_empty(),
        "unexpected diagnostics: {:#?}",
        diag.diagnostics
    );

    // Document symbols contain both built-in overrides and custom style.
    let symbols_resp = client.request::<DocumentSymbolRequest>(DocumentSymbolParams {
        text_document: TextDocumentIdentifier { uri: uri.clone() },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let DocumentSymbolResponse::Nested(symbols) =
        symbols_resp.expect("document symbols should be returned")
    else {
        panic!("expected nested DocumentSymbolResponse");
    };
    let names: Vec<&str> = symbols.iter().map(|s| s.name.as_str()).collect();
    assert!(names.contains(&"word.styles.normal"));
    assert!(names.contains(&"word.styles.heading1"));
    assert!(names.contains(&"caption"));

    // Hover + Go-to-Definition on customized `word.styles.heading1` (line 7)
    let line7 = source.lines().nth(7).expect("line 7");
    let h1_col = line7.find("heading1").expect("heading1") as u32 + 2;
    let hover = client.request::<HoverRequest>(HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(7, h1_col),
        },
        work_done_progress_params: Default::default(),
    })?;
    let HoverContents::Markup(markup) = hover.expect("hover on word.styles.heading1").contents
    else {
        panic!("expected markdown hover");
    };
    assert!(
        markup
            .value
            .contains("style word.styles.heading1: paragraph")
    );

    let def = client.request::<GotoDefinition>(GotoDefinitionParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(7, h1_col),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let GotoDefinitionResponse::Scalar(loc) =
        def.expect("goto-definition for word.styles.heading1")
    else {
        panic!("expected scalar Location");
    };
    assert_eq!(loc.range.start.line, 2);

    // Hover on uncustomized built-in `word.styles.heading2` still provides documentation.
    let h2_col = line7.find("heading2").expect("heading2") as u32 + 2;
    let h2_hover = client.request::<HoverRequest>(HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(7, h2_col),
        },
        work_done_progress_params: Default::default(),
    })?;
    let HoverContents::Markup(h2_markup) =
        h2_hover.expect("hover on word.styles.heading2").contents
    else {
        panic!("expected markdown hover");
    };
    assert!(h2_markup.value.contains("word.styles.heading2"));

    // Completions for `word.`, `word.styles.`, `break_type: .`, and `styles.` isolation.
    let comp_cases = [
        ("@word.\n", Position::new(0, 6), "style_ref", None),
        ("@word.\n", Position::new(0, 6), "styles", None),
        (
            "@p[@word.style_ref(word.styles.)]\n",
            Position::new(0, 31),
            "heading1",
            None,
        ),
        (
            "@section(break_type: .) { @p[x] }\n",
            Position::new(0, 22),
            "odd_page",
            None,
        ),
        (
            concat!(
                "---\n",
                "style word.styles.normal: paragraph {}\n",
                "style body: paragraph {}\n",
                "---\n",
                "@p(style: styles.)[x]\n",
            ),
            Position::new(4, 17),
            "body",
            Some("word.styles.normal"),
        ),
    ];

    for (idx, (doc_text, pos, expected, forbidden)) in comp_cases.into_iter().enumerate() {
        let comp_uri = test_uri(&format!("v029_comp_{idx}.wdsl"));
        client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: comp_uri.clone(),
                language_id: "word-dsl".to_owned(),
                version: 1,
                text: doc_text.to_owned(),
            },
        })?;
        let _ = client.next_diagnostics()?;
        let resp = client.request::<Completion>(CompletionParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri: comp_uri },
                position: pos,
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            context: None,
        })?;
        let CompletionResponse::Array(items) = resp.expect("completion array") else {
            panic!("expected CompletionResponse::Array");
        };
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert!(
            labels.contains(&expected),
            "v029 case {idx}: expected `{expected}`, got {labels:?}"
        );
        if let Some(bad) = forbidden {
            assert!(
                !labels.contains(&bad),
                "v029 case {idx}: must not contain `{bad}`, got {labels:?}"
            );
        }
    }

    client.shutdown()?;
    Ok(())
}

#[test]
fn lsp_supports_v030_settings_doc_grid_and_textbox_visual_completions() -> Result<(), Box<dyn Error>>
{
    let (mut client, _) = TestClient::start()?;

    let uri = test_uri("v030_settings.wdsl");
    let source = concat!(
        "---\n",
        "settings {\n",
        "  punctuation_compression: .compress\n",
        "  east_asia_layout: true\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @section(doc_grid: { type: .lines, line_pitch: 15.6pt }) {\n",
        "    @p[@span(fit_width: 48pt)[日期]]\n",
        "  }\n",
        "}\n",
    );
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: source.to_owned(),
        },
    })?;
    let diag = client.next_diagnostics()?;
    assert!(
        diag.diagnostics.is_empty(),
        "unexpected v030 diagnostics: {:#?}",
        diag.diagnostics
    );

    // Hover on `settings` keyword
    let hover = client.request::<HoverRequest>(HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(1, 2),
        },
        work_done_progress_params: Default::default(),
    })?;
    let HoverContents::Markup(markup) = hover.expect("hover on settings").contents else {
        panic!("expected markdown hover");
    };
    assert!(markup.value.contains("punctuation_compression"));

    // Completions inside `settings { ... }`, `punctuation_compression: .`, `type: .`, `text_direction: .`, `vertical_alignment: .`
    let comp_cases = [
        ("---\n\n---\nBody\n", Position::new(1, 0), "settings"),
        (
            "---\nsettings {\n  \n}\n---\nBody\n",
            Position::new(2, 2),
            "east_asia_layout",
        ),
        (
            "---\nsettings {\n  punctuation_compression: .\n}\n---\nBody\n",
            Position::new(2, 28),
            "compress",
        ),
        (
            "@section(doc_grid: { type: . }) { @p[x] }\n",
            Position::new(0, 28),
            "lines",
        ),
        (
            "@textbox(width: 4cm, height: 2cm, text_direction: .) { @p[x] }\n",
            Position::new(0, 51),
            "vertical_rotated",
        ),
        (
            "@textbox(width: 4cm, height: 2cm, vertical_alignment: .) { @p[x] }\n",
            Position::new(0, 55),
            "top",
        ),
        ("@p[@sym]\n", Position::new(0, 7), "symbol"),
        (
            "---\nstyle word.styles.\n---\nBody\n",
            Position::new(1, 18),
            "toc1",
        ),
    ];

    for (idx, (doc_text, pos, expected)) in comp_cases.into_iter().enumerate() {
        let comp_uri = test_uri(&format!("v030_comp_{idx}.wdsl"));
        client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: comp_uri.clone(),
                language_id: "word-dsl".to_owned(),
                version: 1,
                text: doc_text.to_owned(),
            },
        })?;
        let _ = client.next_diagnostics()?;
        let resp = client.request::<Completion>(CompletionParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri: comp_uri },
                position: pos,
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            context: None,
        })?;
        let CompletionResponse::Array(items) = resp.expect("completion array") else {
            panic!("expected CompletionResponse::Array");
        };
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert!(
            labels.contains(&expected),
            "v030 case {idx}: expected `{expected}`, got {labels:?}"
        );
    }

    client.shutdown()?;
    Ok(())
}

#[test]
fn lsp_supports_v031_math_completions_hover_and_label_navigation() -> Result<(), Box<dyn Error>> {
    let (mut client, _) = TestClient::start()?;
    let uri = test_uri("v031_math.wdsl");
    let source = concat!(
        "---\n",
        "settings {\n",
        "  math: {\n",
        "    font: \"Cambria Math\",\n",
        "    nary_limits: .under_over,\n",
        "  }\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  @math(number: \"(2-1)\", label: \"eq_iou\") { \\mathrm{IoU} = \\frac{|P \\cap G|}{|P \\cup G|} }\n",
        "  @p[如式 @word.ref(\"eq_iou\")，其中 $P$ 为预测区域。]\n",
        "}\n",
    );

    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: source.to_owned(),
        },
    })?;
    let diag = client.next_diagnostics()?;
    assert!(diag.diagnostics.is_empty(), "{:#?}", diag.diagnostics);

    // Go-to-definition from `@word.ref("eq_iou")` -> `@math(label: "eq_iou")` on line 9
    let ref_line = source.lines().nth(10).expect("ref line");
    let ref_col = ref_line.find("eq_iou").expect("eq_iou ref") as u32 + 2;
    let def_resp = client.request::<GotoDefinition>(GotoDefinitionParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(10, ref_col),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let Some(GotoDefinitionResponse::Scalar(loc)) = def_resp else {
        panic!("expected scalar goto-definition location for equation label");
    };
    assert_eq!(loc.range.start.line, 9);

    let comp_cases: Vec<(&str, Position, &str)> = vec![
        ("@ma\n", Position::new(0, 3), "math"),
        (
            "---\nsettings {\n  \n}\n---\nBody\n",
            Position::new(2, 2),
            "math",
        ),
        (
            "---\nsettings { math: { nary_limits: . } }\n---\nBody\n",
            Position::new(1, 33),
            "under_over",
        ),
        (
            "@math(label: \"eq_1\") { x }\n@p[@word.ref(\"\")]\n",
            Position::new(1, 14),
            "eq_1",
        ),
    ];
    for (idx, (doc_text, pos, expected)) in comp_cases.into_iter().enumerate() {
        let comp_uri = test_uri(&format!("v031_comp_{idx}.wdsl"));
        client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
            text_document: TextDocumentItem {
                uri: comp_uri.clone(),
                language_id: "word-dsl".to_owned(),
                version: 1,
                text: doc_text.to_owned(),
            },
        })?;
        let _ = client.next_diagnostics()?;
        let resp = client.request::<Completion>(CompletionParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri: comp_uri },
                position: pos,
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            context: None,
        })?;
        let CompletionResponse::Array(items) = resp.expect("completion array") else {
            panic!("expected CompletionResponse::Array");
        };
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert!(
            labels.contains(&expected),
            "v031 case {idx}: expected `{expected}`, got {labels:?}"
        );
    }

    client.shutdown()?;
    Ok(())
}

#[test]
fn lsp_supports_v032_cross_file_completions_navigation_hover_and_live_diagnostics()
-> Result<(), Box<dyn Error>> {
    use std::fs;
    use tempfile::tempdir;

    let dir = tempdir()?;
    let root = fs::canonicalize(dir.path())?;
    fs::create_dir_all(root.join("templates"))?;
    fs::create_dir_all(root.join("chapters"))?;

    let tpl_path = root.join("templates/heu.wdsl");
    let ch1_path = root.join("chapters/ch1.wdsl");
    let main_path = root.join("main.wdsl");

    let tpl_source = concat!(
        "---\n",
        "preset thesis_page: page { size: .a4, margin: 25mm }\n",
        "style body_cn: paragraph { font: { family: \"SimSun\", size: 12pt } }\n",
        "component cover(title: string) -> blocks {\n",
        "  @section(page: presets.thesis_page) {\n",
        "    @p(style: styles.body_cn)[@title]\n",
        "  }\n",
        "}\n",
        "component chapter() -> blocks {\n",
        "  @section(page: presets.thesis_page) {\n",
        "    @children\n",
        "  }\n",
        "}\n",
        "---\n",
    );
    let ch1_source = concat!(
        "# 第一章\n",
        "@p(style: heu.styles.body_cn)[引言见 @bookmark(\"ch1_bm\")[锚点]]\n",
    );
    let main_source = concat!(
        "---\n",
        "import \"templates/heu.wdsl\" as heu\n",
        "---\n",
        "@document {\n",
        "  @heu.cover(\"论文题目\")\n",
        "  @heu.chapter {\n",
        "    @include(\"chapters/ch1.wdsl\")\n",
        "    @p(style: heu.styles.body_cn)[参见 @word.ref(\"ch1_bm\")]\n",
        "  }\n",
        "  @section(page: heu.thesis_page) { @p[尾节] }\n",
        "}\n",
    );
    fs::write(&tpl_path, tpl_source)?;
    fs::write(&ch1_path, ch1_source)?;
    fs::write(&main_path, main_source)?;

    let root_uri = path_to_uri(&root);
    let tpl_uri = path_to_uri(&tpl_path);
    let ch1_uri = path_to_uri(&ch1_path);
    let main_uri = path_to_uri(&main_path);

    let (server_conn, client_conn) = Connection::memory();
    let server_thread =
        thread::spawn(move || LspServer::run(server_conn).map_err(|err| err.to_string()));
    let mut client = TestClient {
        connection: client_conn,
        next_id: 1,
        server_thread: Some(server_thread),
    };
    #[allow(deprecated)]
    let init_params = InitializeParams {
        root_uri: Some(root_uri),
        capabilities: ClientCapabilities::default(),
        ..InitializeParams::default()
    };
    let _: InitializeResult = client.request::<Initialize>(init_params)?;
    client.notify::<Initialized>(InitializedParams {})?;

    // Open main.wdsl — should compile cleanly with 0 diagnostics.
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: main_uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: main_source.to_owned(),
        },
    })?;
    let diags = client.next_diagnostics()?;
    assert_eq!(diags.uri, main_uri);
    assert!(
        diags.diagnostics.is_empty(),
        "unexpected diagnostics: {diags:#?}"
    );

    // 1. Go-to-definition on `"templates/heu.wdsl"` jumps to templates/heu.wdsl
    let def_import = client.request::<GotoDefinition>(GotoDefinitionParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: main_uri.clone(),
            },
            position: Position::new(1, 12),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let Some(GotoDefinitionResponse::Scalar(loc)) = def_import else {
        panic!("expected go-to-definition for import path");
    };
    assert_eq!(loc.uri, tpl_uri);

    // 2. Go-to-definition on `heu.styles.body_cn` jumps to `body_cn` in templates/heu.wdsl (line 2)
    let def_style = client.request::<GotoDefinition>(GotoDefinitionParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: main_uri.clone(),
            },
            position: Position::new(7, 27),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let Some(GotoDefinitionResponse::Scalar(loc)) = def_style else {
        panic!("expected go-to-definition for heu.styles.body_cn");
    };
    assert_eq!(loc.uri, tpl_uri);
    assert_eq!(loc.range.start.line, 2);

    // 3. Go-to-definition on cross-chapter `@word.ref("ch1_bm")` jumps to chapters/ch1.wdsl (line 1)
    let def_bm = client.request::<GotoDefinition>(GotoDefinitionParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: main_uri.clone(),
            },
            position: Position::new(7, 52),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let Some(GotoDefinitionResponse::Scalar(loc)) = def_bm else {
        panic!("expected go-to-definition for cross-chapter bookmark");
    };
    assert_eq!(loc.uri, ch1_uri);
    assert_eq!(loc.range.start.line, 1);

    // 4. Cross-file hover on `heu.thesis_page` mentions `templates/heu.wdsl`
    let hover = client.request::<HoverRequest>(HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: main_uri.clone(),
            },
            position: Position::new(9, 24),
        },
        work_done_progress_params: Default::default(),
    })?;
    let Hover {
        contents: HoverContents::Markup(markup),
        ..
    } = hover.expect("expected hover for heu.thesis_page")
    else {
        panic!("expected markdown hover");
    };
    assert!(markup.value.contains("preset thesis_page: page"));
    assert!(markup.value.contains("templates/heu.wdsl"));

    // 5. Cross-file completions (`heu.`, `heu.styles.`, `import "`, `@word.ref("`)
    let comp_uri = path_to_uri(&root.join("scratch_comp.wdsl"));
    let comp_doc = concat!(
        "---\n",
        "import \"templates/heu.wdsl\" as heu\n",
        "import \"\n",
        "---\n",
        "@include(\"chapters/ch1.wdsl\")\n",
        "@p(style: heu.styles.)[Hi @word.ref(\" @heu.]\n",
    );
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: comp_uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: comp_doc.to_owned(),
        },
    })?;
    let _ = client.next_diagnostics()?;

    for (pos, expected) in [
        (Position::new(2, 8), "templates/heu.wdsl"),
        (Position::new(5, 21), "body_cn"),
        (Position::new(5, 37), "ch1_bm"),
        (Position::new(5, 43), "cover"),
    ] {
        let resp = client.request::<Completion>(CompletionParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier {
                    uri: comp_uri.clone(),
                },
                position: pos,
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            context: None,
        })?;
        let CompletionResponse::Array(items) = resp.expect("completion array") else {
            panic!("expected completion array");
        };
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert!(
            labels.contains(&expected),
            "at {pos:?}: expected `{expected}`, got {labels:?}"
        );
    }

    // 6. Pure-markup chapter inherits `heu` from open `main.wdsl` for completion!
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: ch1_uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: "@p(style: heu.styles.)[x]\n".to_owned(),
        },
    })?;
    let _ = client.next_diagnostics()?;
    let ch1_comp = client.request::<Completion>(CompletionParams {
        text_document_position: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: ch1_uri.clone(),
            },
            position: Position::new(0, 21),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: None,
    })?;
    let CompletionResponse::Array(ch1_items) = ch1_comp.expect("ch1 completion") else {
        panic!("expected ch1 completion array");
    };
    assert!(
        ch1_items.iter().any(|i| i.label == "body_cn"),
        "expected inherited `body_cn` in pure-markup chapter"
    );

    // Restore ch1_uri back to valid content before testing live dirty-buffer propagation.
    client.notify::<DidChangeTextDocument>(DidChangeTextDocumentParams {
        text_document: VersionedTextDocumentIdentifier {
            uri: ch1_uri.clone(),
            version: 2,
        },
        content_changes: vec![TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: ch1_source.to_owned(),
        }],
    })?;
    // Drain diagnostics for ch1 + open siblings
    for _ in 0..3 {
        let _ = client.next_diagnostics()?;
    }

    // 7. Live dirty-buffer propagation: open `templates/heu.wdsl` and rename `body_cn` in memory!
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: tpl_uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: tpl_source.to_owned(),
        },
    })?;
    let _ = client.next_diagnostics()?;

    client.notify::<DidChangeTextDocument>(DidChangeTextDocumentParams {
        text_document: VersionedTextDocumentIdentifier {
            uri: tpl_uri.clone(),
            version: 2,
        },
        content_changes: vec![TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: tpl_source.replace("body_cn", "body_renamed"),
        }],
    })?;
    let mut main_error_seen = false;
    for _ in 0..4 {
        let published = client.next_diagnostics()?;
        if published.uri == main_uri {
            assert!(
                !published.diagnostics.is_empty(),
                "main.wdsl must immediately diagnose broken dirty-buffer rename in templates/heu.wdsl"
            );
            main_error_seen = true;
            break;
        }
    }
    assert!(
        main_error_seen,
        "expected refreshed diagnostics for main.wdsl"
    );

    client.shutdown()?;
    Ok(())
}

#[test]
fn lsp_supports_cross_file_bibliography_citations_captions_and_live_bib_editing()
-> Result<(), Box<dyn Error>> {
    let dir = tempfile::tempdir()?;
    let root = dir.path();
    std::fs::create_dir_all(root.join("chapters"))?;

    let refs_bib = concat!(
        "@article{ma2024,\n",
        "  author = {Ma, Jun and He, Yuting},\n",
        "  title = {Segment anything in medical images},\n",
        "  journal = {Nature Communications},\n",
        "  year = {2024},\n",
        "  volume = {15},\n",
        "  pages = {654}\n",
        "}\n",
        "\n",
        "@article{yu2024,\n",
        "  author = {于红刚 and 王洛伟},\n",
        "  title = {上消化道内镜人工智能专家共识},\n",
        "  journal = {中华消化内镜杂志},\n",
        "  year = {2024}\n",
        "}\n",
    );
    let ch1_source = concat!(
        "# 第一章\n",
        "\n",
        "参见文献@cite(\"ma2024\")和@word.ref(\"fig_arch\")。\n",
        "@caption(.figure, label: \"fig_arch\")[系统架构图]\n",
    );
    let main_source = concat!(
        "---\n",
        "bibliography \"refs.bib\"\n",
        "---\n",
        "@document {\n",
        "  @include(\"chapters/ch1.wdsl\")\n",
        "  @p[引用@cite(\"ma2024\")与@word.ref(\"fig_arch\")]\n",
        "  @bibliography(style: .gb_t_7714)\n",
        "}\n",
    );

    let refs_path = root.join("refs.bib");
    let ch1_path = root.join("chapters/ch1.wdsl");
    let main_path = root.join("main.wdsl");
    std::fs::write(&refs_path, refs_bib)?;
    std::fs::write(&ch1_path, ch1_source)?;
    std::fs::write(&main_path, main_source)?;

    let to_uri = |p: &std::path::Path| -> Uri {
        let canonical = std::fs::canonicalize(p).expect("canonical path");
        path_to_uri(&canonical)
    };
    let refs_uri = to_uri(&refs_path);
    let ch1_uri = to_uri(&ch1_path);
    let main_uri = to_uri(&main_path);

    let (mut client, _) = TestClient::start()?;

    // 1. Open main.wdsl -> zero diagnostics.
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: main_uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: main_source.to_owned(),
        },
    })?;
    let diag = client.next_diagnostics()?;
    assert_eq!(diag.uri, main_uri);
    assert!(
        diag.diagnostics.is_empty(),
        "expected clean diagnostics, got: {:#?}",
        diag.diagnostics
    );

    // 2. Hover on `@cite("ma2024")` in main.wdsl (line 5: `  @p[引用@cite("ma2024")...]`)
    let hover = client.request::<HoverRequest>(HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: main_uri.clone(),
            },
            position: Position::new(5, 16),
        },
        work_done_progress_params: Default::default(),
    })?;
    let Hover {
        contents: HoverContents::Markup(markup),
        ..
    } = hover.expect("expected hover for @cite(\"ma2024\")")
    else {
        panic!("expected markdown hover");
    };
    assert!(
        markup.value.contains("Segment anything in medical images"),
        "hover should include article title, got: {}",
        markup.value
    );

    // 3. Go-to-definition on `@cite("ma2024")` jumps to `refs.bib` line 0!
    let def = client.request::<GotoDefinition>(GotoDefinitionParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: main_uri.clone(),
            },
            position: Position::new(5, 16),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let GotoDefinitionResponse::Scalar(loc) = def.expect("expected definition for ma2024") else {
        panic!("expected scalar location");
    };
    assert_eq!(loc.uri, refs_uri);
    assert_eq!(loc.range.start.line, 0);

    // 4. Go-to-definition on `@word.ref("fig_arch")` jumps to `chapters/ch1.wdsl` line 3!
    let fig_col = main_source
        .lines()
        .nth(5)
        .expect("line 5")
        .split("fig_arch")
        .next()
        .expect("prefix")
        .encode_utf16()
        .count() as u32;
    let fig_def = client.request::<GotoDefinition>(GotoDefinitionParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: main_uri.clone(),
            },
            position: Position::new(5, fig_col + 1),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let GotoDefinitionResponse::Scalar(fig_loc) =
        fig_def.expect("expected definition for fig_arch")
    else {
        panic!("expected scalar location");
    };
    assert_eq!(fig_loc.uri, ch1_uri);
    assert_eq!(fig_loc.range.start.line, 3);

    // 5. Completions: `bibliography "`, `@cite("`, `@caption(.`, `@word.ref("`
    let comp_uri = to_uri(&root.join("main.wdsl"));
    let comp_text = concat!(
        "---\n",
        "bibliography \"refs.bib\"\n",
        "bibliography \"\n",
        "---\n",
        "@include(\"chapters/ch1.wdsl\")\n",
        "@cite(\"\n",
        "@caption(.\n",
        "@word.ref(\"\n",
    );
    client.notify::<DidChangeTextDocument>(DidChangeTextDocumentParams {
        text_document: VersionedTextDocumentIdentifier {
            uri: comp_uri.clone(),
            version: 2,
        },
        content_changes: vec![TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: comp_text.to_owned(),
        }],
    })?;
    let _ = client.next_diagnostics()?;

    for (pos, expected) in [
        (Position::new(2, 14), "refs.bib"),
        (Position::new(5, 7), "ma2024"),
        (Position::new(5, 7), "yu2024"),
        (Position::new(6, 10), "figure"),
        (Position::new(6, 10), "table"),
        (Position::new(6, 10), "equation"),
        (Position::new(7, 11), "fig_arch"),
    ] {
        let resp = client.request::<Completion>(CompletionParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier {
                    uri: comp_uri.clone(),
                },
                position: pos,
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            context: None,
        })?;
        let CompletionResponse::Array(items) = resp.expect("completion array") else {
            panic!("expected completion array");
        };
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert!(
            labels.contains(&expected),
            "at {pos:?}: expected `{expected}`, got {labels:?}"
        );
    }

    // Restore main_uri to valid source before testing inherited pure-markup completion + live .bib edit
    client.notify::<DidChangeTextDocument>(DidChangeTextDocumentParams {
        text_document: VersionedTextDocumentIdentifier {
            uri: main_uri.clone(),
            version: 3,
        },
        content_changes: vec![TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: main_source.to_owned(),
        }],
    })?;
    let clean = client.next_diagnostics()?;
    assert!(clean.diagnostics.is_empty());

    // 6. Pure-markup chapter inherits `refs.bib` from open `main.wdsl` for `@cite("` completion!
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: ch1_uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: "@cite(\"\n".to_owned(),
        },
    })?;
    let _ = client.next_diagnostics()?;
    let ch1_comp = client.request::<Completion>(CompletionParams {
        text_document_position: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier {
                uri: ch1_uri.clone(),
            },
            position: Position::new(0, 7),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
        context: None,
    })?;
    let CompletionResponse::Array(ch1_items) = ch1_comp.expect("ch1 completion") else {
        panic!("expected ch1 completion array");
    };
    assert!(
        ch1_items.iter().any(|i| i.label == "ma2024"),
        "expected inherited `ma2024` citation key in pure-markup chapter"
    );

    // Restore ch1_uri so main.wdsl is clean again
    client.notify::<DidChangeTextDocument>(DidChangeTextDocumentParams {
        text_document: VersionedTextDocumentIdentifier {
            uri: ch1_uri.clone(),
            version: 2,
        },
        content_changes: vec![TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: ch1_source.to_owned(),
        }],
    })?;
    for _ in 0..2 {
        let _ = client.next_diagnostics()?;
    }

    // 7. Live dirty-buffer edit of `refs.bib`: opening `refs.bib` must NOT publish .wdsl errors
    //    on `refs.bib`, and renaming `ma2024` in memory immediately flags `main.wdsl`!
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: refs_uri.clone(),
            language_id: "bibtex".to_owned(),
            version: 1,
            text: refs_bib.to_owned(),
        },
    })?;
    // `didOpen` on `.bib` refreshes open `.wdsl` docs (main + ch1), NOT refs_uri itself.
    for _ in 0..2 {
        let published = client.next_diagnostics()?;
        assert_ne!(
            published.uri, refs_uri,
            "LSP must not emit .wdsl diagnostics on .bib files"
        );
    }

    client.notify::<DidChangeTextDocument>(DidChangeTextDocumentParams {
        text_document: VersionedTextDocumentIdentifier {
            uri: refs_uri.clone(),
            version: 2,
        },
        content_changes: vec![TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: refs_bib.replace("ma2024", "ma2024_renamed"),
        }],
    })?;
    let mut main_bib_error = false;
    for _ in 0..2 {
        let published = client.next_diagnostics()?;
        assert_ne!(published.uri, refs_uri);
        if published.uri == main_uri {
            assert!(
                published
                    .diagnostics
                    .iter()
                    .any(|d| d.code == Some(lsp_types::NumberOrString::String("WD2104".to_owned()))),
                "expected WD2104 unknown citation key diagnostic on main.wdsl, got: {:#?}",
                published.diagnostics
            );
            main_bib_error = true;
        }
    }
    assert!(
        main_bib_error,
        "expected refreshed WD2104 diagnostic on main.wdsl after editing refs.bib"
    );

    client.shutdown()?;
    Ok(())
}

#[test]
fn lsp_completes_and_hovers_prose_style_and_prose_scope() -> Result<(), Box<dyn Error>> {
    let (mut client, _) = TestClient::start()?;
    let uri = test_uri("prose_style.wdsl");
    let source = concat!(
        "---\n",
        "style body_cn: paragraph {}\n",
        "settings {\n",
        "  \n",
        "}\n",
        "---\n",
        "@prose(styles.body_cn) {\n",
        "  正文\n",
        "}\n",
        "@\n",
        "@prose(.\n",
    );
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: source.to_owned(),
        },
    })?;
    let _ = client.next_diagnostics()?;

    for (pos, expected) in [
        (Position::new(3, 2), "prose_style"),
        (Position::new(9, 1), "prose"),
        (Position::new(10, 8), "none"),
    ] {
        let resp = client.request::<Completion>(CompletionParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri: uri.clone() },
                position: pos,
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            context: None,
        })?;
        let CompletionResponse::Array(items) = resp.expect("completion array") else {
            panic!("expected completion array");
        };
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert!(
            labels.contains(&expected),
            "at {pos:?}: expected `{expected}`, got {labels:?}"
        );
    }

    let hover = client.request::<HoverRequest>(HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(6, 3),
        },
        work_done_progress_params: Default::default(),
    })?;
    let Hover {
        contents: HoverContents::Markup(markup),
        ..
    } = hover.expect("expected hover for @prose")
    else {
        panic!("expected markdown hover");
    };
    assert!(markup.value.contains("@prose"));

    client.shutdown()?;
    Ok(())
}

#[test]
fn lsp_supports_v035_table_styles_and_code_blocks() -> Result<(), Box<dyn Error>> {
    let (mut client, _) = TestClient::start()?;
    let uri = test_uri("v035_table_code.wdsl");
    let source = concat!(
        "---\n",
        "style three_line: table {\n",
        "  layout: .fixed\n",
        "  zebra: { fill: #F6F8FA }\n",
        "}\n",
        "---\n",
        "@table(style: styles.three_line, columns: [3cm, 5cm]) {\n",
        "  @row { @cell[A] @cell[B] }\n",
        "}\n",
        "@code(lang: \"rust\", line_numbers: true, theme: .light) {\n",
        "  fn main() {}\n",
        "}\n",
    );

    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: source.to_owned(),
        },
    })?;
    let diag = client.next_diagnostics()?;
    assert!(
        diag.diagnostics.is_empty(),
        "unexpected v035 diagnostics: {:#?}",
        diag.diagnostics
    );

    // Go-to-definition on `styles.three_line` (line 6) -> `style three_line: table` (line 1)
    let line6 = source.lines().nth(6).expect("line 6");
    let style_col = line6.find("three_line").expect("three_line") as u32 + 2;
    let def = client.request::<GotoDefinition>(GotoDefinitionParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(6, style_col),
        },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    let Some(GotoDefinitionResponse::Scalar(loc)) = def else {
        panic!("expected goto-definition for styles.three_line");
    };
    assert_eq!(loc.range.start.line, 1);

    // Hover on `styles.three_line` shows `style three_line: table`
    let style_hover = client.request::<HoverRequest>(HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(6, style_col),
        },
        work_done_progress_params: Default::default(),
    })?;
    let Hover {
        contents: HoverContents::Markup(markup),
        ..
    } = style_hover.expect("hover on styles.three_line")
    else {
        panic!("expected markdown hover");
    };
    assert!(markup.value.contains("style three_line: table"));

    // Hover on `@code` shows code-block docs
    let code_hover = client.request::<HoverRequest>(HoverParams {
        text_document_position_params: TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(9, 2),
        },
        work_done_progress_params: Default::default(),
    })?;
    let Hover {
        contents: HoverContents::Markup(code_markup),
        ..
    } = code_hover.expect("hover on @code")
    else {
        panic!("expected markdown hover");
    };
    assert!(code_markup.value.contains("@code"));

    // Completions: `styles.` includes `three_line`, table style preamble includes `zebra`, `@` includes `code`, `theme: .` includes `dark`
    let comp_uri = test_uri("v035_comp.wdsl");
    let comp_source = concat!(
        "---\n",
        "style three_line: table {\n",
        "  \n",
        "}\n",
        "---\n",
        "@table(style: styles.) { @row { @cell[x] } }\n",
        "@\n",
        "@code(theme: .) { x }\n",
    );
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: comp_uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: comp_source.to_owned(),
        },
    })?;
    let _ = client.next_diagnostics()?;

    for (pos, expected) in [
        (Position::new(2, 2), "zebra"),
        (Position::new(5, 21), "three_line"),
        (Position::new(6, 1), "code"),
        (Position::new(7, 14), "dark"),
    ] {
        let resp = client.request::<Completion>(CompletionParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier {
                    uri: comp_uri.clone(),
                },
                position: pos,
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            context: None,
        })?;
        let CompletionResponse::Array(items) = resp.expect("completion array") else {
            panic!("expected completion array");
        };
        let labels: Vec<&str> = items.iter().map(|i| i.label.as_str()).collect();
        assert!(
            labels.contains(&expected),
            "v035 completion at {pos:?}: expected `{expected}`, got {labels:?}"
        );
    }

    client.shutdown()?;
    Ok(())
}

#[test]
fn lsp_resolves_parent_entry_and_sibling_assets_without_false_path_errors()
-> Result<(), Box<dyn Error>> {
    use std::fs;
    use tempfile::tempdir;

    let dir = tempdir()?;
    let root = fs::canonicalize(dir.path())?;
    fs::create_dir_all(root.join("assets"))?;
    fs::create_dir_all(root.join("thesis/templates"))?;
    fs::create_dir_all(root.join("thesis/chapters"))?;

    // Minimal valid 1x1 PNG inside `<root>/assets/fig.png`
    let png_bytes = fs::read("tests/assets/tiny.png").unwrap_or_else(|_| {
        // Fallback minimal 1x1 transparent PNG
        vec![
            0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48,
            0x44, 0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00,
            0x00, 0x1F, 0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78,
            0x9C, 0x63, 0x00, 0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00,
            0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
        ]
    });
    fs::write(root.join("assets/fig.png"), &png_bytes)?;
    fs::write(
        root.join("thesis/refs.bib"),
        "@article{knuth1984,\n  author = {Donald E. Knuth},\n  title = {Literate Programming},\n  journal = {The Computer Journal},\n  year = {1984}\n}\n",
    )?;
    let tpl_source = concat!(
        "---\n",
        "style body: paragraph { font: { size: .小四 }, color: #1F4E79 }\n",
        "component cover() -> blocks {\n",
        "  @p(style: styles.body)[@params.author]\n",
        "}\n",
        "---\n",
    );
    let ch1_source = concat!(
        "# 第一章 绪论\n",
        "@p(style: tpl.styles.body)[引用 @cite(\"knuth1984\") 与插图：]\n",
        "@image(source: \"fig.png\", size: { width: 40mm }, alt: \"示例图\")\n",
    );
    let main_source = concat!(
        "---\n",
        "import \"templates/tpl.wdsl\" as tpl\n",
        "bibliography \"refs.bib\"\n",
        "params { author: string = \"张三\" }\n",
        "---\n",
        "@document {\n",
        "  @tpl.cover()\n",
        "  @include \"chapters/ch1.wdsl\"\n",
        "  @bibliography(style: .gb_t_7714)\n",
        "}\n",
    );
    fs::write(root.join("thesis/templates/tpl.wdsl"), tpl_source)?;
    fs::write(root.join("thesis/chapters/ch1.wdsl"), ch1_source)?;
    fs::write(root.join("thesis/main.wdsl"), main_source)?;

    let to_uri = path_to_uri;
    let (server_conn, client_conn) = Connection::memory();
    let server_thread =
        thread::spawn(move || LspServer::run(server_conn).map_err(|err| err.to_string()));
    let mut client = TestClient {
        connection: client_conn,
        next_id: 1,
        server_thread: Some(server_thread),
    };
    #[allow(deprecated)]
    let init_params = InitializeParams {
        root_uri: Some(to_uri(&root)),
        capabilities: ClientCapabilities::default(),
        ..InitializeParams::default()
    };
    let _: InitializeResult = client.request::<Initialize>(init_params)?;
    client.notify::<Initialized>(InitializedParams {})?;

    // Opening `chapters/ch1.wdsl` WITHOUT opening `main.wdsl` must still produce 0 false errors!
    let ch1_uri = to_uri(&root.join("thesis/chapters/ch1.wdsl"));
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: ch1_uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: ch1_source.to_owned(),
        },
    })?;
    let ch1_diag = client.next_diagnostics()?;
    assert!(
        ch1_diag.diagnostics.is_empty(),
        "expected 0 diagnostics in ch1.wdsl via disk parent main.wdsl, got: {:#?}",
        ch1_diag.diagnostics
    );

    // Real typo inside `ch1.wdsl` is still diagnosed on exact local line!
    client.notify::<DidChangeTextDocument>(DidChangeTextDocumentParams {
        text_document: VersionedTextDocumentIdentifier {
            uri: ch1_uri.clone(),
            version: 2,
        },
        content_changes: vec![TextDocumentContentChangeEvent {
            range: None,
            range_length: None,
            text: "# 第一章\n@p(style: tpl.styles.body)[@cite(\"missing_key\")]\n".to_owned(),
        }],
    })?;
    let typo_diag = client.next_diagnostics()?;
    assert!(
        typo_diag
            .diagnostics
            .iter()
            .any(|d| d.message.contains("missing_key") && d.range.start.line == 1),
        "expected local citation typo on line 1, got: {:#?}",
        typo_diag.diagnostics
    );

    // Opening `templates/tpl.wdsl` (which references `params.author` declared in `main.wdsl`) has 0 errors!
    let tpl_uri = to_uri(&root.join("thesis/templates/tpl.wdsl"));
    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: tpl_uri,
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: tpl_source.to_owned(),
        },
    })?;
    let tpl_diag = client.next_diagnostics()?;
    assert!(
        tpl_diag.diagnostics.is_empty(),
        "expected 0 diagnostics in tpl.wdsl via parent main.wdsl, got: {:#?}",
        tpl_diag.diagnostics
    );

    client.shutdown()?;
    Ok(())
}

#[test]
fn lsp_supports_folding_colors_links_highlights_references_rename_signature_inlay_semantic_and_workspace_symbols()
-> Result<(), Box<dyn Error>> {
    use lsp_types::request::{
        ColorPresentationRequest, DocumentColor, DocumentHighlightRequest, DocumentLinkRequest,
        FoldingRangeRequest, InlayHintRequest, PrepareRenameRequest, References, Rename,
        SemanticTokensFullRequest, SignatureHelpRequest, WorkspaceSymbolRequest,
    };
    use lsp_types::{
        Color, ColorPresentationParams, DocumentColorParams, DocumentHighlightParams,
        DocumentLinkParams, FoldingRangeParams, InlayHintLabel, InlayHintParams,
        PrepareRenameResponse, Range, ReferenceContext, ReferenceParams, RenameParams,
        SemanticTokensParams, SemanticTokensResult, SignatureHelpParams, WorkspaceSymbolParams,
        WorkspaceSymbolResponse,
    };

    let (mut client, _) = TestClient::start()?;
    let uri = test_uri("rich_features.wdsl");
    let source = concat!(
        "---\n",
        "style body_cn: paragraph {\n",
        "  font: { size: .小四 }\n",
        "  color: #1F4E79\n",
        "}\n",
        "component greet(name: string, count: int = 1) -> blocks {\n",
        "  @p(style: styles.body_cn)[Hi @name]\n",
        "}\n",
        "---\n",
        "@document {\n",
        "  # 第一章\n",
        "  @p(style: styles.body_cn)[见 @bookmark(\"bm_intro\")[引言] 与 @word.ref(\"bm_intro\") 和 @link(\"https://example.com\")[官网]]\n",
        "  @greet(\"Ada\", 2)\n",
        "  # 第二章\n",
        "  @p(style: styles.body_cn)[第二章正文]\n",
        "}\n",
    );

    client.notify::<DidOpenTextDocument>(DidOpenTextDocumentParams {
        text_document: TextDocumentItem {
            uri: uri.clone(),
            language_id: "word-dsl".to_owned(),
            version: 1,
            text: source.to_owned(),
        },
    })?;
    let diag = client.next_diagnostics()?;
    assert!(diag.diagnostics.is_empty(), "{:#?}", diag.diagnostics);

    // 1. Folding ranges (preamble + styles + document + chapters)
    let folds = client
        .request::<FoldingRangeRequest>(FoldingRangeParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        })?
        .expect("folding ranges");
    assert!(
        folds.iter().any(|f| f.start_line == 0 && f.end_line == 8),
        "expected preamble fold 0..8, got {folds:?}"
    );
    assert!(
        folds.iter().any(|f| f.start_line == 10 && f.end_line == 12),
        "expected chapter 1 heading fold 10..12, got {folds:?}"
    );

    // 2. Document colors & color presentations (`#1F4E79` on line 3)
    let colors = client.request::<DocumentColor>(DocumentColorParams {
        text_document: TextDocumentIdentifier { uri: uri.clone() },
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    assert_eq!(colors.len(), 1);
    assert_eq!(colors[0].range.start.line, 3);
    let pres = client.request::<ColorPresentationRequest>(ColorPresentationParams {
        text_document: TextDocumentIdentifier { uri: uri.clone() },
        color: Color {
            red: 1.0,
            green: 0.0,
            blue: 0.5,
            alpha: 1.0,
        },
        range: colors[0].range,
        work_done_progress_params: Default::default(),
        partial_result_params: Default::default(),
    })?;
    assert_eq!(pres[0].label, "#FF0080");

    // 3. Document links (`https://example.com`)
    let links = client
        .request::<DocumentLinkRequest>(DocumentLinkParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        })?
        .expect("document links");
    assert!(
        links.iter().any(|l| l
            .target
            .as_ref()
            .is_some_and(|u| u.as_str() == "https://example.com")),
        "expected external link, got {links:?}"
    );

    // 4. Document highlights, references, prepareRename & rename on `body_cn` (line 1, col 7)
    let highlights = client
        .request::<DocumentHighlightRequest>(DocumentHighlightParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri: uri.clone() },
                position: Position::new(1, 7),
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        })?
        .expect("document highlights");
    assert_eq!(
        highlights.len(),
        4,
        "1 decl + 3 refs for body_cn: {highlights:?}"
    );

    let refs = client
        .request::<References>(ReferenceParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri: uri.clone() },
                position: Position::new(1, 7),
            },
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            context: ReferenceContext {
                include_declaration: true,
            },
        })?
        .expect("references");
    assert_eq!(refs.len(), 4);

    let prep = client
        .request::<PrepareRenameRequest>(TextDocumentPositionParams {
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            position: Position::new(1, 7),
        })?
        .expect("prepare rename");
    let PrepareRenameResponse::RangeWithPlaceholder { placeholder, .. } = prep else {
        panic!("expected RangeWithPlaceholder");
    };
    assert_eq!(placeholder, "body_cn");

    let edit = client
        .request::<Rename>(RenameParams {
            text_document_position: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri: uri.clone() },
                position: Position::new(1, 7),
            },
            new_name: "thesis_body".to_owned(),
            work_done_progress_params: Default::default(),
        })?
        .expect("rename workspace edit");
    let file_edits = edit
        .changes
        .expect("changes")
        .remove(&uri)
        .expect("uri edits");
    assert_eq!(file_edits.len(), 4);
    assert!(file_edits.iter().all(|e| e.new_text == "thesis_body"));

    // 5. Signature help inside `@greet("Ada", 2)` on line 12 (second param!)
    let sig = client
        .request::<SignatureHelpRequest>(SignatureHelpParams {
            text_document_position_params: TextDocumentPositionParams {
                text_document: TextDocumentIdentifier { uri: uri.clone() },
                position: Position::new(12, 16),
            },
            work_done_progress_params: Default::default(),
            context: None,
        })?
        .expect("signature help");
    assert!(
        sig.signatures[0]
            .label
            .contains("component greet(name: string, count: int)")
    );
    assert_eq!(sig.active_parameter, Some(1));

    // 6. Inlay hints (`.小四` -> `: 12pt`, `@word.ref("bm_intro")` -> ` → 引言`)
    let hints = client
        .request::<InlayHintRequest>(InlayHintParams {
            work_done_progress_params: Default::default(),
            text_document: TextDocumentIdentifier { uri: uri.clone() },
            range: Range::new(Position::new(0, 0), Position::new(16, 0)),
        })?
        .expect("inlay hints");
    let hint_labels: Vec<String> = hints
        .iter()
        .map(|h| match &h.label {
            InlayHintLabel::String(s) => s.clone(),
            InlayHintLabel::LabelParts(parts) => parts.iter().map(|p| p.value.as_str()).collect(),
        })
        .collect();
    assert!(
        hint_labels.iter().any(|l| l.contains("12pt")),
        "expected `.小四` -> `12pt` hint, got {hint_labels:?}"
    );
    assert!(
        hint_labels.iter().any(|l| l.contains("引言")),
        "expected bookmark preview hint, got {hint_labels:?}"
    );

    // 7. Semantic tokens
    let sem = client
        .request::<SemanticTokensFullRequest>(SemanticTokensParams {
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
            text_document: TextDocumentIdentifier { uri: uri.clone() },
        })?
        .expect("semantic tokens");
    let SemanticTokensResult::Tokens(tokens) = sem else {
        panic!("expected full semantic tokens");
    };
    assert!(
        tokens.data.len() > 15,
        "expected rich semantic tokens, got {}",
        tokens.data.len()
    );

    // 8. Workspace symbols
    let ws = client
        .request::<WorkspaceSymbolRequest>(WorkspaceSymbolParams {
            query: "body_cn".to_owned(),
            work_done_progress_params: Default::default(),
            partial_result_params: Default::default(),
        })?
        .expect("workspace symbols");
    let WorkspaceSymbolResponse::Flat(syms) = ws else {
        panic!("expected flat workspace symbols");
    };
    assert!(syms.iter().any(|s| s.name == "body_cn"));

    client.shutdown()?;
    Ok(())
}
