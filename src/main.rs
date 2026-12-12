mod cli_progress;

use std::env;
use std::error::Error;
use std::fmt;
use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, ExitCode, Stdio};

use annotate_snippets::{AnnotationKind, Level, Renderer, Snippet};
use clap::{Args, Parser, Subcommand, ValueEnum};
use cli_progress::{ProgressMode, ProgressTree};
use tempfile::NamedTempFile;
use word_dsl::{
    BuildError, CompileStage, Compiler, Diagnostic, DiagnosticReport, EmitError, ExtractError,
    ExtractOptions, Extractor, FileSystemAssetStore, FileSystemModuleLoader, Formatter,
    InputJsonError, InputValues, LspServer,
};

#[derive(Debug, Parser)]
#[command(
    name = "word-dsl",
    version,
    about = "Compile, check, format, and serve Word DSL source files",
    args_conflicts_with_subcommands = true,
    subcommand_negates_reqs = true
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,

    /// Word DSL source file to compile.
    #[arg(value_name = "INPUT", required = true)]
    input: Option<PathBuf>,

    /// Destination DOCX path. Defaults to INPUT with a .docx extension.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Root directory for image paths. Defaults to the input file's directory.
    #[arg(long, value_name = "DIR")]
    asset_root: Option<PathBuf>,

    /// Root directory for `import` and `@include` paths. Defaults to the input file's directory.
    #[arg(long, value_name = "DIR")]
    module_root: Option<PathBuf>,

    /// JSON object containing immutable values for the source `params` declaration.
    #[arg(long, value_name = "FILE")]
    params: Option<PathBuf>,

    /// Diagnostic color mode.
    #[arg(long, value_enum, default_value_t)]
    color: ColorMode,

    /// Output format for diagnostics and command results.
    #[arg(long, value_enum, default_value_t)]
    format: OutputFormat,

    /// Terminal progress tree and OSC 9;4 progress bar mode.
    #[arg(long, value_enum, default_value_t)]
    progress: ProgressMode,

    /// Also export a PDF via local `wps2pdf` or LibreOffice (`--pdf` or `--pdf=FILE`).
    #[arg(long, num_args = 0..=1, require_equals = true, value_name = "FILE")]
    pdf: Option<Option<PathBuf>>,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Compile a Word DSL source file into a deterministic DOCX.
    Build(BuildArgs),
    /// Validate a Word DSL source file through the full compiler pipeline without emitting DOCX.
    Check(CheckArgs),
    /// Format Word DSL source files canonically using the lossless CST formatter.
    Fmt(FmtArgs),
    /// Reverse-extract a Word DSL template skeleton from an existing `.docx` file.
    #[command(visible_alias = "scaffold")]
    Extract(ExtractArgs),
    /// Start the Word DSL Language Server Protocol (LSP) server over stdio.
    Lsp,
}

#[derive(Debug, Args)]
struct BuildArgs {
    /// Word DSL source file to compile.
    #[arg(value_name = "INPUT")]
    input: PathBuf,

    /// Destination DOCX path. Defaults to INPUT with a .docx extension.
    #[arg(short, long, value_name = "FILE")]
    output: Option<PathBuf>,

    /// Root directory for image paths. Defaults to the input file's directory.
    #[arg(long, value_name = "DIR")]
    asset_root: Option<PathBuf>,

    /// Root directory for `import` and `@include` paths. Defaults to the input file's directory.
    #[arg(long, value_name = "DIR")]
    module_root: Option<PathBuf>,

    /// JSON object containing immutable values for the source `params` declaration.
    #[arg(long, value_name = "FILE")]
    params: Option<PathBuf>,

    /// Diagnostic color mode.
    #[arg(long, value_enum, default_value_t)]
    color: ColorMode,

    /// Output format for diagnostics and command results.
    #[arg(long, value_enum, default_value_t)]
    format: OutputFormat,

    /// Terminal progress tree and OSC 9;4 progress bar mode.
    #[arg(long, value_enum, default_value_t)]
    progress: ProgressMode,

    /// Also export a PDF via local `wps2pdf` or LibreOffice (`--pdf` or `--pdf=FILE`).
    #[arg(long, num_args = 0..=1, require_equals = true, value_name = "FILE")]
    pdf: Option<Option<PathBuf>>,
}

#[derive(Debug, Args)]
struct CheckArgs {
    /// Word DSL source file to validate.
    #[arg(value_name = "INPUT")]
    input: PathBuf,

