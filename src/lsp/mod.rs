use std::error::Error;
use std::path::PathBuf;

use indexmap::IndexMap;
use lsp_server::{Connection, ErrorCode, ExtractError, Message, Notification, Request, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, DidSaveTextDocument,
    Notification as _, PublishDiagnostics,
};
use lsp_types::request::{
    Completion, DocumentSymbolRequest, Formatting, GotoDefinition, HoverRequest, Request as _,
};
use lsp_types::{
    CompletionOptions, CompletionResponse, DiagnosticSeverity, DocumentSymbolResponse,
    HoverProviderCapability, NumberOrString, OneOf, PublishDiagnosticsParams, ServerCapabilities,
    TextDocumentSyncCapability, TextDocumentSyncKind, TextEdit, Uri,
};

use crate::asset::{AssetStore, FileSystemAssetStore};
use crate::compiler::Compiler;
use crate::format::Formatter;
use crate::source::SourceFile;
use crate::syntax::Parse;

mod completion;
mod index;
mod navigation;

use completion::CompletionEngine;
use index::{DocumentIndex, SourcePositions};
use navigation::NavigationEngine;

/// Language Server Protocol (LSP) server for Word DSL over stdio or an in-memory transport.
///
/// Reuses the real [`Compiler`] pipeline (with editor placeholder synthesis for missing `params`)
/// and lossless CST [`Formatter`] so editor diagnostics and formatting stay identical to the CLI.
#[derive(Debug, Default)]
pub struct LspServer {
    documents: IndexMap<Uri, OpenDocument>,
}

#[derive(Clone, Debug)]
struct OpenDocument {
    text: String,
    version: Option<i32>,
}

struct MissingEditorAssetStore;

impl AssetStore for MissingEditorAssetStore {
    type Error = &'static str;

    fn load(&self, _key: &str) -> Result<Vec<u8>, Self::Error> {
        Err("no asset store available for unsaved document URI")
    }
}

impl LspServer {
    /// Creates an empty LSP server session.
    pub fn new() -> Self {
        Self::default()
    }

    /// Runs the LSP server over standard input and standard output until the client exits.
    ///
    /// # Errors
    ///
    /// Returns an error if the LSP handshake, transport I/O, or protocol framing fails.
    pub fn stdio() -> Result<(), Box<dyn Error>> {
        let (connection, io_threads) = Connection::stdio();
        let result = Self::run(connection);
        io_threads.join()?;
        result
    }

    /// Runs the LSP server over an arbitrary [`lsp_server::Connection`] (including in-memory
    /// connections for deterministic integration tests).
    ///
    /// # Errors
    ///
    /// Returns an error if initialization, shutdown, or message transport fails.
    pub fn run(connection: Connection) -> Result<(), Box<dyn Error>> {
        let capabilities = serde_json::to_value(Self::capabilities())?;
        let _init_params = connection.initialize(capabilities)?;
        let mut server = Self::new();
        server.main_loop(&connection)?;
        Ok(())
    }

    fn capabilities() -> ServerCapabilities {
        ServerCapabilities {
            text_document_sync: Some(TextDocumentSyncCapability::Kind(TextDocumentSyncKind::FULL)),
            document_formatting_provider: Some(OneOf::Left(true)),
            completion_provider: Some(CompletionOptions {
                trigger_characters: Some(vec![
                    "@".to_owned(),
                    ".".to_owned(),
                    ":".to_owned(),
                    "\"".to_owned(),
                ]),
                ..CompletionOptions::default()
            }),
            document_symbol_provider: Some(OneOf::Left(true)),
            hover_provider: Some(HoverProviderCapability::Simple(true)),
            definition_provider: Some(OneOf::Left(true)),
            ..ServerCapabilities::default()
        }
    }

    fn main_loop(&mut self, connection: &Connection) -> Result<(), Box<dyn Error>> {
        for message in &connection.receiver {
            match message {
                Message::Request(request) => {
                    if connection.handle_shutdown(&request)? {
                        return Ok(());
                    }
                    let response = self.handle_request(request);
                    connection.sender.send(Message::Response(response))?;
                }
                Message::Notification(notification) => {
                    self.handle_notification(connection, notification)?;
                }
                Message::Response(_) => {}
            }
        }
        Ok(())
    }

