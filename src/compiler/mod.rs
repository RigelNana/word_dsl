mod progress;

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
use crate::module::{MissingModuleLoader, ModuleGraph, ModuleLoader};

use progress::NoopProgress;
pub use progress::{CompileProgress, CompileStage};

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
        self.check_with_modules(source, None, inputs, assets, &MissingModuleLoader)
    }

    /// Validates `source` with host parameters, assets, and external modules (`import` / `@include`)
    /// without emitting a DOCX.
    ///
    /// `entry_path` is the normalized POSIX path of `source` relative to the module root (or `None`
    /// when compiling an entry file directly at the root).
    ///
    /// # Errors
    ///
    /// Returns source diagnostics in deterministic order when validation fails.
    pub fn check_with_modules<S, M>(
        &self,
        source: &str,
        entry_path: Option<&str>,
        inputs: &InputValues,
        assets: &S,
        modules: &M,
    ) -> Result<(), Vec<Diagnostic>>
    where
        S: AssetStore + ?Sized,
        M: ModuleLoader + ?Sized,
    {
        self.check_with_progress(
            source,
            entry_path,
            inputs,
            assets,
            modules,
            &mut NoopProgress,
        )
    }

    /// Validates `source` with external modules while reporting stage-by-stage progress to `progress`.
    ///
    /// # Errors
    ///
    /// Returns source diagnostics in deterministic order when validation fails.
    pub fn check_with_progress<S, M, P>(
        &self,
        source: &str,
        entry_path: Option<&str>,
        inputs: &InputValues,
        assets: &S,
        modules: &M,
        progress: &mut P,
    ) -> Result<(), Vec<Diagnostic>>
    where
        S: AssetStore + ?Sized,
        M: ModuleLoader + ?Sized,
        P: CompileProgress + ?Sized,
    {
        let _ = self.compile_plan_with_modules(
            source, entry_path, inputs, assets, modules, false, progress,
        )?;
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
        self.check_for_editor_with_modules(source, None, assets, &MissingModuleLoader)
    }

    /// Validates `source` with external modules for live IDE/LSP diagnostics without emitting a
    /// DOCX.
    pub fn check_for_editor_with_modules<S, M>(
        &self,
        source: &str,
        entry_path: Option<&str>,
        assets: &S,
        modules: &M,
    ) -> Vec<Diagnostic>
    where
        S: AssetStore + ?Sized,
        M: ModuleLoader + ?Sized,
    {
        match self.compile_plan_with_modules(
            source,
            entry_path,
            &InputValues::new(),
            assets,
            modules,
            true,
            &mut NoopProgress,
        ) {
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
        self.build_with_modules(source, None, inputs, assets, &MissingModuleLoader, output)
    }

    /// Compiles `source` with immutable host parameters, assets, and external modules (`import` /
    /// `@include`).
    ///
    /// `entry_path` is the normalized POSIX path of `source` relative to the module root (or `None`
    /// when compiling an entry file directly at the root).
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::InvalidSource`] when module loading, source syntax, host inputs,
    /// evaluation, or an asset is invalid. Returns [`BuildError::Emit`] when package writing fails.
    pub fn build_with_modules<W, S, M>(
        &self,
        source: &str,
        entry_path: Option<&str>,
        inputs: &InputValues,
        assets: &S,
        modules: &M,
        output: W,
    ) -> Result<BuildSuccess<W>, BuildError<W>>
    where
        W: Write + Seek,
        S: AssetStore + ?Sized,
        M: ModuleLoader + ?Sized,
    {
        self.build_with_progress(
            source,
            entry_path,
            inputs,
            assets,
            modules,
            output,
            &mut NoopProgress,
        )
    }

    /// Compiles `source` with external modules while reporting real-time stage progress to `progress`.
    ///
    /// # Errors
    ///
    /// Returns [`BuildError::InvalidSource`] when module loading, source syntax, host inputs,
    /// evaluation, or an asset is invalid. Returns [`BuildError::Emit`] when package writing fails.
    #[allow(clippy::too_many_arguments)]
    pub fn build_with_progress<W, S, M, P>(
        &self,
        source: &str,
        entry_path: Option<&str>,
        inputs: &InputValues,
        assets: &S,
        modules: &M,
        output: W,
        progress: &mut P,
    ) -> Result<BuildSuccess<W>, BuildError<W>>
    where
        W: Write + Seek,
        S: AssetStore + ?Sized,
        M: ModuleLoader + ?Sized,
        P: CompileProgress + ?Sized,
    {
        let package = match self
            .compile_plan_with_modules(source, entry_path, inputs, assets, modules, false, progress)
        {
            Ok(package) => package,
            Err(diagnostics) => {
                return Err(BuildError::InvalidSource(BuildFailure::new(
                    output,
                    diagnostics,
                )));
            }
        };
        progress.stage_started(CompileStage::Emit);
        let emitted = match Emitter::new(output).emit(&package) {
            Ok(emitted) => emitted,
            Err(error) => {
                progress.stage_failed(CompileStage::Emit);
                return Err(BuildError::Emit(error));
            }
        };
        let size = CompileStage::format_bytes(emitted.manifest().byte_len());
        progress.stage_finished(CompileStage::Emit, &size);
        Ok(BuildSuccess { emitted })
    }

    #[allow(clippy::too_many_arguments)]
    fn compile_plan_with_modules<S, M, P>(
        &self,
        source: &str,
        entry_path: Option<&str>,
        inputs: &InputValues,
        assets: &S,
        modules: &M,
        for_editor: bool,
        progress: &mut P,
    ) -> Result<crate::lir::PackagePlan, Vec<Diagnostic>>
    where
        S: AssetStore + ?Sized,
        M: ModuleLoader + ?Sized,
        P: CompileProgress + ?Sized,
    {
        progress.stage_started(CompileStage::Modules);
        let graph = match ModuleGraph::load(source, entry_path, modules) {
            Ok(graph) => graph,
            Err(diagnostics) => {
                progress.stage_failed(CompileStage::Modules);
                return Err(diagnostics);
            }
        };
        let module_count = graph.module_count();
        let bib_count = graph.bib_file_count();
        let modules_detail = match (module_count, bib_count) {
            (1, 0) => "1 file".to_owned(),
            (n, 0) => format!("{n} files"),
            (1, b) => format!("1 file, {b} bib"),
            (n, b) => format!("{n} files, {b} bib"),
        };
        progress.stage_finished(CompileStage::Modules, &modules_detail);

        let result = (|| {
            progress.stage_started(CompileStage::Frontend);
            let frontend = if for_editor {
                Frontend::for_editor(&graph, inputs)
            } else {
                Frontend::new(&graph, inputs)
            };
            let core = match frontend.lower() {
                Ok(core) => core,
                Err(diagnostics) => {
                    progress.stage_failed(CompileStage::Frontend);
                    return Err(diagnostics);
                }
            };
            progress.stage_finished(CompileStage::Frontend, "eval + desugar");

            progress.stage_started(CompileStage::Hir);
            let hir = match CoreLower::new(core).lower() {
                Ok(hir) => hir,
                Err(diagnostics) => {
                    progress.stage_failed(CompileStage::Hir);
                    return Err(diagnostics);
                }
            };
            progress.stage_finished(CompileStage::Hir, "styles + symbols");

            progress.stage_started(CompileStage::Mir);
            let mir = match HirLower::new(hir).lower(assets) {
                Ok(mir) => mir,
                Err(diagnostics) => {
                    progress.stage_failed(CompileStage::Mir);
                    return Err(diagnostics);
                }
            };
            let image_count = mir.image_count();
            let mir_detail = match image_count {
                0 => "layout".to_owned(),
                1 => "layout + 1 image".to_owned(),
                n => format!("layout + {n} images"),
            };
            progress.stage_finished(CompileStage::Mir, &mir_detail);

            progress.stage_started(CompileStage::Lir);
            let package = match MirLower::new(mir).lower() {
                Ok(package) => package,
                Err(diagnostics) => {
                    progress.stage_failed(CompileStage::Lir);
                    return Err(diagnostics);
                }
            };
            let part_count = package.opc_part_count();
            progress.stage_finished(CompileStage::Lir, &format!("{part_count} OPC parts"));
            Ok(package)
        })();
        result.map_err(|mut diagnostics| {
            graph.attach_file_names(&mut diagnostics);
            diagnostics
        })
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