    /// Root directory for image paths. Defaults to the input file's directory.
    #[arg(long, value_name = "DIR")]
    asset_root: Option<PathBuf>,

    /// Root directory for `import` and `@include` paths. Defaults to the input file's directory.
    #[arg(long, value_name = "DIR")]
    module_root: Option<PathBuf>,

    /// JSON object containing immutable values for the source `params` declaration.
    #[arg(long, value_name = "FILE")]
    params: Option<PathBuf>,

    /// Diagnostic color mode.
    #[arg(long, value_enum, default_value_t)]
    color: ColorMode,

    /// Output format for diagnostics and command results.
    #[arg(long, value_enum, default_value_t)]
    format: OutputFormat,

    /// Terminal progress tree and OSC 9;4 progress bar mode.
    #[arg(long, value_enum, default_value_t)]
    progress: ProgressMode,
}

#[derive(Debug, Args)]
struct FmtArgs {
    /// Check whether files are canonically formatted without modifying them.
    #[arg(long)]
    check: bool,

    /// Print formatted output to stdout instead of modifying files in place.
    #[arg(long)]
    stdout: bool,

    /// Read source from stdin and write formatted output to stdout.
    #[arg(long, conflicts_with = "inputs")]
    stdin: bool,

    /// Diagnostic color mode.
    #[arg(long, value_enum, default_value_t)]
    color: ColorMode,

    /// Terminal progress tree and OSC 9;4 progress bar mode.
    #[arg(long, value_enum, default_value_t)]
    progress: ProgressMode,

    /// Word DSL source files to format.
    #[arg(value_name = "INPUT")]
    inputs: Vec<PathBuf>,
}

#[derive(Debug, Args)]
struct ExtractArgs {
    /// Existing `.docx` document or template to reverse-extract.
    #[arg(value_name = "INPUT")]
    input: PathBuf,

    /// Destination `.wdsl` path. Defaults to INPUT with a `.wdsl` extension.
    #[arg(short, long, value_name = "FILE", conflicts_with = "stdout")]
    output: Option<PathBuf>,

    /// Print extracted `.wdsl` scaffold to stdout instead of writing a file.
    #[arg(long)]
    stdout: bool,

    /// Emit only the preamble (`--- ... ---`) without `@document`, ready for `import`.
    #[arg(long)]
    template_only: bool,

    /// Include unused custom styles from `word/styles.xml`.
    #[arg(long)]
    all_styles: bool,

    /// Keep every Word section verbatim without collapsing consecutive identical layouts.
    #[arg(long)]
    all_sections: bool,

    /// Always emit numeric `pt` font sizes instead of Chinese type size names (`.小四`, `.五号`, ...).
    #[arg(long)]
    no_chinese_sizes: bool,

