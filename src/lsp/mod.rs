use std::error::Error;
use std::fs;
use std::path::{Component, Path, PathBuf};
use std::str::FromStr;

use indexmap::IndexMap;
use lsp_server::{Connection, ErrorCode, ExtractError, Message, Notification, Request, Response};
use lsp_types::notification::{
    DidChangeTextDocument, DidCloseTextDocument, DidOpenTextDocument, DidSaveTextDocument,
    Notification as _, PublishDiagnostics,
};
use lsp_types::request::{
    ColorPresentationRequest, Completion, DocumentColor, DocumentHighlightRequest,
    DocumentLinkRequest, DocumentSymbolRequest, FoldingRangeRequest, Formatting, GotoDefinition,
    HoverRequest, InlayHintRequest, PrepareRenameRequest, References, Rename, Request as _,
    SemanticTokensFullRequest, SignatureHelpRequest, WorkspaceSymbolRequest,
};
use lsp_types::{
    ColorProviderCapability, CompletionOptions, CompletionResponse, DiagnosticSeverity,
    DocumentLinkOptions, DocumentSymbolResponse, FoldingRangeProviderCapability,
    HoverProviderCapability, InitializeParams, InlayHintServerCapabilities, NumberOrString, OneOf,
    Position, PublishDiagnosticsParams, Range, RenameOptions, SemanticTokensFullOptions,
    SemanticTokensOptions, SemanticTokensServerCapabilities, ServerCapabilities,
    SignatureHelpOptions, TextDocumentSyncCapability, TextDocumentSyncKind, TextEdit, Uri,
};

use crate::asset::{AssetStore, FileSystemAssetStore};
use crate::bib::BibDatabase;
use crate::compiler::Compiler;
use crate::format::Formatter;
use crate::module::{MAX_MODULE_DEPTH, ModuleGraph, ModuleLoader};
use crate::source::SourceFile;
use crate::syntax::Parse;

mod completion;
mod features;
mod index;
mod navigation;

use completion::CompletionEngine;
use features::FeatureEngine;
use index::{
    DocumentIndex, ExternalModule, IndexedBibEntry, IndexedBibFile, SourcePositions,
    WorkspaceContext,
};
use navigation::NavigationEngine;

/// Language Server Protocol (LSP) server for Word DSL over stdio or an in-memory transport.
///
/// Reuses the real [`Compiler`] pipeline (with editor placeholder synthesis for missing `params`
/// and live dirty-buffer module loading) and lossless CST [`Formatter`] so editor diagnostics and
/// formatting stay identical to the CLI.
#[derive(Debug, Default)]
pub struct LspServer {
    documents: IndexMap<Uri, OpenDocument>,
    workspace_roots: Vec<PathBuf>,
    configured_asset_root: Option<PathBuf>,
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

struct EditorAssetStore {
    stores: Vec<FileSystemAssetStore>,
}

impl EditorAssetStore {
    fn build(
        configured_root: Option<&Path>,
        doc_dir: Option<&Path>,
        parent_dir: Option<&Path>,
        boundary_root: Option<&Path>,
    ) -> Self {
        let mut candidates: Vec<PathBuf> = Vec::new();
        if let Some(root) = configured_root {
            candidates.push(root.to_path_buf());
        }
        if let Some(dir) = doc_dir {
            candidates.push(dir.to_path_buf());
            candidates.push(dir.join("assets"));
        }
        if let Some(dir) = parent_dir {
            candidates.push(dir.to_path_buf());
            candidates.push(dir.join("assets"));
        }
        // Walk up ancestor directories (up to boundary_root, max 4 hops) checking `assets/` and dir.
        let canonical_boundary = boundary_root.and_then(|p| fs::canonicalize(p).ok());
        for start in [doc_dir, parent_dir].into_iter().flatten() {
            let mut cursor = fs::canonicalize(start).unwrap_or_else(|_| start.to_path_buf());
            for _ in 0..4 {
                let Some(up) = cursor.parent().map(Path::to_path_buf) else {
                    break;
                };
                if let Some(ref boundary) = canonical_boundary
                    && !up.starts_with(boundary)
                {
                    break;
                }
                candidates.push(up.join("assets"));
                candidates.push(up.clone());
                if canonical_boundary.as_ref() == Some(&up) {
                    break;
                }
                cursor = up;
            }
        }
        if let Some(root) = boundary_root {
            candidates.push(root.join("assets"));
            candidates.push(root.to_path_buf());
        }

        let mut stores = Vec::new();
        let mut seen = Vec::new();
        for dir in candidates {
            let Ok(store) = FileSystemAssetStore::new(&dir) else {
                continue;
            };
            let canonical = store.root().to_path_buf();
            if !seen.contains(&canonical) {
                seen.push(canonical);
                stores.push(store);
            }
        }
        Self { stores }
    }

    fn resolve_existing_path(&self, key: &str) -> Option<PathBuf> {
        let relative = Path::new(key);
        if relative.as_os_str().is_empty()
            || !relative
                .components()
                .all(|component| matches!(component, Component::Normal(_)))
        {
            return None;
        }
        for store in &self.stores {
            let candidate = store.root().join(relative);
            if let Ok(canonical) = fs::canonicalize(&candidate)
                && canonical.starts_with(store.root())
                && canonical.is_file()
            {
                return Some(canonical);
            }
        }
        None
    }
}

impl AssetStore for EditorAssetStore {
    type Error = String;