    fn handle_notification(
        &mut self,
        connection: &Connection,
        notification: Notification,
    ) -> Result<(), Box<dyn Error>> {
        let notification = match notification
            .extract::<lsp_types::DidOpenTextDocumentParams>(DidOpenTextDocument::METHOD)
        {
            Ok(params) => {
                let uri = params.text_document.uri;
                self.documents.insert(
                    uri.clone(),
                    OpenDocument {
                        text: params.text_document.text,
                        version: Some(params.text_document.version),
                    },
                );
                self.publish_diagnostics(connection, &uri)?;
                return Ok(());
            }
            Err(ExtractError::MethodMismatch(notification)) => notification,
            Err(ExtractError::JsonError { .. }) => return Ok(()),
        };

        let notification = match notification
            .extract::<lsp_types::DidChangeTextDocumentParams>(DidChangeTextDocument::METHOD)
        {
            Ok(params) => {
                let uri = params.text_document.uri;
                if let Some(last_change) = params.content_changes.into_iter().last() {
                    self.documents.insert(
                        uri.clone(),
                        OpenDocument {
                            text: last_change.text,
                            version: Some(params.text_document.version),
                        },
                    );
                    self.publish_diagnostics(connection, &uri)?;
                }
                return Ok(());
            }
            Err(ExtractError::MethodMismatch(notification)) => notification,
            Err(ExtractError::JsonError { .. }) => return Ok(()),
        };

        let notification = match notification
            .extract::<lsp_types::DidSaveTextDocumentParams>(DidSaveTextDocument::METHOD)
        {
            Ok(params) => {
                let uri = params.text_document.uri;
                if let Some(text) = params.text
                    && let Some(doc) = self.documents.get_mut(&uri)
                {
                    doc.text = text;
                }
                if self.documents.contains_key(&uri) {
                    self.publish_diagnostics(connection, &uri)?;
                }
                return Ok(());
            }
            Err(ExtractError::MethodMismatch(notification)) => notification,
            Err(ExtractError::JsonError { .. }) => return Ok(()),
        };

        let _ = match notification
            .extract::<lsp_types::DidCloseTextDocumentParams>(DidCloseTextDocument::METHOD)
        {
            Ok(params) => {
                let uri = params.text_document.uri;
                self.documents.shift_remove(&uri);
                self.clear_diagnostics(connection, uri)?;
                return Ok(());
            }
            Err(ExtractError::MethodMismatch(notification)) => notification,
            Err(ExtractError::JsonError { .. }) => return Ok(()),
        };

        Ok(())
    }