    /// Output format for extraction summary.
    #[arg(long, value_enum, default_value_t)]
    format: OutputFormat,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
enum ColorMode {
    #[default]
    Auto,
    Always,
    Never,
}

impl ColorMode {
    fn is_styled(self) -> bool {
        match self {
            Self::Always => true,
            Self::Never => false,
            Self::Auto => io::stderr().is_terminal() && env::var_os("NO_COLOR").is_none(),
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
enum OutputFormat {
    #[default]
    Human,
    Json,
}

#[derive(Debug)]
struct DiagnosticFailure {
    input: PathBuf,
    module_root: PathBuf,
    source: String,
    diagnostics: Vec<Diagnostic>,
}

#[derive(Debug)]
enum RunError {
    Diagnostics(DiagnosticFailure),
    Fatal(CliError),
}

impl From<CliError> for RunError {
    fn from(error: CliError) -> Self {
        Self::Fatal(error)
    }
}

#[derive(Debug)]
enum CliError {
    SameInputAndOutput {
        path: PathBuf,
    },
    Io {
        operation: &'static str,
        path: PathBuf,
        source: io::Error,
    },
    StdinIo {
        operation: &'static str,
        source: io::Error,
    },
    Parameters {
        path: PathBuf,
        source: InputJsonError,
    },
    Emit(EmitError),
    Extract(ExtractError),
    PdfMissingConverter,
    PdfExport {
        backend: &'static str,
        detail: String,
    },
    Usage(&'static str),
    Lsp(String),
}

impl CliError {
    fn io(operation: &'static str, path: impl Into<PathBuf>, source: io::Error) -> Self {
        Self::Io {
            operation,
            path: path.into(),
            source,
        }
    }
}

impl fmt::Display for CliError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::SameInputAndOutput { path } => write!(
                formatter,
                "input and output refer to the same file `{}`",
                path.display()
            ),
            Self::Io {
                operation,
                path,
                source,
            } => write!(
                formatter,
                "failed to {operation} `{}`: {source}",
                path.display()
            ),
            Self::StdinIo { operation, source } => {
                write!(formatter, "failed to {operation}: {source}")
            }
            Self::Parameters { path, source } => write!(
                formatter,
                "failed to parse parameter file `{}`: {source}",
                path.display()
            ),
            Self::Emit(source) => write!(formatter, "failed to emit DOCX: {source}"),
            Self::Extract(source) => write!(formatter, "failed to extract DOCX template: {source}"),
            Self::PdfMissingConverter => write!(
                formatter,
                "failed to export PDF: no converter found in PATH (install `wps2pdf` or LibreOffice `soffice`)"
            ),
            Self::PdfExport { backend, detail } => {
                write!(formatter, "PDF export via `{backend}` failed: {detail}")
            }
            Self::Usage(message) => write!(formatter, "{message}"),
            Self::Lsp(message) => write!(formatter, "LSP server exited with error: {message}"),
        }
    }
}

impl Error for CliError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } | Self::StdinIo { source, .. } => Some(source),
            Self::Parameters { source, .. } => Some(source),
            Self::Emit(source) => Some(source),
            Self::Extract(source) => Some(source),
            Self::SameInputAndOutput { .. }
            | Self::PdfMissingConverter
            | Self::PdfExport { .. }
            | Self::Usage(_)
            | Self::Lsp(_) => None,
        }
    }
}

struct BuildOutput {
    input: PathBuf,
    source: String,
    output: PathBuf,
    pdf_output: Option<PathBuf>,
}

struct CheckOutput {
    input: PathBuf,
    source: String,
}

impl ExtractArgs {
    fn execute(&self) -> ExitCode {
        match self.run() {
            Ok(()) => ExitCode::SUCCESS,
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        }
    }

    fn run(&self) -> Result<(), CliError> {
        let options = ExtractOptions {
            template_only: self.template_only,
            all_styles: self.all_styles,
            all_sections: self.all_sections,
            no_chinese_sizes: self.no_chinese_sizes,
        };
        let outcome = Extractor::new(options)
            .extract_path(&self.input)
            .map_err(CliError::Extract)?;

        if self.stdout {
            io::stdout()
                .write_all(outcome.source().as_bytes())
                .map_err(|source| CliError::StdinIo {
                    operation: "write stdout",
                    source,
                })?;
            return Ok(());
        }

        let output = self
            .output
            .clone()
            .unwrap_or_else(|| self.input.with_extension("wdsl"));
        if PathOps::refer_to_same_file(&self.input, &output)
            .map_err(|error| CliError::io("resolve output", &output, error))?
        {
            return Err(CliError::SameInputAndOutput { path: output });
        }

        let directory = PathOps::parent_or_current(&output);
        if !directory.as_os_str().is_empty() && !directory.exists() {
            fs::create_dir_all(directory)
                .map_err(|error| CliError::io("create output directory", directory, error))?;
        }
        let mut temp = NamedTempFile::new_in(directory)
            .map_err(|error| CliError::io("create temporary output file in", directory, error))?;
        temp.write_all(outcome.source().as_bytes())
            .map_err(|error| CliError::io("write extracted scaffold", &output, error))?;
        temp.as_file()
            .sync_all()
            .map_err(|error| CliError::io("sync extracted scaffold", &output, error))?;
        temp.persist(&output)
            .map_err(|error| CliError::io("replace extracted scaffold", &output, error.error))?;

        let stats = outcome.stats();
        match self.format {
            OutputFormat::Human => {
                println!("wrote {}", output.display());
                eprintln!(
                    "extracted: {} page preset(s), {} doc_grid preset(s), {} built-in style(s), {} paragraph style(s), {} character style(s), {} section(s), {} header/footer region(s)",
                    stats.page_presets,
                    stats.doc_grid_presets,
                    stats.builtin_styles,
                    stats.custom_paragraph_styles,
                    stats.custom_character_styles,
                    stats.sections,
                    stats.header_footer_regions,
                );
                for note in outcome.notes() {
                    eprintln!("note [{}]: {}", note.category(), note.message());
                }
            }
            OutputFormat::Json => {
                let notes_json: Vec<serde_json::Value> = outcome
                    .notes()
                    .iter()
                    .map(|note| {
                        serde_json::json!({
                            "category": note.category(),
                            "message": note.message(),
                        })
                    })
                    .collect();
                let payload = serde_json::json!({
                    "ok": true,
                    "input": self.input.to_string_lossy(),
                    "output": output.to_string_lossy(),
                    "stats": {
                        "has_metadata": stats.has_metadata,
                        "has_settings": stats.has_settings,
                        "page_presets": stats.page_presets,
                        "doc_grid_presets": stats.doc_grid_presets,
                        "builtin_styles": stats.builtin_styles,
                        "custom_paragraph_styles": stats.custom_paragraph_styles,
                        "custom_character_styles": stats.custom_character_styles,
                        "omitted_unused_styles": stats.omitted_unused_styles,
                        "sections": stats.sections,
                        "original_sections": stats.original_sections,
                        "header_footer_regions": stats.header_footer_regions,
                    },
                    "notes": notes_json,
                });
                println!("{payload}");
            }
        }
        Ok(())
    }
}

