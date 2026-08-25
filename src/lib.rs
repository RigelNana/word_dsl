//! Typed infrastructure for compiling documents into deterministic Word packages.

mod asset;
mod compiler;
mod core;
mod diagnostic;
mod emit;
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
pub use lir::{InvalidText, PackagePlan, Paragraph, Run, Text, WordDocument};
pub use source::{LineColumn, SourceFile, SourceSpan};
