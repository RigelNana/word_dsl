use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

use indexmap::IndexMap;

use crate::diagnostic::Diagnostic;
use crate::source::{SourceFile, SourceSpan};
use crate::syntax::{self, Parse};

/// Maximum number of unique normalized modules in one compilation graph.
pub(crate) const MAX_MODULES: usize = 128;

/// Maximum dependency chain depth across `import` and `@include` edges.
pub(crate) const MAX_MODULE_DEPTH: usize = 32;

/// Supplies immutable UTF-8 Word DSL source modules for `import` and `@include`.
///
/// The compiler passes normalized POSIX-style relative paths (such as `"templates/thesis.wdsl"` or
/// `"chapters/ch1.wdsl"`). Implementations own path validation, sandboxing, caching, and I/O.
pub trait ModuleLoader {
    /// The error returned when a module cannot be loaded.
    type Error: fmt::Display;

    /// Loads one UTF-8 DSL module by its normalized relative path.
    fn load(&self, path: &str) -> Result<String, Self::Error>;
}

/// Loads DSL modules beneath one canonical filesystem project root.
#[derive(Clone, Debug)]
pub struct FileSystemModuleLoader {
    root: PathBuf,
}

impl FileSystemModuleLoader {
    /// Creates a module loader jailed beneath an existing directory.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when `root` cannot be canonicalized or is not a directory.
    pub fn new(root: impl AsRef<Path>) -> io::Result<Self> {
        let root = fs::canonicalize(root)?;
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotADirectory,
                "module root is not a directory",
            ));
        }
        Ok(Self { root })
    }

    /// Returns the canonical project root directory.
    pub fn root(&self) -> &Path {
        &self.root
    }
}

impl ModuleLoader for FileSystemModuleLoader {
    type Error = FileModuleError;

    fn load(&self, path: &str) -> Result<String, Self::Error> {
        let relative = Path::new(path);
        if relative.as_os_str().is_empty()
            || !relative
                .components()
                .all(|component| matches!(component, Component::Normal(_)))
        {
            return Err(FileModuleError::invalid_path(path));
        }

        let target = fs::canonicalize(self.root.join(relative))
            .map_err(|source| FileModuleError::io(path, source))?;
        if !target.starts_with(&self.root) {
            return Err(FileModuleError::outside_root(path));
        }
        fs::read_to_string(target).map_err(|source| FileModuleError::io(path, source))
    }
}

/// A filesystem module loading failure preserving the requested relative path.
#[derive(Debug)]
pub struct FileModuleError {
    path: String,
    kind: FileModuleErrorKind,
}

#[derive(Debug)]
enum FileModuleErrorKind {
    InvalidPath,
    OutsideRoot,
    Io(io::Error),
}

impl FileModuleError {
    fn invalid_path(path: &str) -> Self {
        Self {
            path: path.to_owned(),
            kind: FileModuleErrorKind::InvalidPath,
        }
    }

    fn outside_root(path: &str) -> Self {
        Self {
            path: path.to_owned(),
            kind: FileModuleErrorKind::OutsideRoot,
        }
    }

    fn io(path: &str, source: io::Error) -> Self {
        Self {
            path: path.to_owned(),
            kind: FileModuleErrorKind::Io(source),
        }
    }

    /// Returns the requested module path.
    pub fn path(&self) -> &str {
        &self.path
    }
}

impl fmt::Display for FileModuleError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            FileModuleErrorKind::InvalidPath => {
                write!(
                    formatter,
                    "module path `{}` is not a safe relative path",
                    self.path
                )
            }
            FileModuleErrorKind::OutsideRoot => {
                write!(
                    formatter,
                    "module path `{}` resolves outside the project root",
                    self.path
                )
            }
            FileModuleErrorKind::Io(source) => {
                write!(formatter, "{source}")
            }
        }
    }
}

impl Error for FileModuleError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match &self.kind {
            FileModuleErrorKind::Io(source) => Some(source),
            FileModuleErrorKind::InvalidPath | FileModuleErrorKind::OutsideRoot => None,
        }
    }
}