impl Cli {
    fn execute(self) -> ExitCode {
        match self.command {
            Some(Command::Build(args)) => args.execute(),
            Some(Command::Check(args)) => args.execute(),
            Some(Command::Fmt(args)) => args.execute(),
            Some(Command::Extract(args)) => args.execute(),
            Some(Command::Lsp) => match LspServer::stdio() {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("error: {}", CliError::Lsp(error.to_string()));
                    ExitCode::FAILURE
                }
            },
            None => {
                let Some(input) = self.input else {
                    eprintln!("error: missing required input file");
                    return ExitCode::FAILURE;
                };
                BuildArgs {
                    input,
                    output: self.output,
                    asset_root: self.asset_root,
                    module_root: self.module_root,
                    params: self.params,
                    color: self.color,
                    format: self.format,
                    progress: self.progress,
                    pdf: self.pdf,
                }
                .execute()
            }
        }
    }
}

impl BuildArgs {
    fn execute(&self) -> ExitCode {
        match self.compile_file() {
            Ok(built) => {
                match self.format {
                    OutputFormat::Human => {
                        println!("wrote {}", built.output.display());
                        if let Some(pdf_path) = &built.pdf_output {
                            println!("wrote {}", pdf_path.display());
                        }
                    }
                    OutputFormat::Json => {
                        let input_display = built.input.to_string_lossy();
                        let output_display = built.output.to_string_lossy();
                        let report =
                            DiagnosticReport::new(Some(input_display.as_ref()), &built.source, &[])
                                .with_output(output_display.as_ref());
                        println!("{}", report.to_json());
                    }
                }
                ExitCode::SUCCESS
            }
            Err(RunError::Diagnostics(failure)) => {
                failure.render(self.format, self.color);
                ExitCode::FAILURE
            }
            Err(RunError::Fatal(error)) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        }
    }