    fn load(&self, key: &str) -> Result<Vec<u8>, Self::Error> {
        if self.stores.is_empty() {
            return Err(format!(
                "failed to load asset `{key}`: no asset root available"
            ));
        }
        let mut first_error = None;
        for store in &self.stores {
            match store.load(key) {
                Ok(bytes) => return Ok(bytes),
                Err(error) => {
                    if first_error.is_none() {
                        first_error = Some(error.to_string());
                    }
                }
            }
        }
        Err(first_error.unwrap_or_else(|| format!("failed to load asset `{key}`")))
    }
}

struct ParentEntry {
    uri: Uri,
    relative_path: String,
    source: String,
    index: DocumentIndex,
    is_included: bool,
}

struct LspModuleLoader<'a> {
    root: PathBuf,
    documents: &'a IndexMap<Uri, OpenDocument>,
}

impl<'a> LspModuleLoader<'a> {
    fn new(root: PathBuf, documents: &'a IndexMap<Uri, OpenDocument>) -> Self {
        Self { root, documents }
    }

    fn resolve_target(&self, path: &str) -> Result<PathBuf, String> {
        let relative = Path::new(path);
        if relative.as_os_str().is_empty()
            || !relative
                .components()
                .all(|component| matches!(component, Component::Normal(_)))
        {
            return Err(format!("module path `{path}` is not a safe relative path"));
        }
        Ok(self.root.join(relative))
    }

    fn find_open_document(&self, candidate: &Path) -> Option<(&Uri, &OpenDocument)> {
        let canonical_candidate = fs::canonicalize(candidate).ok();
        for (uri, doc) in self.documents {
            let Some(doc_path) = LspServer::file_path_from_uri(uri) else {
                continue;
            };
            if doc_path == candidate {
                return Some((uri, doc));
            }
            if let Some(ref canon_cand) = canonical_candidate
                && fs::canonicalize(&doc_path).ok().as_ref() == Some(canon_cand)
            {
                return Some((uri, doc));
            }
        }
        None
    }

    fn load_with_uri(&self, path: &str) -> Option<(Uri, String)> {
        let candidate = self.resolve_target(path).ok()?;
        if let Some((uri, doc)) = self.find_open_document(&candidate) {
            return Some((uri.clone(), doc.text.clone()));
        }
        let canonical = fs::canonicalize(&candidate).ok()?;
        if !canonical.starts_with(&self.root) {
            return None;
        }
        let text = fs::read_to_string(&canonical).ok()?;
        let uri = LspServer::uri_from_path(&canonical)?;
        Some((uri, text))
    }
}

