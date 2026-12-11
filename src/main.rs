use std::error::Error;
use std::fmt;
use std::fs;
use std::io::{self, IsTerminal, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use annotate_snippets::{AnnotationKind, Level, Renderer, Snippet};
use clap::{Args, Parser, Subcommand, ValueEnum};
use tempfile::NamedTempFile;
use word_dsl::{
    BuildError, Compiler, Diagnostic, DiagnosticReport, EmitError, FileSystemAssetStore, Formatter,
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

    /// JSON object containing immutable values for the source `params` declaration.
    #[arg(long, value_name = "FILE")]
    params: Option<PathBuf>,

    /// Diagnostic color mode.
    #[arg(long, value_enum, default_value_t)]
    color: ColorMode,

    /// Output format for diagnostics and command results.
    #[arg(long, value_enum, default_value_t)]
    format: OutputFormat,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Compile a Word DSL source file into a deterministic DOCX.
    Build(BuildArgs),
    /// Validate a Word DSL source file through the full compiler pipeline without emitting DOCX.
    Check(CheckArgs),
    /// Format Word DSL source files canonically using the lossless CST formatter.
    Fmt(FmtArgs),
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

    /// JSON object containing immutable values for the source `params` declaration.
    #[arg(long, value_name = "FILE")]
    params: Option<PathBuf>,

    /// Diagnostic color mode.
    #[arg(long, value_enum, default_value_t)]
    color: ColorMode,

    /// Output format for diagnostics and command results.
    #[arg(long, value_enum, default_value_t)]
    format: OutputFormat,
}

#[derive(Debug, Args)]
struct CheckArgs {
    /// Word DSL source file to validate.
    #[arg(value_name = "INPUT")]
    input: PathBuf,

    /// Root directory for image paths. Defaults to the input file's directory.
    #[arg(long, value_name = "DIR")]
    asset_root: Option<PathBuf>,

    /// JSON object containing immutable values for the source `params` declaration.
    #[arg(long, value_name = "FILE")]
    params: Option<PathBuf>,

    /// Diagnostic color mode.
    #[arg(long, value_enum, default_value_t)]
    color: ColorMode,

    /// Output format for diagnostics and command results.
    #[arg(long, value_enum, default_value_t)]
    format: OutputFormat,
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

    /// Word DSL source files to format.
    #[arg(value_name = "INPUT")]
    inputs: Vec<PathBuf>,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, ValueEnum)]
enum ColorMode {
    #[default]
    Auto,
    Always,
    Never,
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
            Self::SameInputAndOutput { .. } | Self::Usage(_) | Self::Lsp(_) => None,
        }
    }
}

struct BuildOutput {
    input: PathBuf,
    source: String,
    output: PathBuf,
}

struct CheckOutput {
    input: PathBuf,
    source: String,
}

impl Cli {
    fn execute(self) -> ExitCode {
        match self.command {
            Some(Command::Build(args)) => args.execute(),
            Some(Command::Check(args)) => args.execute(),
            Some(Command::Fmt(args)) => args.execute(),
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
                    params: self.params,
                    color: self.color,
                    format: self.format,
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
                    OutputFormat::Human => println!("wrote {}", built.output.display()),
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

        let assets = PathOps::load_assets(&self.input, self.asset_root.as_deref())?;
        let inputs = PathOps::load_inputs(self.params.as_deref())?;

        let output_directory = PathOps::parent_or_current(&output);
        let temporary = NamedTempFile::new_in(output_directory)
            .map_err(|error| CliError::io("create temporary output in", output_directory, error))?;
        let compiled = match Compiler::new().build_with_inputs(&source, &inputs, &assets, temporary)
        {
            Ok(success) => success.into_output(),
            Err(BuildError::InvalidSource(failure)) => {
                let diagnostics = failure.diagnostics().to_vec();
                drop(failure.into_output());
                return Err(RunError::Diagnostics(DiagnosticFailure {
                    input: self.input.clone(),
                    source,
                    diagnostics,
                }));
            }
            Err(BuildError::Emit(error)) => return Err(CliError::Emit(error).into()),
        };

        compiled
            .as_file()
            .sync_all()
            .map_err(|error| CliError::io("sync temporary output for", &output, error))?;
        compiled
            .persist(&output)
            .map_err(|error| CliError::io("replace output", &output, error.error))?;
        Ok(BuildOutput {
            input: self.input.clone(),
            source,
            output,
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
        let inputs = PathOps::load_inputs(self.params.as_deref())?;

        match Compiler::new().check_with_inputs(&source, &inputs, &assets) {
            Ok(()) => Ok(CheckOutput {
                input: self.input.clone(),
                source,
            }),
            Err(diagnostics) => Err(RunError::Diagnostics(DiagnosticFailure {
                input: self.input.clone(),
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

        let mut all_formatted = true;
        for path in &self.inputs {
            let source = fs::read_to_string(path)
                .map_err(|error| CliError::io("read source", path, error))?;
            let formatted = formatter.format(&source);
            if self.check {
                if formatted != source {
                    eprintln!("would reformat {}", path.display());
                    all_formatted = false;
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
                    CliError::io("create temporary formatted file in", directory, error)
                })?;
                temp.write_all(formatted.as_bytes())
                    .map_err(|error| CliError::io("write formatted file", path, error))?;
                temp.as_file()
                    .sync_all()
                    .map_err(|error| CliError::io("sync formatted file", path, error))?;
                temp.persist(path)
                    .map_err(|error| CliError::io("replace formatted file", path, error.error))?;
            }
        }
        Ok(all_formatted)
    }
}

impl DiagnosticFailure {
    fn render(&self, format: OutputFormat, color: ColorMode) {
        match format {
            OutputFormat::Json => {
                let path = self.input.to_string_lossy();
                let report =
                    DiagnosticReport::new(Some(path.as_ref()), &self.source, &self.diagnostics);
                println!("{}", report.to_json());
            }
            OutputFormat::Human => {
                let renderer = match color {
                    ColorMode::Always => Renderer::styled(),
                    ColorMode::Never => Renderer::plain(),
                    ColorMode::Auto if io::stderr().is_terminal() => Renderer::styled(),
                    ColorMode::Auto => Renderer::plain(),
                };
                let path = self.input.to_string_lossy();

                for diagnostic in &self.diagnostics {
                    let span = diagnostic.primary_span();
                    let start = (span.start() as usize).min(self.source.len());
                    let end = (span.end() as usize).clamp(start, self.source.len());
                    let report = [Level::ERROR
                        .primary_title(diagnostic.message())
                        .id(diagnostic.code().as_str())
                        .element(
                            Snippet::source(&self.source)
                                .path(path.as_ref())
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

fn main() -> ExitCode {
    Cli::parse().execute()
}
