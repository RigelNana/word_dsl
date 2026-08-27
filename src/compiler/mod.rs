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
        let Some(source) = SourceFile::new(source) else {
            return Err(BuildError::InvalidSource(BuildFailure::new(
                output,
                vec![Diagnostic::source_too_large()],
            )));
        };

        let parse = Parse::new(source.text());
        if !parse.diagnostics().is_empty() {
            return Err(BuildError::InvalidSource(BuildFailure::new(
                output,
                parse.into_diagnostics(),
            )));
        }

        let core = match Frontend::new(&parse, inputs).lower() {
            Ok(core) => core,
            Err(diagnostics) => {
                return Err(BuildError::InvalidSource(BuildFailure::new(
                    output,
                    diagnostics,
                )));
            }
        };
        let hir = match CoreLower::new(core).lower() {
            Ok(hir) => hir,
            Err(diagnostics) => {
                return Err(BuildError::InvalidSource(BuildFailure::new(
                    output,
                    diagnostics,
                )));
            }
        };
        let mir = match HirLower::new(hir).lower(assets) {
            Ok(mir) => mir,
            Err(diagnostics) => {
                return Err(BuildError::InvalidSource(BuildFailure::new(
                    output,
                    diagnostics,
                )));
            }
        };
        let package = match MirLower::new(mir).lower() {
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