    fn compile_file(&self) -> Result<BuildOutput, RunError> {
        let source = fs::read_to_string(&self.input)
            .map_err(|error| CliError::io("read source", &self.input, error))?;
        let output = self
            .output
            .clone()
            .unwrap_or_else(|| self.input.with_extension("docx"));

        if PathOps::refer_to_same_file(&self.input, &output)
            .map_err(|error| CliError::io("resolve output", &output, error))?
        {
            return Err(CliError::SameInputAndOutput { path: output }.into());
        }

        let pdf_plan = match &self.pdf {
            Some(explicit_pdf) => {
                let pdf_path = explicit_pdf
                    .clone()
                    .filter(|path| !path.as_os_str().is_empty())
                    .unwrap_or_else(|| output.with_extension("pdf"));
                let backend = PdfExporter::detect().ok_or(CliError::PdfMissingConverter)?;
                Some((backend, pdf_path))
            }
            None => None,
        };

        let assets = PathOps::load_assets(&self.input, self.asset_root.as_deref())?;
        let (modules, entry_path) =
            PathOps::load_modules(&self.input, self.module_root.as_deref())?;
        let module_root = modules.root().to_path_buf();
        let inputs = PathOps::load_inputs(self.params.as_deref())?;

        let output_directory = PathOps::parent_or_current(&output);
        let temporary = NamedTempFile::new_in(output_directory)
            .map_err(|error| CliError::io("create temporary output in", output_directory, error))?;

        let mut progress = ProgressTree::for_build(
            self.progress,
            self.color.is_styled(),
            self.format == OutputFormat::Human,
            pdf_plan.as_ref().map(|(backend, _)| backend.label()),
        );

        let compiled = match Compiler::new().build_with_progress(
            &source,
            entry_path.as_deref(),
            &inputs,
            &assets,
            &modules,
            temporary,
            &mut progress,
        ) {
            Ok(success) => success.into_output(),
            Err(BuildError::InvalidSource(failure)) => {
                progress.finish();
                let diagnostics = failure.diagnostics().to_vec();
                drop(failure.into_output());
                return Err(RunError::Diagnostics(DiagnosticFailure {
                    input: self.input.clone(),
                    module_root,
                    source,
                    diagnostics,
                }));
            }
            Err(BuildError::Emit(error)) => {
                progress.finish();
                return Err(CliError::Emit(error).into());
            }
        };

        compiled
            .as_file()
            .sync_all()
            .map_err(|error| CliError::io("sync temporary output for", &output, error))?;
        compiled
            .persist(&output)
            .map_err(|error| CliError::io("replace output", &output, error.error))?;

        let pdf_output = if let Some((backend, pdf_path)) = pdf_plan {
            progress.start_stage("pdf", backend.active_hint());
            match backend.export(&output, &pdf_path) {
                Ok(byte_len) => {
                    progress.finish_stage("pdf", &CompileStage::format_bytes(byte_len));
                    Some(pdf_path)
                }
                Err(error) => {
                    progress.fail_stage("pdf");
                    progress.finish();
                    return Err(error.into());
                }
            }
        } else {
            None
        };

        progress.finish();
        Ok(BuildOutput {
            input: self.input.clone(),
            source,
            output,
            pdf_output,
        })
    }
}

impl CheckArgs {
    fn execute(&self) -> ExitCode {
        match self.check_file() {
            Ok(checked) => {
                match self.format {
                    OutputFormat::Human => println!("ok {}", checked.input.display()),
                    OutputFormat::Json => {
                        let input_display = checked.input.to_string_lossy();
                        let report = DiagnosticReport::new(
                            Some(input_display.as_ref()),
                            &checked.source,
                            &[],
                        );
                        println!("{}", report.to_json());
                    }
                }
                ExitCode::SUCCESS
            }
            Err(RunError::Diagnostics(failure)) => {
                failure.render(self.format, self.color);
                ExitCode::FAILURE
            }
            Err(RunError::Fatal(error)) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        }
    }

    fn check_file(&self) -> Result<CheckOutput, RunError> {
        let source = fs::read_to_string(&self.input)
            .map_err(|error| CliError::io("read source", &self.input, error))?;
        let assets = PathOps::load_assets(&self.input, self.asset_root.as_deref())?;
        let (modules, entry_path) =
            PathOps::load_modules(&self.input, self.module_root.as_deref())?;
        let module_root = modules.root().to_path_buf();
        let inputs = PathOps::load_inputs(self.params.as_deref())?;

        let mut progress = ProgressTree::for_check(
            self.progress,
            self.color.is_styled(),
            self.format == OutputFormat::Human,
        );
        let result = Compiler::new().check_with_progress(
            &source,
            entry_path.as_deref(),
            &inputs,
            &assets,
            &modules,
            &mut progress,
        );
        progress.finish();

        match result {
            Ok(()) => Ok(CheckOutput {
                input: self.input.clone(),
                source,
            }),
            Err(diagnostics) => Err(RunError::Diagnostics(DiagnosticFailure {
                input: self.input.clone(),
                module_root,
                source,
                diagnostics,
            })),
        }
    }
}

impl FmtArgs {
    fn execute(&self) -> ExitCode {
        match self.run() {
            Ok(all_clean) => {
                if all_clean {
                    ExitCode::SUCCESS
                } else {
                    ExitCode::FAILURE
                }
            }
            Err(error) => {
                eprintln!("error: {error}");
                ExitCode::FAILURE
            }
        }
    }

