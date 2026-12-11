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