/// In-memory module store keyed by normalized relative POSIX paths (for embedding and tests).
#[derive(Clone, Debug, Default)]
pub struct InMemoryModuleLoader {
    files: IndexMap<String, String>,
}

impl InMemoryModuleLoader {
    /// Creates an empty in-memory module loader.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers one module source by relative path.
    pub fn insert(&mut self, path: impl Into<String>, source: impl Into<String>) -> &mut Self {
        let normalized = path.into().replace('\\', "/");
        self.files.insert(normalized, source.into());
        self
    }

    /// Builder-style helper to insert one module source.
    pub fn with_file(mut self, path: impl Into<String>, source: impl Into<String>) -> Self {
        self.insert(path, source);
        self
    }
}

impl ModuleLoader for InMemoryModuleLoader {
    type Error = String;

    fn load(&self, path: &str) -> Result<String, Self::Error> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| format!("module `{path}` was not found in memory"))
    }
}

pub(crate) struct MissingModuleLoader;

impl ModuleLoader for MissingModuleLoader {
    type Error = &'static str;

    fn load(&self, _path: &str) -> Result<String, Self::Error> {
        Err("no module loader was supplied")
    }
}

/// Stable identifier of one loaded module in a [`ModuleGraph`]. `ModuleId::ROOT` (`0`) is always
/// the compilation entry file.
#[derive(Clone, Copy, Debug, Eq, Hash, Ord, PartialEq, PartialOrd)]
pub(crate) struct ModuleId(u32);

impl ModuleId {
    pub(crate) const ROOT: Self = Self(0);

    pub(crate) const fn from_index(index: usize) -> Self {
        Self(index as u32)
    }

    pub(crate) const fn index(self) -> usize {
        self.0 as usize
    }

    pub(crate) const fn raw(self) -> u32 {
        self.0
    }
}

pub(crate) struct LoadedModule {
    path: String,
    parse: Parse,
    imports: IndexMap<String, ModuleId>,
    import_spans: IndexMap<String, SourceSpan>,
    includes: IndexMap<SourceSpan, ModuleId>,
    bib_sources: Vec<(String, SourceSpan)>,
    is_imported: bool,
    first_includer: Option<ModuleId>,
}

impl LoadedModule {
    pub(crate) fn path(&self) -> &str {
        &self.path
    }

    pub(crate) fn parse(&self) -> &Parse {
        &self.parse
    }

    pub(crate) fn imports(&self) -> &IndexMap<String, ModuleId> {
        &self.imports
    }

    pub(crate) fn import_target(&self, alias: &str) -> Option<ModuleId> {
        self.imports.get(alias).copied()
    }

    pub(crate) fn import_span(&self, alias: &str) -> Option<SourceSpan> {
        self.import_spans.get(alias).copied()
    }

    pub(crate) fn include_target(&self, span: SourceSpan) -> Option<ModuleId> {
        let local_span = span.with_file_id(0);
        self.includes.get(&local_span).copied()
    }

    pub(crate) fn bib_sources(&self) -> &[(String, SourceSpan)] {
        &self.bib_sources
    }

    pub(crate) const fn is_imported(&self) -> bool {
        self.is_imported
    }

    pub(crate) const fn first_includer(&self) -> Option<ModuleId> {
        self.first_includer
    }
}

/// Resolved static DAG of entry, `import`ed, and `@include`d modules.
pub(crate) struct ModuleGraph {
    modules: Vec<LoadedModule>,
    bib_files: IndexMap<String, String>,
    import_order: Vec<ModuleId>,
    evaluation_order: Vec<ModuleId>,
}

struct GraphBuilder<'a, L: ?Sized> {
    loader: &'a L,
    modules: Vec<Option<LoadedModule>>,
    bib_files: IndexMap<String, String>,
    imported_flags: Vec<bool>,
    first_includers: Vec<Option<ModuleId>>,
    by_path: IndexMap<String, ModuleId>,
    active_stack: Vec<(ModuleId, String)>,
    diagnostics: Vec<Diagnostic>,
}

