//! Typed infrastructure for compiling documents into deterministic Word packages.

mod asset;
mod compiler;
mod core;
mod diagnostic;
mod emit;
mod frontend;
mod hir;
mod lir;
mod lower;
mod mir;
mod source;
mod syntax;

pub use asset::{AssetStore, FileAssetError, FileSystemAssetStore};
pub use compiler::{BuildError, BuildFailure, BuildSuccess, Compiler};
pub use diagnostic::{Diagnostic, DiagnosticCode};
pub use emit::{EmitError, EmitManifest, EmitOutcome, Emitter};
pub use frontend::{DecimalParseError, DecimalValue, InputJsonError, InputValue, InputValues};
pub use lir::{InvalidText, PackagePlan, Paragraph, Run, Text, WordDocument, WordTextbox};
pub use source::{LineColumn, SourceFile, SourceSpan};