    fn run(&self) -> Result<bool, CliError> {
        let formatter = Formatter::new();
        if self.stdin {
            let mut source = String::new();
            io::stdin()
                .read_to_string(&mut source)
                .map_err(|source| CliError::StdinIo {
                    operation: "read stdin",
                    source,
                })?;
            let formatted = formatter.format(&source);
            if self.check {
                return Ok(formatted == source);
            }
            io::stdout()
                .write_all(formatted.as_bytes())
                .map_err(|source| CliError::StdinIo {
                    operation: "write stdout",
                    source,
                })?;
            return Ok(true);
        }

        if self.inputs.is_empty() {
            return Err(CliError::Usage(
                "specify at least one input file or pass `--stdin`",
            ));
        }

        let file_labels: Vec<String> = self
            .inputs
            .iter()
            .map(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .map_or_else(|| path.display().to_string(), ToOwned::to_owned)
            })
            .collect();
        let mut progress = if self.stdout {
            ProgressTree::for_batch_fmt(ProgressMode::Never, false, &[])
        } else {
            ProgressTree::for_batch_fmt(self.progress, self.color.is_styled(), &file_labels)
        };

        let mut all_formatted = true;
        let mut unformatted_paths = Vec::new();
        for (index, path) in self.inputs.iter().enumerate() {
            let stage_id = format!("fmt:{index}");
            progress.start_stage(
                &stage_id,
                if self.check {
                    "checking..."
                } else {
                    "formatting..."
                },
            );
            let source = fs::read_to_string(path).map_err(|error| {
                progress.fail_stage(&stage_id);
                CliError::io("read source", path, error)
            })?;
            let formatted = formatter.format(&source);
            if self.check {
                if formatted != source {
                    unformatted_paths.push(path.clone());
                    all_formatted = false;
                    progress.finish_stage(&stage_id, "needs format");
                } else {
                    progress.finish_stage(&stage_id, "clean");
                }
                continue;
            }
            if self.stdout {
                io::stdout()
                    .write_all(formatted.as_bytes())
                    .map_err(|source| CliError::StdinIo {
                        operation: "write stdout",
                        source,
                    })?;
                continue;
            }
            if formatted != source {
                let directory = PathOps::parent_or_current(path);
                let mut temp = NamedTempFile::new_in(directory).map_err(|error| {
                    progress.fail_stage(&stage_id);
                    CliError::io("create temporary formatted file in", directory, error)
                })?;
                temp.write_all(formatted.as_bytes()).map_err(|error| {
                    progress.fail_stage(&stage_id);
                    CliError::io("write formatted file", path, error)
                })?;
                temp.as_file().sync_all().map_err(|error| {
                    progress.fail_stage(&stage_id);
                    CliError::io("sync formatted file", path, error)
                })?;
                temp.persist(path).map_err(|error| {
                    progress.fail_stage(&stage_id);
                    CliError::io("replace formatted file", path, error.error)
                })?;
                progress.finish_stage(&stage_id, "reformatted");
            } else {
                progress.finish_stage(&stage_id, "unchanged");
            }
        }
        progress.finish();
        for path in unformatted_paths {
            eprintln!("would reformat {}", path.display());
        }
        Ok(all_formatted)
    }
}

impl DiagnosticFailure {
    fn load_child_sources(&self) -> Vec<(String, String)> {
        let mut loaded = Vec::<(String, String)>::new();
        for diagnostic in &self.diagnostics {
            let Some(rel_path) = diagnostic.file() else {
                continue;
            };
            if loaded.iter().any(|(path, _)| path == rel_path) {
                continue;
            }
            if let Ok(text) = fs::read_to_string(self.module_root.join(rel_path)) {
                loaded.push((rel_path.to_owned(), text));
            }
        }
        loaded
    }