impl ModuleGraph {
    pub(crate) fn load<L>(
        entry_source: &str,
        entry_path: Option<&str>,
        loader: &L,
    ) -> Result<Self, Vec<Diagnostic>>
    where
        L: ModuleLoader + ?Sized,
    {
        if SourceFile::new(entry_source).is_none() {
            return Err(vec![Diagnostic::source_too_large()]);
        }
        let root_path = entry_path.unwrap_or("").replace('\\', "/");
        let root_parse = Parse::new(entry_source);
        if !root_parse.diagnostics().is_empty() {
            return Err(root_parse.into_diagnostics());
        }

        let mut builder = GraphBuilder {
            loader,
            modules: vec![None],
            bib_files: IndexMap::new(),
            imported_flags: vec![false],
            first_includers: vec![None],
            by_path: IndexMap::new(),
            active_stack: Vec::new(),
            diagnostics: Vec::new(),
        };
        if !root_path.is_empty() {
            builder.by_path.insert(root_path.clone(), ModuleId::ROOT);
        }
        builder.active_stack.push((
            ModuleId::ROOT,
            if root_path.is_empty() {
                "<entry>".to_owned()
            } else {
                root_path.clone()
            },
        ));
        builder.populate_module(ModuleId::ROOT, root_path, root_parse, 0);
        builder.active_stack.pop();

        if !builder.diagnostics.is_empty() {
            return Err(builder.diagnostics);
        }

        let modules: Vec<LoadedModule> = builder
            .modules
            .into_iter()
            .enumerate()
            .map(|(index, module)| {
                let mut module = module.expect("loaded module slot must be populated");
                module.is_imported = builder.imported_flags[index];
                module.first_includer = builder.first_includers[index];
                module
            })
            .collect();

        let mut graph = Self {
            modules,
            bib_files: builder.bib_files,
            import_order: Vec::new(),
            evaluation_order: Vec::new(),
        };
        graph.compute_import_order();
        Ok(graph)
    }

    pub(crate) fn bib_file(&self, path: &str) -> Option<&str> {
        self.bib_files.get(path).map(String::as_str)
    }

    pub(crate) fn module_count(&self) -> usize {
        self.modules.len()
    }

    pub(crate) fn bib_file_count(&self) -> usize {
        self.bib_files.len()
    }

    pub(crate) fn root(&self) -> &LoadedModule {
        &self.modules[ModuleId::ROOT.index()]
    }

    pub(crate) fn module(&self, id: ModuleId) -> &LoadedModule {
        &self.modules[id.index()]
    }

    /// Deterministic compilation order for all modules in the graph: imported dependencies first
    /// (post-order), then `ModuleId::ROOT`, then any `@include`-only modules in load order.
    pub(crate) fn evaluation_order(&self) -> &[ModuleId] {
        &self.evaluation_order
    }

    /// Returns the static lexical module lookup chain for `id`: imported modules and `ROOT` are
    /// self-contained (`[id]`); `@include`-only modules fall back through their enclosing includer
    /// chain so pure-markup chapters inherit parent imports and bindings.
    pub(crate) fn static_scope(&self, id: ModuleId) -> Vec<ModuleId> {
        let mut chain = vec![id];
        if id == ModuleId::ROOT || self.module(id).is_imported() {
            return chain;
        }
        let mut current = id;
        while let Some(parent) = self.module(current).first_includer() {
            if chain.contains(&parent) || chain.len() > MAX_MODULE_DEPTH {
                break;
            }
            chain.push(parent);
            if parent == ModuleId::ROOT || self.module(parent).is_imported() {
                break;
            }
            current = parent;
        }
        chain
    }

    /// Resolves an import alias along a module lookup chain (checking local module first).
    pub(crate) fn resolve_alias_in_scope(
        &self,
        scope: &[ModuleId],
        alias: &str,
    ) -> Option<ModuleId> {
        scope
            .iter()
            .find_map(|&module_id| self.module(module_id).import_target(alias))
    }