impl ModuleLoader for LspModuleLoader<'_> {
    type Error = String;

    fn load(&self, path: &str) -> Result<String, Self::Error> {
        let candidate = self.resolve_target(path)?;
        if let Some((_, doc)) = self.find_open_document(&candidate) {
            return Ok(doc.text.clone());
        }
        let target = fs::canonicalize(&candidate)
            .map_err(|error| format!("failed to open `{path}`: {error}"))?;
        if !target.starts_with(&self.root) {
            return Err(format!(
                "module path `{path}` resolves outside project root"
            ));
        }
        fs::read_to_string(&target).map_err(|error| format!("failed to read `{path}`: {error}"))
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
        let init_params = connection.initialize(capabilities)?;
        let mut server = Self::new();
        server.capture_workspace_roots(init_params);
        server.main_loop(&connection)?;
        Ok(())
    }

    #[allow(deprecated)]
    fn capture_workspace_roots(&mut self, init_params: serde_json::Value) {
        let Ok(params) = serde_json::from_value::<InitializeParams>(init_params) else {
            return;
        };
        if let Some(folders) = params.workspace_folders {
            for folder in folders {
                if let Some(path) = Self::file_path_from_uri(&folder.uri) {
                    let canonical = fs::canonicalize(&path).unwrap_or(path);
                    if !self.workspace_roots.contains(&canonical) {
                        self.workspace_roots.push(canonical);
                    }
                }
            }
        }
        if let Some(root_uri) = params.root_uri
            && let Some(path) = Self::file_path_from_uri(&root_uri)
        {
            let canonical = fs::canonicalize(&path).unwrap_or(path);
            if !self.workspace_roots.contains(&canonical) {
                self.workspace_roots.push(canonical);
            }
        }
        if let Some(opts) = params.initialization_options
            && let Some(raw_asset_root) = opts
                .get("assetRoot")
                .or_else(|| opts.get("asset_root"))
                .and_then(serde_json::Value::as_str)
        {
            let path = PathBuf::from(raw_asset_root);
            self.configured_asset_root = Some(fs::canonicalize(&path).unwrap_or(path));
        }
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
            signature_help_provider: Some(SignatureHelpOptions {
                trigger_characters: Some(vec!["(".to_owned(), ",".to_owned()]),
                retrigger_characters: Some(vec![":".to_owned()]),
                work_done_progress_options: lsp_types::WorkDoneProgressOptions::default(),
            }),
            document_symbol_provider: Some(OneOf::Left(true)),
            workspace_symbol_provider: Some(OneOf::Left(true)),
            hover_provider: Some(HoverProviderCapability::Simple(true)),
            definition_provider: Some(OneOf::Left(true)),
            references_provider: Some(OneOf::Left(true)),
            document_highlight_provider: Some(OneOf::Left(true)),
            rename_provider: Some(OneOf::Right(RenameOptions {
                prepare_provider: Some(true),
                work_done_progress_options: lsp_types::WorkDoneProgressOptions::default(),
            })),
            folding_range_provider: Some(FoldingRangeProviderCapability::Simple(true)),
            color_provider: Some(ColorProviderCapability::Simple(true)),
            document_link_provider: Some(DocumentLinkOptions {
                resolve_provider: Some(false),
                work_done_progress_options: lsp_types::WorkDoneProgressOptions::default(),
            }),
            inlay_hint_provider: Some(OneOf::Right(InlayHintServerCapabilities::Options(
                lsp_types::InlayHintOptions::default(),
            ))),
            semantic_tokens_provider: Some(
                SemanticTokensServerCapabilities::SemanticTokensOptions(SemanticTokensOptions {
                    work_done_progress_options: lsp_types::WorkDoneProgressOptions::default(),
                    legend: FeatureEngine::semantic_tokens_legend(),
                    range: Some(false),
                    full: Some(SemanticTokensFullOptions::Bool(true)),
                }),
            ),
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
                if Self::is_bibliography_uri(&uri) {
                    self.refresh_other_open_diagnostics(connection, &uri)?;
                }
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
                    self.refresh_other_open_diagnostics(connection, &uri)?;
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
                    self.refresh_other_open_diagnostics(connection, &uri)?;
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

    fn refresh_other_open_diagnostics(
        &self,
        connection: &Connection,
        changed_uri: &Uri,
    ) -> Result<(), Box<dyn Error>> {
        let other_uris: Vec<Uri> = self
            .documents
            .keys()
            .filter(|uri| *uri != changed_uri && !Self::is_bibliography_uri(uri))
            .cloned()
            .collect();
        for other_uri in other_uris {
            self.publish_diagnostics(connection, &other_uri)?;
        }
        Ok(())
    }

    fn is_bibliography_uri(uri: &Uri) -> bool {
        Self::file_path_from_uri(uri)
            .and_then(|path| {
                path.extension()
                    .and_then(|ext| ext.to_str())
                    .map(|ext| ext.eq_ignore_ascii_case("bib") || ext.eq_ignore_ascii_case("json"))
            })
            .unwrap_or(false)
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

        let request =
            match request.extract::<lsp_types::FoldingRangeParams>(FoldingRangeRequest::METHOD) {
                Ok((id, params)) => return self.handle_folding_ranges(id, params),
                Err(ExtractError::MethodMismatch(request)) => request,
                Err(ExtractError::JsonError { method, error }) => {
                    return Response::new_err(
                        lsp_server::RequestId::from(0),
                        ErrorCode::InvalidParams as i32,
                        format!("invalid params for {method}: {error}"),
                    );
                }
            };

        let request = match request.extract::<lsp_types::DocumentColorParams>(DocumentColor::METHOD)
        {
            Ok((id, params)) => return self.handle_document_colors(id, params),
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
            .extract::<lsp_types::ColorPresentationParams>(ColorPresentationRequest::METHOD)
        {
            Ok((id, params)) => {
                let presentations = FeatureEngine::color_presentations(params.color, params.range);
                return Response::new_ok(id, presentations);
            }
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
            match request.extract::<lsp_types::DocumentLinkParams>(DocumentLinkRequest::METHOD) {
                Ok((id, params)) => return self.handle_document_links(id, params),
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
            .extract::<lsp_types::DocumentHighlightParams>(DocumentHighlightRequest::METHOD)
        {
            Ok((id, params)) => return self.handle_document_highlights(id, params),
            Err(ExtractError::MethodMismatch(request)) => request,
            Err(ExtractError::JsonError { method, error }) => {
                return Response::new_err(
                    lsp_server::RequestId::from(0),
                    ErrorCode::InvalidParams as i32,
                    format!("invalid params for {method}: {error}"),
                );
            }
        };

        let request = match request.extract::<lsp_types::ReferenceParams>(References::METHOD) {
            Ok((id, params)) => return self.handle_references(id, params),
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
            .extract::<lsp_types::TextDocumentPositionParams>(PrepareRenameRequest::METHOD)
        {
            Ok((id, params)) => return self.handle_prepare_rename(id, params),
            Err(ExtractError::MethodMismatch(request)) => request,
            Err(ExtractError::JsonError { method, error }) => {
                return Response::new_err(
                    lsp_server::RequestId::from(0),
                    ErrorCode::InvalidParams as i32,
                    format!("invalid params for {method}: {error}"),
                );
            }
        };

        let request = match request.extract::<lsp_types::RenameParams>(Rename::METHOD) {
            Ok((id, params)) => return self.handle_rename(id, params),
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
            match request.extract::<lsp_types::SignatureHelpParams>(SignatureHelpRequest::METHOD) {
                Ok((id, params)) => return self.handle_signature_help(id, params),
                Err(ExtractError::MethodMismatch(request)) => request,
                Err(ExtractError::JsonError { method, error }) => {
                    return Response::new_err(
                        lsp_server::RequestId::from(0),
                        ErrorCode::InvalidParams as i32,
                        format!("invalid params for {method}: {error}"),
                    );
                }
            };

        let request = match request.extract::<lsp_types::InlayHintParams>(InlayHintRequest::METHOD)
        {
            Ok((id, params)) => return self.handle_inlay_hints(id, params),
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
            .extract::<lsp_types::SemanticTokensParams>(SemanticTokensFullRequest::METHOD)
        {
            Ok((id, params)) => return self.handle_semantic_tokens(id, params),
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
            .extract::<lsp_types::WorkspaceSymbolParams>(WorkspaceSymbolRequest::METHOD)
        {
            Ok((id, params)) => return self.handle_workspace_symbols(id, params),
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
        let (workspace, _) = self.build_workspace_context(uri, &index);
        let items = CompletionEngine::complete(source.text(), offset, &parse, &index, &workspace);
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
        let (workspace, declaring_rel) = self.build_workspace_context(uri, &index);
        let hover =
            NavigationEngine::hover(&source, &parse, offset, &index, &workspace, &declaring_rel);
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
        let (workspace, declaring_rel) = self.build_workspace_context(uri, &index);
        let target = NavigationEngine::goto_definition(
            &source,
            uri,
            &parse,
            offset,
            &index,
            &workspace,
            &declaring_rel,
        );
        Response::new_ok(id, target)
    }

    fn handle_folding_ranges(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::FoldingRangeParams,
    ) -> Response {
        let Some(doc) = self.documents.get(&params.text_document.uri) else {
            return Response::new_ok(id, Option::<Vec<lsp_types::FoldingRange>>::None);
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<Vec<lsp_types::FoldingRange>>::None);
        };
        let parse = Parse::new(source.text());
        let index = DocumentIndex::build(&parse);
        let ranges = FeatureEngine::folding_ranges(&source, &parse, &index);
        Response::new_ok(id, Some(ranges))
    }

    fn handle_document_colors(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::DocumentColorParams,
    ) -> Response {
        let Some(doc) = self.documents.get(&params.text_document.uri) else {
            return Response::new_ok(id, Vec::<lsp_types::ColorInformation>::new());
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Vec::<lsp_types::ColorInformation>::new());
        };
        let parse = Parse::new(source.text());
        let colors = FeatureEngine::document_colors(&source, &parse);
        Response::new_ok(id, colors)
    }

    fn handle_document_links(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::DocumentLinkParams,
    ) -> Response {
        let uri = &params.text_document.uri;
        let Some(doc) = self.documents.get(uri) else {
            return Response::new_ok(id, Option::<Vec<lsp_types::DocumentLink>>::None);
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<Vec<lsp_types::DocumentLink>>::None);
        };
        let parse = Parse::new(source.text());
        let index = DocumentIndex::build(&parse);
        let (workspace, declaring_rel) = self.build_workspace_context(uri, &index);
        let asset_store = self.build_asset_store(uri, workspace.inherited_parent.as_deref());
        let links = FeatureEngine::document_links(
            &source,
            &parse,
            &index,
            &workspace,
            &declaring_rel,
            |key| {
                asset_store
                    .resolve_existing_path(key)
                    .and_then(|path| Self::uri_from_path(&path))
            },
        );
        Response::new_ok(id, Some(links))
    }

    fn handle_document_highlights(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::DocumentHighlightParams,
    ) -> Response {
        let uri = &params.text_document_position_params.text_document.uri;
        let Some(doc) = self.documents.get(uri) else {
            return Response::new_ok(id, Option::<Vec<lsp_types::DocumentHighlight>>::None);
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<Vec<lsp_types::DocumentHighlight>>::None);
        };
        let offset =
            SourcePositions::byte_offset(&source, params.text_document_position_params.position);
        let parse = Parse::new(source.text());
        let highlights = FeatureEngine::document_highlights(&source, &parse, offset);
        Response::new_ok(id, highlights)
    }

    fn handle_references(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::ReferenceParams,
    ) -> Response {
        let uri = &params.text_document_position.text_document.uri;
        let Some(doc) = self.documents.get(uri) else {
            return Response::new_ok(id, Option::<Vec<lsp_types::Location>>::None);
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<Vec<lsp_types::Location>>::None);
        };
        let offset = SourcePositions::byte_offset(&source, params.text_document_position.position);
        let parse = Parse::new(source.text());
        let index = DocumentIndex::build(&parse);
        let (workspace, _) = self.build_workspace_context(uri, &index);
        let open_docs: Vec<(Uri, String)> = self
            .documents
            .iter()
            .filter(|(u, _)| !Self::is_bibliography_uri(u))
            .map(|(u, d)| (u.clone(), d.text.clone()))
            .collect();
        let refs = FeatureEngine::references(
            uri,
            &source,
            &parse,
            offset,
            &workspace,
            &open_docs,
            params.context.include_declaration,
        );
        Response::new_ok(id, refs)
    }

    fn handle_prepare_rename(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::TextDocumentPositionParams,
    ) -> Response {
        let uri = &params.text_document.uri;
        let Some(doc) = self.documents.get(uri) else {
            return Response::new_ok(id, Option::<lsp_types::PrepareRenameResponse>::None);
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<lsp_types::PrepareRenameResponse>::None);
        };
        let offset = SourcePositions::byte_offset(&source, params.position);
        let parse = Parse::new(source.text());
        let prep = FeatureEngine::prepare_rename(&source, &parse, offset);
        Response::new_ok(id, prep)
    }

    fn handle_rename(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::RenameParams,
    ) -> Response {
        let uri = &params.text_document_position.text_document.uri;
        let Some(doc) = self.documents.get(uri) else {
            return Response::new_ok(id, Option::<lsp_types::WorkspaceEdit>::None);
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<lsp_types::WorkspaceEdit>::None);
        };
        let offset = SourcePositions::byte_offset(&source, params.text_document_position.position);
        let parse = Parse::new(source.text());
        let index = DocumentIndex::build(&parse);
        let (workspace, _) = self.build_workspace_context(uri, &index);
        let open_docs: Vec<(Uri, String)> = self
            .documents
            .iter()
            .filter(|(u, _)| !Self::is_bibliography_uri(u))
            .map(|(u, d)| (u.clone(), d.text.clone()))
            .collect();
        let edit = FeatureEngine::rename(
            uri,
            &source,
            &parse,
            offset,
            &params.new_name,
            &workspace,
            &open_docs,
        );
        Response::new_ok(id, edit)
    }

    fn handle_signature_help(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::SignatureHelpParams,
    ) -> Response {
        let uri = &params.text_document_position_params.text_document.uri;
        let Some(doc) = self.documents.get(uri) else {
            return Response::new_ok(id, Option::<lsp_types::SignatureHelp>::None);
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<lsp_types::SignatureHelp>::None);
        };
        let offset =
            SourcePositions::byte_offset(&source, params.text_document_position_params.position);
        let parse = Parse::new(source.text());
        let index = DocumentIndex::build(&parse);
        let (workspace, _) = self.build_workspace_context(uri, &index);
        let sig = FeatureEngine::signature_help(&source, &parse, offset, &index, &workspace);
        Response::new_ok(id, sig)
    }

    fn handle_inlay_hints(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::InlayHintParams,
    ) -> Response {
        let uri = &params.text_document.uri;
        let Some(doc) = self.documents.get(uri) else {
            return Response::new_ok(id, Option::<Vec<lsp_types::InlayHint>>::None);
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<Vec<lsp_types::InlayHint>>::None);
        };
        let parse = Parse::new(source.text());
        let index = DocumentIndex::build(&parse);
        let (workspace, _) = self.build_workspace_context(uri, &index);
        let hints = FeatureEngine::inlay_hints(&source, &parse, &index, &workspace, params.range);
        Response::new_ok(id, Some(hints))
    }

    fn handle_semantic_tokens(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::SemanticTokensParams,
    ) -> Response {
        let Some(doc) = self.documents.get(&params.text_document.uri) else {
            return Response::new_ok(id, Option::<lsp_types::SemanticTokensResult>::None);
        };
        let Some(source) = SourceFile::new(&doc.text) else {
            return Response::new_ok(id, Option::<lsp_types::SemanticTokensResult>::None);
        };
        let parse = Parse::new(source.text());
        let index = DocumentIndex::build(&parse);
        let tokens = FeatureEngine::semantic_tokens_full(&source, &parse, &index);
        Response::new_ok(id, Some(tokens))
    }

    #[allow(deprecated)]
    fn handle_workspace_symbols(
        &self,
        id: lsp_server::RequestId,
        params: lsp_types::WorkspaceSymbolParams,
    ) -> Response {
        let mut docs: Vec<(Uri, String)> = Vec::new();
        let mut seen = Vec::new();
        for (uri, doc) in &self.documents {
            if Self::is_bibliography_uri(uri) {
                continue;
            }
            if !seen.contains(uri) {
                seen.push(uri.clone());
                docs.push((uri.clone(), doc.text.clone()));
            }
            let parse = Parse::new(&doc.text);
            let index = DocumentIndex::build(&parse);
            let (workspace, _) = self.build_workspace_context(uri, &index);
            for ext in workspace.imports.values().chain(workspace.includes.iter()) {
                if !seen.contains(&ext.uri) {
                    seen.push(ext.uri.clone());
                    docs.push((ext.uri.clone(), ext.source.clone()));
                }
            }
        }
        let symbols = FeatureEngine::workspace_symbols(&params.query, &docs);
        Response::new_ok(id, Some(lsp_types::WorkspaceSymbolResponse::Flat(symbols)))
    }

    fn publish_diagnostics(
        &self,
        connection: &Connection,
        uri: &Uri,
    ) -> Result<(), Box<dyn Error>> {
        let Some(doc) = self.documents.get(uri) else {
            return Ok(());
        };
        if Self::is_bibliography_uri(uri) {
            return Ok(());
        }
        let (raw_diagnostics, module_root, entry_rel) = self.diagnose_document(uri, &doc.text);
        let lsp_diagnostics = if let Some(source) = SourceFile::new(&doc.text) {
            let parse = Parse::new(source.text());
            let index = DocumentIndex::build(&parse);
            let loader = module_root
                .as_ref()
                .map(|root| LspModuleLoader::new(root.clone(), &self.documents));
            let declaring_rel = entry_rel.as_deref().unwrap_or("");

            raw_diagnostics
                .iter()
                .map(|diagnostic| {
                    if let Some(child_rel) = diagnostic.file()
                        && child_rel != declaring_rel
                    {
                        let anchor_span =
                            Self::anchor_span_for_child(&index, declaring_rel, child_rel);
                        let range = anchor_span.map_or_else(
                            || Range::new(Position::new(0, 0), Position::new(0, 0)),
                            |span| SourcePositions::range(&source, span),
                        );
                        let child_loc = loader
                            .as_ref()
                            .and_then(|loader| loader.load(child_rel).ok())
                            .and_then(|child_text| {
                                let child_file = SourceFile::new(&child_text)?;
                                let lc =
                                    child_file.line_column(diagnostic.primary_span().start())?;
                                Some(format!("{child_rel}:{}:{}", lc.line(), lc.column()))
                            })
                            .unwrap_or_else(|| child_rel.to_owned());
                        lsp_types::Diagnostic {
                            range,
                            severity: Some(DiagnosticSeverity::ERROR),
                            code: Some(NumberOrString::String(
                                diagnostic.code().as_str().to_owned(),
                            )),
                            source: Some("word-dsl".to_owned()),
                            message: format!("[{child_loc}] {}", diagnostic.message()),
                            ..lsp_types::Diagnostic::default()
                        }
                    } else {
                        lsp_types::Diagnostic {
                            range: SourcePositions::range(&source, diagnostic.primary_span()),
                            severity: Some(DiagnosticSeverity::ERROR),
                            code: Some(NumberOrString::String(
                                diagnostic.code().as_str().to_owned(),
                            )),
                            source: Some("word-dsl".to_owned()),
                            message: diagnostic.message().to_owned(),
                            ..lsp_types::Diagnostic::default()
                        }
                    }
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

    fn anchor_span_for_child(
        index: &DocumentIndex,
        declaring_rel: &str,
        child_rel: &str,
    ) -> Option<crate::source::SourceSpan> {
        for imp in &index.imports {
            if ModuleGraph::resolve_relative_path(declaring_rel, &imp.raw_path)
                .ok()
                .as_deref()
                == Some(child_rel)
            {
                return Some(imp.full_span);
            }
        }
        for inc in &index.includes {
            if ModuleGraph::resolve_relative_path(declaring_rel, &inc.raw_path)
                .ok()
                .as_deref()
                == Some(child_rel)
            {
                return Some(inc.full_span);
            }
        }
        for bib in &index.bib_sources {
            if ModuleGraph::resolve_relative_path(declaring_rel, &bib.raw_path)
                .ok()
                .as_deref()
                == Some(child_rel)
            {
                return Some(bib.full_span);
            }
        }
        index
            .imports
            .first()
            .map(|imp| imp.full_span)
            .or_else(|| index.includes.first().map(|inc| inc.full_span))
            .or_else(|| index.bib_sources.first().map(|bib| bib.full_span))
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

    fn build_asset_store(
        &self,
        uri: &Uri,
        parent_module: Option<&ExternalModule>,
    ) -> EditorAssetStore {
        let doc_dir = Self::file_path_from_uri(uri).and_then(|p| p.parent().map(PathBuf::from));
        let parent_dir = parent_module
            .and_then(|parent| Self::file_path_from_uri(&parent.uri))
            .and_then(|p| p.parent().map(PathBuf::from));
        let module_root = self.resolve_module_root(uri).map(|(root, _)| root);
        EditorAssetStore::build(
            self.configured_asset_root.as_deref(),
            doc_dir.as_deref(),
            parent_dir.as_deref(),
            module_root.as_deref(),
        )
    }

    fn diagnose_document(
        &self,
        uri: &Uri,
        text: &str,
    ) -> (Vec<crate::Diagnostic>, Option<PathBuf>, Option<String>) {
        let compiler = Compiler::new();
        let Some((module_root, entry_rel)) = self.resolve_module_root(uri) else {
            return (
                compiler.check_for_editor(text, &MissingEditorAssetStore),
                None,
                None,
            );
        };
        let loader = LspModuleLoader::new(module_root.clone(), &self.documents);

        // If this file is an `@include`d chapter or `import`ed template belonging to a parent
        // entry document (open in editor or on disk nearby), diagnose through the parent entry
        // so inherited `import` aliases, `params`, `bibliography`, and cross-chapter bookmarks
        // resolve accurately with zero false-positive path/symbol errors.
        if let Some(ref current_rel) = entry_rel
            && let Some(parent) = self.find_parent_entry(uri, &module_root, current_rel)
        {
            let doc_dir = Self::file_path_from_uri(uri).and_then(|p| p.parent().map(PathBuf::from));
            let parent_dir =
                Self::file_path_from_uri(&parent.uri).and_then(|p| p.parent().map(PathBuf::from));
            let assets = EditorAssetStore::build(
                self.configured_asset_root.as_deref(),
                doc_dir.as_deref(),
                parent_dir.as_deref(),
                Some(&module_root),
            );
            let parent_diags = compiler.check_for_editor_with_modules(
                &parent.source,
                Some(&parent.relative_path),
                &assets,
                &loader,
            );
            let own_diags: Vec<crate::Diagnostic> = parent_diags
                .into_iter()
                .filter(|d| d.file() == Some(current_rel.as_str()))
                .collect();
            return (own_diags, Some(module_root), entry_rel);
        }

        let doc_dir = Self::file_path_from_uri(uri).and_then(|p| p.parent().map(PathBuf::from));
        let assets = EditorAssetStore::build(
            self.configured_asset_root.as_deref(),
            doc_dir.as_deref(),
            None,
            Some(&module_root),
        );
        let diagnostics =
            compiler.check_for_editor_with_modules(text, entry_rel.as_deref(), &assets, &loader);
        (diagnostics, Some(module_root), entry_rel)
    }

    fn build_workspace_context(
        &self,
        uri: &Uri,
        index: &DocumentIndex,
    ) -> (WorkspaceContext, String) {
        let mut ctx = WorkspaceContext::default();
        if let Some(path) = Self::file_path_from_uri(uri) {
            ctx.base_dir = path.parent().map(PathBuf::from);
            ctx.current_file_name = path
                .file_name()
                .and_then(|name| name.to_str())
                .map(str::to_owned);
        }
        let Some((module_root, entry_rel)) = self.resolve_module_root(uri) else {
            return (ctx, String::new());
        };
        let declaring_rel = entry_rel.unwrap_or_default();
        let loader = LspModuleLoader::new(module_root.clone(), &self.documents);

        for imp in &index.imports {
            if let Ok(rel) = ModuleGraph::resolve_relative_path(&declaring_rel, &imp.raw_path)
                && let Some((ext_uri, ext_source)) = loader.load_with_uri(&rel)
            {
                let ext_parse = Parse::new(&ext_source);
                let ext_index = DocumentIndex::build(&ext_parse);
                ctx.imports.insert(
                    imp.alias.clone(),
                    ExternalModule {
                        uri: ext_uri,
                        relative_path: rel,
                        source: ext_source,
                        index: ext_index,
                    },
                );
            }
        }

        // BFS over `@include`d chapters so cross-chapter bookmarks & list_ids resolve cleanly.
        let mut visited = vec![declaring_rel.clone()];
        let mut queue: Vec<(String, Vec<String>)> = vec![(
            declaring_rel.clone(),
            index
                .includes
                .iter()
                .map(|inc| inc.raw_path.clone())
                .collect(),
        )];
        while let Some((from_rel, raw_paths)) = queue.pop() {
            if visited.len() > MAX_MODULE_DEPTH {
                break;
            }
            for raw in raw_paths {
                let Ok(rel) = ModuleGraph::resolve_relative_path(&from_rel, &raw) else {
                    continue;
                };
                if visited.contains(&rel) {
                    continue;
                }
                visited.push(rel.clone());
                let Some((ext_uri, ext_source)) = loader.load_with_uri(&rel) else {
                    continue;
                };
                let ext_parse = Parse::new(&ext_source);
                let ext_index = DocumentIndex::build(&ext_parse);
                let nested: Vec<String> = ext_index
                    .includes
                    .iter()
                    .map(|inc| inc.raw_path.clone())
                    .collect();
                ctx.includes.push(ExternalModule {
                    uri: ext_uri,
                    relative_path: rel.clone(),
                    source: ext_source,
                    index: ext_index,
                });
                if !nested.is_empty() {
                    queue.push((rel, nested));
                }
            }
        }

        // If this file is a pure-markup chapter included by an open parent entry document,
        // inherit the parent's imports and params/bookmarks for seamless editor completion/hover.
        if index.imports.is_empty() && !declaring_rel.is_empty() {
            self.inherit_from_open_includer(uri, &module_root, &declaring_rel, &loader, &mut ctx);
        }

        // Load and index all declared `.bib` / CSL-JSON bibliography sources across this file,
        // imported templates, included chapters, and any inherited parent entry document.
        let mut bib_refs: Vec<(String, String)> = Vec::new();
        for src in &index.bib_sources {
            bib_refs.push((declaring_rel.clone(), src.raw_path.clone()));
        }
        for ext in ctx.imports.values() {
            for src in &ext.index.bib_sources {
                bib_refs.push((ext.relative_path.clone(), src.raw_path.clone()));
            }
        }
        for ext in &ctx.includes {
            for src in &ext.index.bib_sources {
                bib_refs.push((ext.relative_path.clone(), src.raw_path.clone()));
            }
        }
        if let Some(parent) = &ctx.inherited_parent {
            for src in &parent.index.bib_sources {
                bib_refs.push((parent.relative_path.clone(), src.raw_path.clone()));
            }
        }
        for (from_rel, raw_path) in bib_refs {
            let Ok(rel) = ModuleGraph::resolve_relative_path(&from_rel, &raw_path) else {
                continue;
            };
            if ctx.bib_files.contains_key(&rel) {
                continue;
            }
            let Some((bib_uri, bib_source)) = loader.load_with_uri(&rel) else {
                continue;
            };
            let mut db = BibDatabase::new();
            let entry_count = if db.load_str(&rel, &bib_source).is_ok() {
                let mut count = 0;
                for entry in db.entries() {
                    count += 1;
                    ctx.bib_entries
                        .entry(entry.key.clone())
                        .or_insert_with(|| IndexedBibEntry {
                            entry: entry.clone(),
                            uri: bib_uri.clone(),
                            source: bib_source.clone(),
                        });
                }
                count
            } else {
                0
            };
            ctx.bib_files.insert(
                rel.clone(),
                IndexedBibFile {
                    uri: bib_uri,
                    relative_path: rel,
                    entry_count,
                },
            );
        }

        (ctx, declaring_rel)
    }

    fn find_parent_entry(
        &self,
        current_uri: &Uri,
        module_root: &Path,
        current_rel: &str,
    ) -> Option<ParentEntry> {
        // 1. Check open documents first (using live dirty buffers).
        for (other_uri, other_doc) in &self.documents {
            if other_uri == current_uri || Self::is_bibliography_uri(other_uri) {
                continue;
            }
            let Some(other_path) = Self::file_path_from_uri(other_uri) else {
                continue;
            };
            let canonical_other = fs::canonicalize(&other_path).unwrap_or(other_path);
            let Some(other_rel) = Self::relative_posix(&canonical_other, module_root) else {
                continue;
            };
            if let Some(entry) = Self::match_parent_candidate(
                other_uri.clone(),
                other_rel,
                other_doc.text.clone(),
                current_rel,
            ) {
                return Some(entry);
            }
        }

        // 2. Scan nearby `.wdsl` files on disk (same dir, parent dir, grandparent dir within
        //    `module_root`), checking `main.wdsl` / `index.wdsl` / `thesis.wdsl` first.
        let current_path = Self::file_path_from_uri(current_uri)?;
        let canonical_current = fs::canonicalize(&current_path).unwrap_or(current_path);
        let canonical_root =
            fs::canonicalize(module_root).unwrap_or_else(|_| module_root.to_path_buf());
        let mut search_dirs = Vec::new();
        let mut cursor = canonical_current.parent().map(Path::to_path_buf);
        for _ in 0..3 {
            let Some(dir) = cursor else {
                break;
            };
            if !dir.starts_with(&canonical_root) {
                break;
            }
            search_dirs.push(dir.clone());
            if dir == canonical_root {
                break;
            }
            cursor = dir.parent().map(Path::to_path_buf);
        }

        let mut candidates = Vec::new();
        for dir in search_dirs {
            let Ok(read_dir) = fs::read_dir(&dir) else {
                continue;
            };
            let mut entries: Vec<PathBuf> = read_dir
                .filter_map(Result::ok)
                .map(|entry| entry.path())
                .filter(|path| {
                    path.is_file()
                        && path
                            .extension()
                            .and_then(|ext| ext.to_str())
                            .is_some_and(|ext| ext.eq_ignore_ascii_case("wdsl"))
                })
                .collect();
            entries.sort_by(|a, b| {
                let rank = |p: &Path| match p.file_name().and_then(|n| n.to_str()) {
                    Some("main.wdsl") => 0,
                    Some("index.wdsl") => 1,
                    Some("thesis.wdsl") => 2,
                    _ => 3,
                };
                rank(a).cmp(&rank(b)).then_with(|| a.cmp(b))
            });
            candidates.extend(entries);
        }

        for cand_path in candidates {
            let canonical_cand = fs::canonicalize(&cand_path).unwrap_or(cand_path);
            if canonical_cand == canonical_current {
                continue;
            }
            let Some(cand_rel) = Self::relative_posix(&canonical_cand, &canonical_root) else {
                continue;
            };
            let Some(cand_uri) = Self::uri_from_path(&canonical_cand) else {
                continue;
            };
            if self.documents.contains_key(&cand_uri) {
                continue;
            }
            let Ok(cand_text) = fs::read_to_string(&canonical_cand) else {
                continue;
            };
            if let Some(entry) =
                Self::match_parent_candidate(cand_uri, cand_rel, cand_text, current_rel)
            {
                return Some(entry);
            }
        }
        None
    }

    fn match_parent_candidate(
        uri: Uri,
        relative_path: String,
        source: String,
        current_rel: &str,
    ) -> Option<ParentEntry> {
        let parse = Parse::new(&source);
        let index = DocumentIndex::build(&parse);
        let is_included = index.includes.iter().any(|inc| {
            ModuleGraph::resolve_relative_path(&relative_path, &inc.raw_path)
                .ok()
                .as_deref()
                == Some(current_rel)
        });
        let is_imported = !is_included
            && index.imports.iter().any(|imp| {
                ModuleGraph::resolve_relative_path(&relative_path, &imp.raw_path)
                    .ok()
                    .as_deref()
                    == Some(current_rel)
            });
        if is_included || is_imported {
            Some(ParentEntry {
                uri,
                relative_path,
                source,
                index,
                is_included,
            })
        } else {
            None
        }
    }

    fn inherit_from_open_includer(
        &self,
        current_uri: &Uri,
        module_root: &Path,
        current_rel: &str,
        loader: &LspModuleLoader<'_>,
        ctx: &mut WorkspaceContext,
    ) {
        let Some(parent) = self.find_parent_entry(current_uri, module_root, current_rel) else {
            return;
        };
        if parent.is_included {
            for imp in &parent.index.imports {
                if ctx.imports.contains_key(&imp.alias) {
                    continue;
                }
                if let Ok(rel) =
                    ModuleGraph::resolve_relative_path(&parent.relative_path, &imp.raw_path)
                    && let Some((ext_uri, ext_source)) = loader.load_with_uri(&rel)
                {
                    let ext_parse = Parse::new(&ext_source);
                    let ext_index = DocumentIndex::build(&ext_parse);
                    ctx.imports.insert(
                        imp.alias.clone(),
                        ExternalModule {
                            uri: ext_uri,
                            relative_path: rel,
                            source: ext_source,
                            index: ext_index,
                        },
                    );
                }
            }
            // Also include sibling `@include`d chapters so cross-chapter bookmarks resolve.
            for inc in &parent.index.includes {
                if let Ok(rel) =
                    ModuleGraph::resolve_relative_path(&parent.relative_path, &inc.raw_path)
                    && rel != current_rel
                    && !ctx.includes.iter().any(|m| m.relative_path == rel)
                    && let Some((ext_uri, ext_source)) = loader.load_with_uri(&rel)
                {
                    let ext_parse = Parse::new(&ext_source);
                    let ext_index = DocumentIndex::build(&ext_parse);
                    ctx.includes.push(ExternalModule {
                        uri: ext_uri,
                        relative_path: rel,
                        source: ext_source,
                        index: ext_index,
                    });
                }
            }
        }
        ctx.inherited_parent = Some(Box::new(ExternalModule {
            uri: parent.uri,
            relative_path: parent.relative_path,
            source: parent.source,
            index: parent.index,
        }));
    }

    fn resolve_module_root(&self, uri: &Uri) -> Option<(PathBuf, Option<String>)> {
        let raw_path = Self::file_path_from_uri(uri)?;
        let canonical_file = fs::canonicalize(&raw_path).unwrap_or_else(|_| raw_path.clone());
        for root in &self.workspace_roots {
            if let Some(rel) = Self::relative_posix(&canonical_file, root) {
                return Some((root.clone(), Some(rel)));
            }
        }
        for (other_uri, other_doc) in &self.documents {
            if other_uri == uri || Self::is_bibliography_uri(other_uri) {
                continue;
            }
            let Some(other_path) = Self::file_path_from_uri(other_uri) else {
                continue;
            };
            let canonical_other = fs::canonicalize(&other_path).unwrap_or(other_path);
            let Some(other_dir) = canonical_other.parent() else {
                continue;
            };
            let Some(rel_self) = Self::relative_posix(&canonical_file, other_dir) else {
                continue;
            };
            let Some(rel_other) = Self::relative_posix(&canonical_other, other_dir) else {
                continue;
            };
            let other_parse = Parse::new(&other_doc.text);
            let other_index = DocumentIndex::build(&other_parse);
            let includes_self = other_index.includes.iter().any(|inc| {
                ModuleGraph::resolve_relative_path(&rel_other, &inc.raw_path)
                    .ok()
                    .as_deref()
                    == Some(rel_self.as_str())
            });
            if includes_self {
                return Some((other_dir.to_path_buf(), Some(rel_self)));
            }
        }
        let parent = canonical_file.parent()?;
        let canonical_parent = fs::canonicalize(parent).unwrap_or_else(|_| parent.to_path_buf());
        let file_name = canonical_file
            .file_name()
            .and_then(|name| name.to_str())
            .map(str::to_owned);
        Some((canonical_parent, file_name))
    }

    fn relative_posix(path: &Path, root: &Path) -> Option<String> {
        let rel = path.strip_prefix(root).ok()?;
        let joined = rel
            .components()
            .filter_map(|component| match component {
                Component::Normal(part) => part.to_str(),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("/");
        (!joined.is_empty()).then_some(joined)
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

    fn uri_from_path(path: &Path) -> Option<Uri> {
        let raw = path.to_str()?;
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
        Uri::from_str(&encoded).ok()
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