    fn render(&self, format: OutputFormat, color: ColorMode) {
        let child_sources = self.load_child_sources();
        match format {
            OutputFormat::Json => {
                let path = self.input.to_string_lossy();
                let borrowed: Vec<(&str, &str)> = child_sources
                    .iter()
                    .map(|(file, text)| (file.as_str(), text.as_str()))
                    .collect();
                let report =
                    DiagnosticReport::new(Some(path.as_ref()), &self.source, &self.diagnostics)
                        .with_module_sources(borrowed);
                println!("{}", report.to_json());
            }
            OutputFormat::Human => {
                let renderer = match color {
                    ColorMode::Always => Renderer::styled(),
                    ColorMode::Never => Renderer::plain(),
                    ColorMode::Auto if io::stderr().is_terminal() => Renderer::styled(),
                    ColorMode::Auto => Renderer::plain(),
                };
                let default_path = self.input.to_string_lossy();

                for diagnostic in &self.diagnostics {
                    let (source_text, display_path) = diagnostic
                        .file()
                        .and_then(|rel_path| {
                            child_sources
                                .iter()
                                .find(|(file, _)| file == rel_path)
                                .map(|(file, text)| (text.as_str(), file.as_str()))
                        })
                        .unwrap_or((self.source.as_str(), default_path.as_ref()));
                    let span = diagnostic.primary_span();
                    let start = (span.start() as usize).min(source_text.len());
                    let end = (span.end() as usize).clamp(start, source_text.len());
                    let report = [Level::ERROR
                        .primary_title(diagnostic.message())
                        .id(diagnostic.code().as_str())
                        .element(
                            Snippet::source(source_text)
                                .path(display_path)
                                .annotation(AnnotationKind::Primary.span(start..end)),
                        )];
                    eprintln!("{}", renderer.render(&report));
                }
            }
        }
    }
}

struct PathOps;

impl PathOps {
    fn parent_or_current(path: &Path) -> &Path {
        path.parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."))
    }

    fn refer_to_same_file(input: &Path, output: &Path) -> io::Result<bool> {
        let input = fs::canonicalize(input)?;
        let output = match fs::canonicalize(output) {
            Ok(output) => output,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                let Some(file_name) = output.file_name() else {
                    return Ok(false);
                };
                fs::canonicalize(Self::parent_or_current(output))?.join(file_name)
            }
            Err(error) => return Err(error),
        };
        Ok(input == output)
    }

    fn load_assets(
        input: &Path,
        asset_root: Option<&Path>,
    ) -> Result<FileSystemAssetStore, CliError> {
        let root = asset_root.map_or_else(
            || Self::parent_or_current(input).to_path_buf(),
            Path::to_path_buf,
        );
        FileSystemAssetStore::new(&root)
            .map_err(|error| CliError::io("open asset root", &root, error))
    }

    fn load_modules(
        input: &Path,
        module_root: Option<&Path>,
    ) -> Result<(FileSystemModuleLoader, Option<String>), CliError> {
        let root = module_root.map_or_else(
            || Self::parent_or_current(input).to_path_buf(),
            Path::to_path_buf,
        );
        let loader = FileSystemModuleLoader::new(&root)
            .map_err(|error| CliError::io("open module root", &root, error))?;
        let entry_path = fs::canonicalize(input)
            .ok()
            .and_then(|canonical| {
                canonical
                    .strip_prefix(loader.root())
                    .ok()
                    .map(Path::to_path_buf)
            })
            .map(|relative| {
                relative
                    .components()
                    .filter_map(|component| match component {
                        std::path::Component::Normal(part) => part.to_str(),
                        _ => None,
                    })
                    .collect::<Vec<_>>()
                    .join("/")
            })
            .filter(|path| !path.is_empty());
        Ok((loader, entry_path))
    }

    fn load_inputs(params: Option<&Path>) -> Result<InputValues, CliError> {
        if let Some(path) = params {
            let json = fs::read_to_string(path)
                .map_err(|error| CliError::io("read parameter file", path, error))?;
            InputValues::from_json_str(&json).map_err(|source| CliError::Parameters {
                path: path.to_path_buf(),
                source,
            })
        } else {
            Ok(InputValues::new())
        }
    }
}

enum PdfBackend {
    Wps2Pdf(PathBuf),
    Soffice { label: &'static str, bin: PathBuf },
}

impl PdfBackend {
    const fn label(&self) -> &'static str {
        match self {
            Self::Wps2Pdf(_) => "wps2pdf",
            Self::Soffice { label, .. } => label,
        }
    }