    /// Returns whether `importer` transitively depends on `dependency` (with `ROOT` dominating
    /// every other loaded module in the graph).
    pub(crate) fn depends_on(&self, importer: ModuleId, dependency: ModuleId) -> bool {
        if importer == dependency {
            return false;
        }
        if importer == ModuleId::ROOT {
            return true;
        }
        let mut visited = vec![false; self.modules.len()];
        let mut stack = vec![importer];
        visited[importer.index()] = true;
        while let Some(current) = stack.pop() {
            let module = &self.modules[current.index()];
            for &next in module.imports.values().chain(module.includes.values()) {
                if next == dependency {
                    return true;
                }
                if !visited[next.index()] {
                    visited[next.index()] = true;
                    stack.push(next);
                }
            }
        }
        false
    }

    /// Stamps `module`'s file id onto any newly appended diagnostics that still point at root (`0`).
    pub(crate) fn stamp_diagnostics(
        diagnostics: &mut [Diagnostic],
        start_index: usize,
        module: ModuleId,
    ) {
        if module == ModuleId::ROOT {
            return;
        }
        for diagnostic in &mut diagnostics[start_index..] {
            diagnostic.set_file_id_if_root(module.raw());
        }
    }

    /// Stamps originating module paths on diagnostics whose `primary_span().file_id()` refers to a
    /// non-root module.
    pub(crate) fn attach_file_names(&self, diagnostics: &mut [Diagnostic]) {
        for diagnostic in diagnostics {
            let file_id = diagnostic.primary_span().file_id() as usize;
            if file_id > 0
                && let Some(module) = self.modules.get(file_id)
                && !module.path.is_empty()
            {
                diagnostic.set_file_if_missing(&module.path);
            }
        }
    }

    /// Resolves `requested` relative to `declaring_file`'s directory and returns a normalized
    /// POSIX relative path without leading `./` or `..` segments.
    pub(crate) fn resolve_relative_path(
        declaring_file: &str,
        requested: &str,
    ) -> Result<String, String> {
        let trimmed = requested.trim();
        if trimmed.is_empty() {
            return Err("path must not be empty".to_owned());
        }
        let normalized_req = trimmed.replace('\\', "/");
        if normalized_req.starts_with('/')
            || normalized_req
                .as_bytes()
                .get(1)
                .is_some_and(|byte| *byte == b':')
        {
            return Err("absolute paths are not allowed".to_owned());
        }

        let mut segments: Vec<&str> = Vec::new();
        let base_dir = declaring_file.rsplit_once('/').map_or("", |(dir, _)| dir);
        for seg in base_dir.split('/') {
            if !seg.is_empty() && seg != "." {
                segments.push(seg);
            }
        }
        for seg in normalized_req.split('/') {
            match seg {
                "" | "." => {}
                ".." => {
                    if segments.pop().is_none() {
                        return Err("path escapes project root".to_owned());
                    }
                }
                normal => segments.push(normal),
            }
        }
        if segments.is_empty() {
            return Err("path resolves to empty module key".to_owned());
        }
        Ok(segments.join("/"))
    }

    pub(crate) fn is_reserved_alias(alias: &str) -> bool {
        matches!(
            alias,
            "word"
                | "styles"
                | "numbering"
                | "data_stores"
                | "presets"
                | "params"
                | "theme"
                | "settings"
                | "metadata"
                | "sdt"
                | "none"
                | "true"
                | "false"
        )
    }

    pub(crate) fn unquote_string_literal(raw: &str) -> Option<String> {
        let inner = raw.strip_prefix('"')?.strip_suffix('"')?;
        let mut out = String::with_capacity(inner.len());
        let mut chars = inner.chars();
        while let Some(ch) = chars.next() {
            if ch == '\\' {
                match chars.next()? {
                    'n' => out.push('\n'),
                    'r' => out.push('\r'),
                    't' => out.push('\t'),
                    '"' => out.push('"'),
                    '\\' => out.push('\\'),
                    other => out.push(other),
                }
            } else {
                out.push(ch);
            }
        }
        Some(out)
    }

