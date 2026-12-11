use std::error::Error;
use std::fmt;
use std::io::{Seek, Write};

use crate::asset::AssetStore;
use crate::diagnostic::Diagnostic;
use crate::emit::{EmitError, EmitManifest, EmitOutcome, Emitter};
use crate::frontend::{Frontend, InputValues};
use crate::hir::CoreLower;
use crate::lower::MirLower;
use crate::mir::HirLower;
use crate::source::SourceFile;
use crate::syntax::Parse;

/// Compiles Word DSL source through the typed IR pipeline.
#[derive(Clone, Copy, Debug, Default)]
pub struct Compiler;

impl Compiler {
    /// Creates a compiler with the deterministic Word Transitional profile.
    pub const fn new() -> Self {
        Self
    }

    /// Compiles `source` and writes a DOCX only after all source diagnostics are resolved.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::InvalidSource`] with the untouched destination when parsing or
    /// lowering reports an error. Returns [`BuildError::Emit`] when writing the validated package
    /// fails; in that case the destination may contain a partial archive.
    pub fn build<W>(&self, source: &str, output: W) -> Result<BuildSuccess<W>, BuildError<W>>
    where
        W: Write + Seek,
    {
        self.build_with_assets(source, &MissingAssetStore, output)
    }

    /// Compiles `source` with assets supplied by `assets`.
    ///
    /// Asset keys are resolved only after syntax and semantic validation. An asset failure is
    /// reported as a source diagnostic and leaves `output` untouched.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::InvalidSource`] when the source or an asset is invalid. Returns
    /// [`BuildError::Emit`] when writing the validated package fails; in that case the destination
    /// may contain a partial archive.
    pub fn build_with_assets<W, S>(
        &self,
        source: &str,
        assets: &S,
        output: W,
    ) -> Result<BuildSuccess<W>, BuildError<W>>
    where
        W: Write + Seek,
        S: AssetStore + ?Sized,
    {
        self.build_with_inputs(source, &InputValues::new(), assets, output)
    }

    /// Validates `source` through the entire compilation pipeline without emitting a DOCX.
    ///
    /// # Errors
    ///
    /// Returns source diagnostics in deterministic order when parsing or lowering fails.
    pub fn check(&self, source: &str) -> Result<(), Vec<Diagnostic>> {
        self.check_with_assets(source, &MissingAssetStore)
    }

    /// Validates `source` with supplied assets without emitting a DOCX.
    ///
    /// # Errors
    ///
    /// Returns source diagnostics in deterministic order when parsing, lowering, or asset loading
    /// fails.
    pub fn check_with_assets<S>(&self, source: &str, assets: &S) -> Result<(), Vec<Diagnostic>>
    where
        S: AssetStore + ?Sized,
    {
        self.check_with_inputs(source, &InputValues::new(), assets)
    }

    /// Validates `source` with host parameters and assets without emitting a DOCX.
    ///
    /// # Errors
    ///
    /// Returns source diagnostics in deterministic order when validation fails.
    pub fn check_with_inputs<S>(
        &self,
        source: &str,
        inputs: &InputValues,
        assets: &S,
    ) -> Result<(), Vec<Diagnostic>>
    where
        S: AssetStore + ?Sized,
    {
        let _ = self.compile_plan(source, inputs, assets, false)?;
        Ok(())
    }

    /// Validates `source` for live IDE/LSP diagnostics without emitting a DOCX.
    ///
    /// Missing required `params` without defaults receive deterministic type-matched placeholders
    /// so downstream expression, style, numbering, bookmark, table, and link diagnostics still
    /// report while editing a template without an external parameter file.
    pub fn check_for_editor<S>(&self, source: &str, assets: &S) -> Vec<Diagnostic>
    where
        S: AssetStore + ?Sized,
    {
        match self.compile_plan(source, &InputValues::new(), assets, true) {
            Ok(_) => Vec::new(),
            Err(diagnostics) => diagnostics,
        }
    }

