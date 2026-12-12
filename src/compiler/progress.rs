//! Zero-overhead compile-stage progress reporting hooks for the compiler pipeline.

/// One discrete stage in the Word DSL compilation pipeline.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum CompileStage {
    /// Loading `import` / `@include` module DAG and parsing lossless CSTs.
    Modules,
    /// Type-checking, evaluating `params`/`fn`/`component`/`@for`, and desugaring to Core IR.
    Frontend,
    /// Lowering Core IR into story-isolated HIR with symbol and style catalogs.
    Hir,
    /// Resolving layout, table occupancy, OMML, and loading binary image assets into MIR.
    Mir,
    /// Lowering MIR into the Schema-ready OOXML OPC package plan (LIR).
    Lir,
    /// Streaming deterministic XML and ZIP entries to the destination `.docx`.
    Emit,
}

impl CompileStage {
    /// Returns the short canonical label shown in progress trees.
    pub const fn name(self) -> &'static str {
        match self {
            Self::Modules => "modules",
            Self::Frontend => "frontend",
            Self::Hir => "hir",
            Self::Mir => "mir",
            Self::Lir => "lir",
            Self::Emit => "emit",
        }
    }

    /// Returns a brief active-state description while this stage is executing.
    pub const fn active_hint(self) -> &'static str {
        match self {
            Self::Modules => "loading & parsing...",
            Self::Frontend => "evaluating & desugaring...",
            Self::Hir => "building stories & symbols...",
            Self::Mir => "layout & loading assets...",
            Self::Lir => "planning OPC package...",
            Self::Emit => "writing deterministic docx...",
        }
    }

    /// Formats a byte count using compact binary units (`B`, `KiB`, `MiB`).
    pub fn format_bytes(bytes: u64) -> String {
        if bytes < 1024 {
            format!("{bytes} B")
        } else if bytes < 1024 * 1024 {
            let kib_tenths = (bytes * 10 + 512) / 1024;
            if kib_tenths >= 1000 {
                format!("{} KiB", (bytes + 512) / 1024)
            } else if kib_tenths.is_multiple_of(10) {
                format!("{} KiB", kib_tenths / 10)
            } else {
                format!("{}.{} KiB", kib_tenths / 10, kib_tenths % 10)
            }
        } else {
            let mib_tenths = (bytes * 10 + 524_288) / 1_048_576;
            format!("{}.{} MiB", mib_tenths / 10, mib_tenths % 10)
        }
    }
}

/// Receives real-time stage lifecycle notifications during compilation.
pub trait CompileProgress {
    /// Called immediately before `stage` begins executing.
    fn stage_started(&mut self, stage: CompileStage);

    /// Called immediately after `stage` completes with a concise detail summary
    /// (for example `"12 files"`, `"layout + 3 images"`, or `"312 KiB"`).
    fn stage_finished(&mut self, stage: CompileStage, detail: &str);

    /// Called when `stage` terminates with source diagnostics or an emit failure.
    fn stage_failed(&mut self, stage: CompileStage);
}

/// Zero-sized no-op observer used by non-progress `Compiler` entry points.
pub(crate) struct NoopProgress;

impl CompileProgress for NoopProgress {
    fn stage_started(&mut self, _stage: CompileStage) {}

    fn stage_finished(&mut self, _stage: CompileStage, _detail: &str) {}

    fn stage_failed(&mut self, _stage: CompileStage) {}
}