    fn handle_request(&self, request: Request) -> Response {
        let request =
            match request.extract::<lsp_types::DocumentFormattingParams>(Formatting::METHOD) {
                Ok((id, params)) => return self.handle_formatting(id, params),
                Err(ExtractError::MethodMismatch(request)) => request,
                Err(ExtractError::JsonError { method, error }) => {
                    return Response::new_err(
                        lsp_server::RequestId::from(0),
                        ErrorCode::InvalidParams as i32,
                        format!("invalid params for {method}: {error}"),
                    );
                }
            };

        let request = match request.extract::<lsp_types::CompletionParams>(Completion::METHOD) {
            Ok((id, params)) => return self.handle_completion(id, params),
            Err(ExtractError::MethodMismatch(request)) => request,
            Err(ExtractError::JsonError { method, error }) => {
                return Response::new_err(
                    lsp_server::RequestId::from(0),
                    ErrorCode::InvalidParams as i32,
                    format!("invalid params for {method}: {error}"),
                );
            }
        };

        let request = match request
            .extract::<lsp_types::DocumentSymbolParams>(DocumentSymbolRequest::METHOD)
        {
            Ok((id, params)) => return self.handle_document_symbols(id, params),
            Err(ExtractError::MethodMismatch(request)) => request,
            Err(ExtractError::JsonError { method, error }) => {
                return Response::new_err(
                    lsp_server::RequestId::from(0),
                    ErrorCode::InvalidParams as i32,
                    format!("invalid params for {method}: {error}"),
                );
            }
        };

        let request = match request.extract::<lsp_types::HoverParams>(HoverRequest::METHOD) {
            Ok((id, params)) => return self.handle_hover(id, params),
            Err(ExtractError::MethodMismatch(request)) => request,
            Err(ExtractError::JsonError { method, error }) => {
                return Response::new_err(
                    lsp_server::RequestId::from(0),
                    ErrorCode::InvalidParams as i32,
                    format!("invalid params for {method}: {error}"),
                );
            }
        };

        let request =
            match request.extract::<lsp_types::GotoDefinitionParams>(GotoDefinition::METHOD) {
                Ok((id, params)) => return self.handle_goto_definition(id, params),
                Err(ExtractError::MethodMismatch(request)) => request,
                Err(ExtractError::JsonError { method, error }) => {
                    return Response::new_err(
                        lsp_server::RequestId::from(0),
                        ErrorCode::InvalidParams as i32,
                        format!("invalid params for {method}: {error}"),
                    );
                }
            };

        Response::new_err(
            request.id,
            ErrorCode::MethodNotFound as i32,
            format!("unsupported LSP request method `{}`", request.method),
        )
    }