    /// Compiles `source` with immutable host parameters and assets supplied explicitly.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::InvalidSource`] when source syntax, host inputs, evaluation, or an
    /// asset is invalid. Returns [`BuildError::Emit`] when package writing fails.
    pub fn build_with_inputs<W, S>(
        &self,
        source: &str,
        inputs: &InputValues,
        assets: &S,
        output: W,
    ) -> Result<BuildSuccess<W>, BuildError<W>>
    where
        W: Write + Seek,
        S: AssetStore + ?Sized,
    {
        let package = match self.compile_plan(source, inputs, assets, false) {
            Ok(package) => package,
            Err(diagnostics) => {
                return Err(BuildError::InvalidSource(BuildFailure::new(
                    output,
                    diagnostics,
                )));
            }
        };
        let emitted = Emitter::new(output)
            .emit(&package)
            .map_err(BuildError::Emit)?;
        Ok(BuildSuccess { emitted })
    }

    fn compile_plan<S>(
        &self,
        source: &str,
        inputs: &InputValues,
        assets: &S,
        for_editor: bool,
    ) -> Result<crate::lir::PackagePlan, Vec<Diagnostic>>
    where
        S: AssetStore + ?Sized,
    {
        let Some(source) = SourceFile::new(source) else {
            return Err(vec![Diagnostic::source_too_large()]);
        };

        let parse = Parse::new(source.text());
        if !parse.diagnostics().is_empty() {
            return Err(parse.into_diagnostics());
        }

        let frontend = if for_editor {
            Frontend::for_editor(&parse, inputs)
        } else {
            Frontend::new(&parse, inputs)
        };
        let core = frontend.lower()?;
        let hir = CoreLower::new(core).lower()?;
        let mir = HirLower::new(hir).lower(assets)?;
        MirLower::new(mir).lower()
    }
}

struct MissingAssetStore;

impl AssetStore for MissingAssetStore {
    type Error = &'static str;

    fn load(&self, _key: &str) -> Result<Vec<u8>, Self::Error> {
        Err("no asset store was supplied")
    }
}

/// A successfully emitted DOCX and its package manifest.
#[derive(Debug)]
pub struct BuildSuccess<W> {
    emitted: EmitOutcome<W>,
}

impl<W> BuildSuccess<W> {
    /// Returns the emitted ZIP manifest.
    pub const fn manifest(&self) -> &EmitManifest {
        self.emitted.manifest()
    }

    /// Consumes the result and returns the completed destination.
    pub fn into_output(self) -> W {
        self.emitted.into_output()
    }
}

/// Source diagnostics paired with the destination that was deliberately left untouched.
#[derive(Debug)]
pub struct BuildFailure<W> {
    output: W,
    diagnostics: Vec<Diagnostic>,
}

impl<W> BuildFailure<W> {
    fn new(output: W, diagnostics: Vec<Diagnostic>) -> Self {
        Self {
            output,
            diagnostics,
        }
    }

    /// Returns diagnostics in deterministic source order.
    pub fn diagnostics(&self) -> &[Diagnostic] {
        &self.diagnostics
    }

    /// Consumes the failure and returns the untouched destination.
    pub fn into_output(self) -> W {
        self.output
    }
}

/// Distinguishes rejected source from a destination write failure.
#[derive(Debug)]
pub enum BuildError<W> {
    /// Source errors prevented the emitter from running.
    InvalidSource(BuildFailure<W>),
    /// XML or ZIP writing failed after source validation.
    Emit(EmitError),
}

impl<W> BuildError<W> {
    /// Returns source diagnostics, or `None` for an emitter failure.
    pub fn diagnostics(&self) -> Option<&[Diagnostic]> {
        match self {
            Self::InvalidSource(failure) => Some(failure.diagnostics()),
            Self::Emit(_) => None,
        }
    }
}

impl<W> fmt::Display for BuildError<W> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSource(failure) => write!(
                formatter,
                "DSL compilation failed with {} diagnostic(s)",
                failure.diagnostics.len()
            ),
            Self::Emit(error) => error.fmt(formatter),
        }
    }
}

impl<W> Error for BuildError<W>
where
    W: fmt::Debug,
{
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::InvalidSource(_) => None,
            Self::Emit(error) => Some(error),
        }
    }
}