    fn compute_import_order(&mut self) {
        let mut visited = vec![false; self.modules.len()];
        visited[ModuleId::ROOT.index()] = true;
        let mut order = Vec::new();
        for &dep in self.modules[ModuleId::ROOT.index()].imports.values() {
            self.visit_imports(dep, &mut visited, &mut order);
        }
        // Also collect any imports declared inside `@include`d chapters so their styles/presets/
        // singletons participate in document-wide lowering deterministically before ROOT.
        let mut include_visited = vec![false; self.modules.len()];
        self.visit_included_imports(
            ModuleId::ROOT,
            &mut include_visited,
            &mut visited,
            &mut order,
        );
        order.push(ModuleId::ROOT);
        let mut eval_order = order.clone();
        for (index, &was_visited) in visited.iter().enumerate() {
            if !was_visited {
                eval_order.push(ModuleId::from_index(index));
            }
        }
        self.import_order = order;
        self.evaluation_order = eval_order;
    }

    fn visit_imports(&self, id: ModuleId, visited: &mut [bool], order: &mut Vec<ModuleId>) {
        if visited[id.index()] {
            return;
        }
        visited[id.index()] = true;
        let module = &self.modules[id.index()];
        for &dep in module.imports.values() {
            self.visit_imports(dep, visited, order);
        }
        order.push(id);
    }

    fn visit_included_imports(
        &self,
        id: ModuleId,
        inc_visited: &mut [bool],
        imp_visited: &mut [bool],
        order: &mut Vec<ModuleId>,
    ) {
        if inc_visited[id.index()] {
            return;
        }
        inc_visited[id.index()] = true;
        let module = &self.modules[id.index()];
        for &target in module.includes.values() {
            let included = &self.modules[target.index()];
            for &dep in included.imports.values() {
                self.visit_imports(dep, imp_visited, order);
            }
            self.visit_included_imports(target, inc_visited, imp_visited, order);
        }
    }
}