    fn handle_formatting(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::DocumentFormattingParams,
    ) -> Response {
        let Some(doc) = self.documents.get(&params.text_document.uri) else {
            return Response::new_ok(id, Option::<Vec<TextEdit>>::None);
        };
        let formatted = Formatter::new().format(&doc.text);
        if formatted == doc.text {
            return Response::new_ok(id, Option::<Vec<TextEdit>>::None);
        }
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<Vec<TextEdit>>::None);
        };
        let edit = TextEdit {
            range: SourcePositions::full_document_range(&source),
            new_text: formatted,
        };
        Response::new_ok(id, Some(vec![edit]))
    }

    fn handle_completion(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::CompletionParams,
    ) -> Response {
        let uri = &params.text_document_position.text_document.uri;
        let Some(doc) = self.documents.get(uri) else {
            return Response::new_ok(id, Option::<CompletionResponse>::None);
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<CompletionResponse>::None);
        };
        let offset = SourcePositions::byte_offset(&source, params.text_document_position.position);
        let parse = Parse::new(source.text());
        let index = DocumentIndex::build(&parse);
        let items = CompletionEngine::complete(source.text(), offset, &parse, &index);
        Response::new_ok(id, Some(CompletionResponse::Array(items)))
    }

    fn handle_document_symbols(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::DocumentSymbolParams,
    ) -> Response {
        let Some(doc) = self.documents.get(&params.text_document.uri) else {
            return Response::new_ok(id, Option::<DocumentSymbolResponse>::None);
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<DocumentSymbolResponse>::None);
        };
        let parse = Parse::new(source.text());
        let index = DocumentIndex::build(&parse);
        let symbols = NavigationEngine::document_symbols(&source, &index);
        Response::new_ok(id, Some(DocumentSymbolResponse::Nested(symbols)))
    }

    fn handle_hover(&self, id: lsp_server::RequestId, params: lsp_types::HoverParams) -> Response {
        let uri = &params.text_document_position_params.text_document.uri;
        let Some(doc) = self.documents.get(uri) else {
            return Response::new_ok(id, Option::<lsp_types::Hover>::None);
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<lsp_types::Hover>::None);
        };
        let offset =
            SourcePositions::byte_offset(&source, params.text_document_position_params.position);
        let parse = Parse::new(source.text());
        let index = DocumentIndex::build(&parse);
        let hover = NavigationEngine::hover(&source, &parse, offset, &index);
        Response::new_ok(id, hover)
    }

    fn handle_goto_definition(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::GotoDefinitionParams,
    ) -> Response {
        let uri = &params.text_document_position_params.text_document.uri;
        let Some(doc) = self.documents.get(uri) else {
            return Response::new_ok(id, Option::<lsp_types::GotoDefinitionResponse>::None);
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<lsp_types::GotoDefinitionResponse>::None);
        };
        let offset =
            SourcePositions::byte_offset(&source, params.text_document_position_params.position);
        let parse = Parse::new(source.text());
        let index = DocumentIndex::build(&parse);
        let target = NavigationEngine::goto_definition(&source, uri, &parse, offset, &index);
        Response::new_ok(id, target)
    }

    fn publish_diagnostics(
        &self,
        connection: &Connection,
        uri: &Uri,
    ) -> Result<(), Box<dyn Error>> {
        let Some(doc) = self.documents.get(uri) else {
            return Ok(());
        };
        let raw_diagnostics = Self::diagnose_document(uri, &doc.text);
        let lsp_diagnostics = if let Some(source) = SourceFile::new(&doc.text) {
            raw_diagnostics
                .iter()
                .map(|diagnostic| lsp_types::Diagnostic {
                    range: SourcePositions::range(&source, diagnostic.primary_span()),
                    severity: Some(DiagnosticSeverity::ERROR),
                    code: Some(NumberOrString::String(
                        diagnostic.code().as_str().to_owned(),
                    )),
                    source: Some("word-dsl".to_owned()),
                    message: diagnostic.message().to_owned(),
                    ..lsp_types::Diagnostic::default()
                })
                .collect()
        } else {
            Vec::new()
        };

        let params = PublishDiagnosticsParams {
            uri: uri.clone(),
            diagnostics: lsp_diagnostics,
            version: doc.version,
        };
        let notification = Notification::new(PublishDiagnostics::METHOD.to_owned(), params);
        connection
            .sender
            .send(Message::Notification(notification))?;
        Ok(())
    }

    fn clear_diagnostics(&self, connection: &Connection, uri: Uri) -> Result<(), Box<dyn Error>> {
        let params = PublishDiagnosticsParams {
            uri,
            diagnostics: Vec::new(),
            version: None,
        };
        let notification = Notification::new(PublishDiagnostics::METHOD.to_owned(), params);
        connection
            .sender
            .send(Message::Notification(notification))?;
        Ok(())
    }

    fn diagnose_document(uri: &Uri, text: &str) -> Vec<crate::Diagnostic> {
        let compiler = Compiler::new();
        if let Some(parent) =
            Self::file_path_from_uri(uri).and_then(|path| path.parent().map(PathBuf::from))
            && let Ok(assets) = FileSystemAssetStore::new(&parent)
        {
            return compiler.check_for_editor(text, &assets);
        }
        compiler.check_for_editor(text, &MissingEditorAssetStore)
    }

    fn file_path_from_uri(uri: &Uri) -> Option<PathBuf> {
        let raw = uri.as_str();
        let rest = raw
            .strip_prefix("file://localhost")
            .or_else(|| raw.strip_prefix("file://"))?;
        let decoded = Self::percent_decode(rest)?;
        let normalized = if cfg!(windows)
            && decoded.starts_with('/')
            && decoded.as_bytes().get(2) == Some(&b':')
        {
            &decoded[1..]
        } else {
            decoded.as_str()
        };
        Some(PathBuf::from(normalized))
    }

    fn percent_decode(input: &str) -> Option<String> {
        let bytes = input.as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut idx = 0;
        while idx < bytes.len() {
            if bytes[idx] == b'%'
                && idx + 2 < bytes.len()
                && let (Some(hi), Some(lo)) = (
                    Self::hex_digit(bytes[idx + 1]),
                    Self::hex_digit(bytes[idx + 2]),
                )
            {
                out.push((hi << 4) | lo);
                idx += 3;
            } else {
                out.push(bytes[idx]);
                idx += 1;
            }
        }
        String::from_utf8(out).ok()
    }

    const fn hex_digit(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            b'A'..=b'F' => Some(byte - b'A' + 10),
            _ => None,
        }
    }
}
