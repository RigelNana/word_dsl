//! Typed infrastructure for compiling documents into deterministic Word packages.

mod asset;
mod compiler;
mod core;
mod diagnostic;
mod emit;
mod format;
mod frontend;
mod hir;
mod lir;
mod lower;
mod lsp;
mod mir;
mod source;
mod syntax;

pub use asset::{AssetStore, FileAssetError, FileSystemAssetStore};
pub use compiler::{BuildError, BuildFailure, BuildSuccess, Compiler};
pub use diagnostic::{
    DIAGNOSTIC_JSON_SCHEMA_VERSION, Diagnostic, DiagnosticCode, DiagnosticReport,
};
pub use emit::{EmitError, EmitManifest, EmitOutcome, Emitter};
pub use format::Formatter;
pub use frontend::{DecimalParseError, DecimalValue, InputJsonError, InputValue, InputValues};
pub use lir::{InvalidText, PackagePlan, Paragraph, Run, Text, WordDocument, WordTextbox};
pub use lsp::LspServer;
pub use source::{LineColumn, SourceFile, SourceSpan, Utf16Position};