impl<L: ModuleLoader + ?Sized> GraphBuilder<'_, L> {
    fn populate_module(&mut self, id: ModuleId, path: String, parse: Parse, depth: usize) {
        let mut imports = IndexMap::new();
        let mut import_spans = IndexMap::new();
        let mut includes = IndexMap::new();

        for import_decl in parse.imports() {
            let origin = import_decl.origin().with_file_id(id.raw());
            let Some(path_token) = import_decl.path_token() else {
                continue;
            };
            let Some(alias_token) = import_decl.alias_token() else {
                continue;
            };
            let alias = alias_token.text().to_owned();
            let alias_span =
                SourceSpan::from_range(alias_token.text_range()).with_file_id(id.raw());
            if ModuleGraph::is_reserved_alias(&alias) {
                self.push_diag(
                    id,
                    &path,
                    Diagnostic::invalid_import_alias(&alias, alias_span),
                );
                continue;
            }
            if imports.contains_key(&alias) {
                self.push_diag(
                    id,
                    &path,
                    Diagnostic::duplicate_import_alias(&alias, alias_span),
                );
                continue;
            }
            let Some(raw_path) = ModuleGraph::unquote_string_literal(path_token.text()) else {
                self.push_diag(
                    id,
                    &path,
                    Diagnostic::module_load_failed(
                        path_token.text(),
                        "invalid string literal",
                        SourceSpan::from_range(path_token.text_range()).with_file_id(id.raw()),
                    ),
                );
                continue;
            };
            let path_span = SourceSpan::from_range(path_token.text_range()).with_file_id(id.raw());
            if let Some(target_id) =
                self.load_dependency(id, &path, &raw_path, path_span, depth, true)
            {
                imports.insert(alias.clone(), target_id);
                import_spans.insert(alias, origin);
            }
        }

        // Resolve all `@include` directives anywhere inside this module's CST in source order.
        for node in parse.syntax().descendants() {
            let Some(include) = syntax::IncludeDirective::cast(node) else {
                continue;
            };
            let args: Vec<_> = include.call_arguments().collect();
            if args.len() > 1 {
                self.push_diag(
                    id,
                    &path,
                    Diagnostic::invalid_include_argument(
                        "a single string path literal",
                        include.origin().with_file_id(id.raw()),
                    ),
                );
                continue;
            }
            let Some(path_token) = include.path_token() else {
                self.push_diag(
                    id,
                    &path,
                    Diagnostic::invalid_include_argument(
                        "a string path literal",
                        include.origin().with_file_id(id.raw()),
                    ),
                );
                continue;
            };
            let Some(raw_path) = ModuleGraph::unquote_string_literal(path_token.text()) else {
                self.push_diag(
                    id,
                    &path,
                    Diagnostic::invalid_include_argument(
                        "a valid string path literal",
                        SourceSpan::from_range(path_token.text_range()).with_file_id(id.raw()),
                    ),
                );
                continue;
            };
            let path_span = SourceSpan::from_range(path_token.text_range()).with_file_id(id.raw());
            if let Some(target_id) =
                self.load_dependency(id, &path, &raw_path, path_span, depth, false)
            {
                includes.insert(include.origin(), target_id);
            }
        }

        // Load declared bibliography source files (`.bib` / CSL-JSON) relative to this module.
        let mut bib_sources = Vec::new();
        for bib_decl in parse.bibliographies() {
            if let Some(path_token) = bib_decl.path_token() {
                self.load_bib_path_token(id, &path, &path_token, &mut bib_sources);
                continue;
            }
            for prop in bib_decl.properties() {
                let Some(name) = prop.name() else {
                    continue;
                };
                let Some(value) = prop.value() else {
                    continue;
                };
                match name.text() {
                    "source" => {
                        if let Some(token) = value
                            .scalar_token()
                            .filter(|t| t.kind() == syntax::SyntaxKind::StringLiteral)
                        {
                            self.load_bib_path_token(id, &path, &token, &mut bib_sources);
                        }
                    }
                    "sources" => {
                        if let Some(token) = value
                            .scalar_token()
                            .filter(|t| t.kind() == syntax::SyntaxKind::StringLiteral)
                        {
                            self.load_bib_path_token(id, &path, &token, &mut bib_sources);
                        } else if let Some(list) = value.list() {
                            for item in list.items() {
                                if let Some(token) = item
                                    .scalar_token()
                                    .filter(|t| t.kind() == syntax::SyntaxKind::StringLiteral)
                                {
                                    self.load_bib_path_token(id, &path, &token, &mut bib_sources);
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
        }

        self.modules[id.index()] = Some(LoadedModule {
            path,
            parse,
            imports,
            import_spans,
            includes,
            bib_sources,
            is_imported: false,
            first_includer: None,
        });
    }

    fn load_bib_path_token(
        &mut self,
        parent_id: ModuleId,
        parent_path: &str,
        token: &syntax::SyntaxToken,
        bib_sources: &mut Vec<(String, SourceSpan)>,
    ) {
        let span = SourceSpan::from_range(token.text_range()).with_file_id(parent_id.raw());
        let Some(raw_path) = ModuleGraph::unquote_string_literal(token.text()) else {
            self.push_diag(
                parent_id,
                parent_path,
                Diagnostic::bibliography_load_failed(token.text(), "invalid string literal", span),
            );
            return;
        };
        let normalized = match ModuleGraph::resolve_relative_path(parent_path, &raw_path) {
            Ok(path) => path,
            Err(detail) => {
                self.push_diag(
                    parent_id,
                    parent_path,
                    Diagnostic::bibliography_load_failed(&raw_path, &detail, span),
                );
                return;
            }
        };
        if !self.bib_files.contains_key(&normalized) {
            match self.loader.load(&normalized) {
                Ok(content) => {
                    self.bib_files.insert(normalized.clone(), content);
                }
                Err(error) => {
                    self.push_diag(
                        parent_id,
                        parent_path,
                        Diagnostic::bibliography_load_failed(&raw_path, &error.to_string(), span),
                    );
                    return;
                }
            }
        }
        bib_sources.push((normalized, span));
    }

    fn load_dependency(
        &mut self,
        parent_id: ModuleId,
        parent_path: &str,
        raw_path: &str,
        span: SourceSpan,
        depth: usize,
        is_import: bool,
    ) -> Option<ModuleId> {
        let normalized = match ModuleGraph::resolve_relative_path(parent_path, raw_path) {
            Ok(path) => path,
            Err(detail) => {
                self.push_diag(
                    parent_id,
                    parent_path,
                    Diagnostic::module_load_failed(raw_path, &detail, span),
                );
                return None;
            }
        };

        // Check active recursion stack for circular dependencies first.
        if let Some(cycle_pos) = self
            .active_stack
            .iter()
            .position(|(_, active_path)| *active_path == normalized)
        {
            let mut chain: Vec<&str> = self.active_stack[cycle_pos..]
                .iter()
                .map(|(_, path)| path.as_str())
                .collect();
            chain.push(normalized.as_str());
            self.push_diag(
                parent_id,
                parent_path,
                Diagnostic::module_cycle(&chain.join(" -> "), span),
            );
            return None;
        }

        if depth + 1 > MAX_MODULE_DEPTH {
            self.push_diag(
                parent_id,
                parent_path,
                Diagnostic::module_depth_exceeded(MAX_MODULE_DEPTH, span),
            );
            return None;
        }

        if let Some(&existing) = self.by_path.get(&normalized) {
            if is_import {
                self.imported_flags[existing.index()] = true;
            } else {
                self.first_includers[existing.index()].get_or_insert(parent_id);
            }
            return Some(existing);
        }

        if self.modules.len() >= MAX_MODULES {
            self.push_diag(
                parent_id,
                parent_path,
                Diagnostic::module_budget_exceeded(MAX_MODULES, span),
            );
            return None;
        }

        let loaded_source = match self.loader.load(&normalized) {
            Ok(source) => source,
            Err(error) => {
                self.push_diag(
                    parent_id,
                    parent_path,
                    Diagnostic::module_load_failed(&normalized, &error.to_string(), span),
                );
                return None;
            }
        };

        if SourceFile::new(&loaded_source).is_none() {
            self.push_diag(
                parent_id,
                parent_path,
                Diagnostic::source_too_large().with_file(normalized),
            );
            return None;
        }

        let target_id = ModuleId::from_index(self.modules.len());
        self.modules.push(None);
        self.imported_flags.push(is_import);
        self.first_includers.push((!is_import).then_some(parent_id));
        self.by_path.insert(normalized.clone(), target_id);

        let target_parse = Parse::new(&loaded_source);
        if !target_parse.diagnostics().is_empty() {
            for diag in target_parse.diagnostics() {
                let mut cloned = diag.clone().with_file(normalized.clone());
                let _ = cloned.primary_span();
                // Keep exact byte range within the child module.
                cloned = Diagnostic::make(
                    diag.code(),
                    diag.message().to_owned(),
                    diag.primary_span().with_file_id(target_id.raw()),
                )
                .with_file(normalized.clone());
                self.diagnostics.push(cloned);
            }
            self.modules[target_id.index()] = Some(LoadedModule {
                path: normalized,
                parse: target_parse,
                imports: IndexMap::new(),
                import_spans: IndexMap::new(),
                includes: IndexMap::new(),
                bib_sources: Vec::new(),
                is_imported: is_import,
                first_includer: (!is_import).then_some(parent_id),
            });
            return Some(target_id);
        }

        self.active_stack.push((target_id, normalized.clone()));
        self.populate_module(target_id, normalized, target_parse, depth + 1);
        self.active_stack.pop();
        Some(target_id)
    }

    fn push_diag(&mut self, module_id: ModuleId, module_path: &str, mut diagnostic: Diagnostic) {
        if module_id != ModuleId::ROOT && !module_path.is_empty() {
            diagnostic.set_file_if_missing(module_path);
        }
        self.diagnostics.push(diagnostic);
    }
}