    const fn active_hint(&self) -> &'static str {
        match self {
            Self::Wps2Pdf(_) => "updating fields & exporting...",
            Self::Soffice { .. } => "converting docx to pdf...",
        }
    }

    fn export(&self, docx_path: &Path, pdf_path: &Path) -> Result<u64, CliError> {
        let stdout_file = NamedTempFile::new().map_err(|error| CliError::PdfExport {
            backend: self.label(),
            detail: format!("failed to create stdout capture file: {error}"),
        })?;
        let stderr_file = NamedTempFile::new().map_err(|error| CliError::PdfExport {
            backend: self.label(),
            detail: format!("failed to create stderr capture file: {error}"),
        })?;
        let stdout_handle = stdout_file.reopen().map_err(|error| CliError::PdfExport {
            backend: self.label(),
            detail: format!("failed to reopen stdout capture file: {error}"),
        })?;
        let stderr_handle = stderr_file.reopen().map_err(|error| CliError::PdfExport {
            backend: self.label(),
            detail: format!("failed to reopen stderr capture file: {error}"),
        })?;

        let mut command = match self {
            Self::Wps2Pdf(bin) => {
                let mut cmd = ProcessCommand::new(bin);
                cmd.arg("-q").arg(docx_path).arg("-o").arg(pdf_path);
                cmd
            }
            Self::Soffice { bin, .. } => {
                let out_dir = PathOps::parent_or_current(pdf_path);
                let mut cmd = ProcessCommand::new(bin);
                cmd.args(["--headless", "--convert-to", "pdf", "--outdir"])
                    .arg(out_dir)
                    .arg(docx_path);
                cmd
            }
        };

        // Redirect child output to temp files instead of pipes so detached helper daemons
        // spawned by desktop office suites (e.g. WPS background helpers) can never hold pipes
        // open and stall PDF export after the main converter process exits.
        let status = command
            .stdin(Stdio::null())
            .stdout(Stdio::from(stdout_handle))
            .stderr(Stdio::from(stderr_handle))
            .status()
            .map_err(|error| CliError::PdfExport {
                backend: self.label(),
                detail: error.to_string(),
            })?;

        if !status.success() {
            let stderr = fs::read_to_string(stderr_file.path())
                .unwrap_or_default()
                .trim()
                .to_owned();
            let stdout = fs::read_to_string(stdout_file.path())
                .unwrap_or_default()
                .trim()
                .to_owned();
            let detail = if !stderr.is_empty() {
                stderr
            } else if !stdout.is_empty() {
                stdout
            } else {
                format!("exited with status {status}")
            };
            return Err(CliError::PdfExport {
                backend: self.label(),
                detail,
            });
        }

        if let Self::Soffice { .. } = self {
            let out_dir = PathOps::parent_or_current(pdf_path);
            let default_name = docx_path
                .file_stem()
                .map(|stem| out_dir.join(stem).with_extension("pdf"));
            if let Some(generated) = default_name
                && generated != pdf_path
                && generated.is_file()
            {
                #[cfg(windows)]
                if pdf_path.exists() {
                    let _ = fs::remove_file(pdf_path);
                }
                fs::rename(&generated, pdf_path)
                    .map_err(|error| CliError::io("rename generated PDF", pdf_path, error))?;
            }
        }

        let metadata = fs::metadata(pdf_path)
            .map_err(|error| CliError::io("inspect exported PDF", pdf_path, error))?;
        Ok(metadata.len())
    }
}

struct PdfExporter;

impl PdfExporter {
    fn detect() -> Option<PdfBackend> {
        if let Some(override_bin) = env::var_os("WORD_DSL_PDF_BIN") {
            let path = PathBuf::from(override_bin);
            if path.is_file() {
                let is_soffice = path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| name.contains("soffice") || name.contains("libreoffice"));
                return Some(if is_soffice {
                    PdfBackend::Soffice {
                        label: "soffice",
                        bin: path,
                    }
                } else {
                    PdfBackend::Wps2Pdf(path)
                });
            }
        }
        if let Some(bin) = Self::find_in_path("wps2pdf") {
            return Some(PdfBackend::Wps2Pdf(bin));
        }
        if let Some(bin) = Self::find_in_path("soffice") {
            return Some(PdfBackend::Soffice {
                label: "soffice",
                bin,
            });
        }
        if let Some(bin) = Self::find_in_path("libreoffice") {
            return Some(PdfBackend::Soffice {
                label: "libreoffice",
                bin,
            });
        }
        None
    }

    fn find_in_path(executable: &str) -> Option<PathBuf> {
        let path_var = env::var_os("PATH")?;
        for dir in env::split_paths(&path_var) {
            let candidate = dir.join(executable);
            if candidate.is_file() {
                return Some(candidate);
            }
            #[cfg(windows)]
            for ext in ["exe", "cmd", "bat"] {
                let with_ext = dir.join(format!("{executable}.{ext}"));
                if with_ext.is_file() {
                    return Some(with_ext);
                }
            }
        }
        None
    }
}

fn main() -> ExitCode {
    Cli::parse().execute()
}
