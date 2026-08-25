use std::error::Error;
use std::fmt;
use std::fs;
use std::io;
use std::path::{Component, Path, PathBuf};

/// Supplies immutable asset bytes referenced by DSL source.
///
/// The compiler treats keys as opaque. Implementations own path validation, authorization,
/// caching, and external I/O policy.
pub trait AssetStore {
    /// The error returned when an asset cannot be loaded.
    type Error: fmt::Display;

    /// Loads one asset by its source key.
    fn load(&self, key: &str) -> Result<Vec<u8>, Self::Error>;
}

/// Loads assets beneath one canonical filesystem root.
#[derive(Clone, Debug)]
pub struct FileSystemAssetStore {
    root: PathBuf,
}

impl FileSystemAssetStore {
    /// Creates a store rooted at an existing directory.
    ///
    /// # Errors
    ///
    /// Returns an I/O error when `root` cannot be canonicalized or is not a directory.
    pub fn new(root: impl AsRef<Path>) -> io::Result<Self> {
        let root = fs::canonicalize(root)?;
        if !root.is_dir() {
            return Err(io::Error::new(
                io::ErrorKind::NotADirectory,
                "asset root is not a directory",
            ));
        }
        Ok(Self { root })
    }

    /// Returns the canonical asset root.
    pub fn root(&self) -> &Path {
        &self.root
    }
}

impl AssetStore for FileSystemAssetStore {
    type Error = FileAssetError;

    fn load(&self, key: &str) -> Result<Vec<u8>, Self::Error> {
        let relative = Path::new(key);
        if relative.as_os_str().is_empty()
            || !relative
                .components()
                .all(|component| matches!(component, Component::Normal(_)))
        {
            return Err(FileAssetError::invalid_key(key));
        }

        let target = fs::canonicalize(self.root.join(relative))
            .map_err(|source| FileAssetError::io(key, source))?;
        if !target.starts_with(&self.root) {
            return Err(FileAssetError::outside_root(key));
        }
        fs::read(target).map_err(|source| FileAssetError::io(key, source))
    }
}

/// A filesystem asset loading failure with its requested key preserved.
#[derive(Debug)]
pub struct FileAssetError {
    key: String,
    kind: FileAssetErrorKind,
}

#[derive(Debug)]
enum FileAssetErrorKind {
    InvalidKey,
    OutsideRoot,
    Io(io::Error),
}

impl FileAssetError {
    fn invalid_key(key: &str) -> Self {
        Self {
            key: key.to_owned(),
            kind: FileAssetErrorKind::InvalidKey,
        }
    }

    fn outside_root(key: &str) -> Self {
        Self {
            key: key.to_owned(),
            kind: FileAssetErrorKind::OutsideRoot,
        }
    }

    fn io(key: &str, source: io::Error) -> Self {
        Self {
            key: key.to_owned(),
            kind: FileAssetErrorKind::Io(source),
        }
    }

    /// Returns the requested asset key.
    pub fn key(&self) -> &str {
        &self.key
    }
}

impl fmt::Display for FileAssetError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.kind {
            FileAssetErrorKind::InvalidKey => {
                write!(
                    formatter,
                    "asset key `{}` is not a safe relative path",
                    self.key
                )
            }
            FileAssetErrorKind::OutsideRoot => {
                write!(
                    formatter,
                    "asset key `{}` resolves outside the asset root",
                    self.key
                )
            }
            FileAssetErrorKind::Io(source) => {
                write!(formatter, "failed to load asset `{}`: {source}", self.key)
            }
        }
    }
}

impl Error for FileAssetError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        match &self.kind {
            FileAssetErrorKind::Io(source) => Some(source),
            FileAssetErrorKind::InvalidKey | FileAssetErrorKind::OutsideRoot => None,
        }
    }
}
