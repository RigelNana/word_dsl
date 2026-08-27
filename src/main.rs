use std::error::Error;
use std::fmt;
use std::fs;
use std::io::{self, IsTerminal};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use annotate_snippets::{AnnotationKind, Level, Renderer, Snippet};
use clap::{Parser, ValueEnum};
use tempfile::NamedTempFile;
use word_dsl::{
    BuildError, Compiler, Diagnostic, EmitError, FileSystemAssetStore, InputJsonError, InputValues,
};

#[derive(Debug, Parser)]
#[command(
    name = "word-dsl",
    version,
    about = "Compile a Word DSL source file into a deterministic DOCX"
)]
struct Cli {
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
}

#[derive(Clone, Copy, Debug, Default, ValueEnum)]
enum ColorMode {
    #[default]
    Auto,
    Always,
    Never,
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
    Parameters {
        path: PathBuf,
        source: InputJsonError,
    },
    Emit(EmitError),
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
            Self::Parameters { path, source } => write!(
                formatter,
                "failed to parse parameter file `{}`: {source}",
                path.display()
            ),
            Self::Emit(source) => write!(formatter, "failed to emit DOCX: {source}"),
        }
    }
}

impl Error for CliError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            Self::Parameters { source, .. } => Some(source),
            Self::Emit(source) => Some(source),
            Self::SameInputAndOutput { .. } => None,
        }
    }
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match compile_file(&cli) {
        Ok(output) => {
            println!("wrote {}", output.display());
            ExitCode::SUCCESS
        }
        Err(RunError::Diagnostics(failure)) => {
            render_diagnostics(&failure, cli.color);
            ExitCode::FAILURE
        }
        Err(RunError::Fatal(error)) => {
            eprintln!("error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn compile_file(cli: &Cli) -> Result<PathBuf, RunError> {
    let source = fs::read_to_string(&cli.input)
        .map_err(|error| CliError::io("read source", &cli.input, error))?;
    let output = cli
        .output
        .clone()
        .unwrap_or_else(|| cli.input.with_extension("docx"));

    if paths_refer_to_same_file(&cli.input, &output)
        .map_err(|error| CliError::io("resolve output", &output, error))?
    {
        return Err(CliError::SameInputAndOutput { path: output }.into());
    }

    let asset_root = cli
        .asset_root
        .clone()
        .unwrap_or_else(|| parent_or_current(&cli.input).to_path_buf());
    let assets = FileSystemAssetStore::new(&asset_root)
        .map_err(|error| CliError::io("open asset root", &asset_root, error))?;
    let inputs = if let Some(path) = &cli.params {
        let json = fs::read_to_string(path)
            .map_err(|error| CliError::io("read parameter file", path, error))?;
        InputValues::from_json_str(&json).map_err(|source| CliError::Parameters {
            path: path.clone(),
            source,
        })?
    } else {
        InputValues::new()
    };

    let output_directory = parent_or_current(&output);
    let temporary = NamedTempFile::new_in(output_directory)
        .map_err(|error| CliError::io("create temporary output in", output_directory, error))?;
    let compiled = match Compiler::new().build_with_inputs(&source, &inputs, &assets, temporary) {
        Ok(success) => success.into_output(),
        Err(BuildError::InvalidSource(failure)) => {
            let diagnostics = failure.diagnostics().to_vec();
            drop(failure.into_output());
            return Err(RunError::Diagnostics(DiagnosticFailure {
                input: cli.input.clone(),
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
    Ok(output)
}

fn parent_or_current(path: &Path) -> &Path {
    path.parent()
        .filter(|parent| !parent.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."))
}

fn paths_refer_to_same_file(input: &Path, output: &Path) -> io::Result<bool> {
    let input = fs::canonicalize(input)?;
    let output = match fs::canonicalize(output) {
        Ok(output) => output,
        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            let Some(file_name) = output.file_name() else {
                return Ok(false);
            };
            fs::canonicalize(parent_or_current(output))?.join(file_name)
        }
        Err(error) => return Err(error),
    };
    Ok(input == output)
}

fn render_diagnostics(failure: &DiagnosticFailure, color: ColorMode) {
    let renderer = match color {
        ColorMode::Always => Renderer::styled(),
        ColorMode::Never => Renderer::plain(),
        ColorMode::Auto if io::stderr().is_terminal() => Renderer::styled(),
        ColorMode::Auto => Renderer::plain(),
    };
    let path = failure.input.to_string_lossy();

    for diagnostic in &failure.diagnostics {
        let span = diagnostic.primary_span();
        let start = (span.start() as usize).min(failure.source.len());
        let end = (span.end() as usize).clamp(start, failure.source.len());
        let report = [Level::ERROR
            .primary_title(diagnostic.message())
            .id(diagnostic.code().as_str())
            .element(
                Snippet::source(&failure.source)
                    .path(path.as_ref())
                    .annotation(AnnotationKind::Primary.span(start..end)),
            )];
        eprintln!("{}", renderer.render(&report));
    }
}
