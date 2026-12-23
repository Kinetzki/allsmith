//! The project folder on disk: where things are and how errors name them.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use crate::StoreError;

pub struct ProjectFolder {
    root: PathBuf,
}

impl ProjectFolder {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        let io_error = |source| StoreError::Io { path: path.display().to_string(), source };
        let root = fs::canonicalize(path).map_err(io_error)?;
        if !fs::metadata(&root).map_err(io_error)?.is_dir() {
            return Err(io_error(io::ErrorKind::NotADirectory.into()));
        }
        Ok(Self { root })
    }

    /// Free of links, and on Windows in the `\\?\` form that takes every name literally.
    pub fn root(&self) -> &Path {
        &self.root
    }

    pub fn name(&self) -> String {
        match self.root.file_name() {
            Some(name) => name.to_string_lossy().into_owned(),
            None => "Project".to_owned(),
        }
    }

    pub fn path(&self, relative: &str) -> PathBuf {
        self.root.join(relative)
    }

    pub fn label(&self, path: &Path) -> String {
        match path.strip_prefix(&self.root) {
            Ok(relative) => {
                relative.components().map(|part| part.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
            }
            Err(_) => without_verbatim(path).display().to_string(),
        }
    }

    pub fn io_error(&self, path: &Path, source: io::Error) -> StoreError {
        StoreError::Io { path: self.label(path), source }
    }

    /// Refuses links, because following one would read or change files outside the project.
    pub fn has_folder(&self, relative: &str) -> Result<bool, StoreError> {
        self.has_entry(relative, "it is not a plain folder", fs::FileType::is_dir)
    }

    /// Refuses links, like `has_folder`.
    pub fn has_file(&self, relative: &str) -> Result<bool, StoreError> {
        self.has_entry(relative, "it is not a plain file", fs::FileType::is_file)
    }

    pub fn ensure_folder(&self, relative: &str) -> Result<PathBuf, StoreError> {
        let path = self.path(relative);
        if !self.has_folder(relative)? {
            fs::create_dir_all(&path).map_err(|source| self.io_error(&path, source))?;
        }
        Ok(path)
    }

    fn has_entry(
        &self,
        relative: &str,
        otherwise: &str,
        is_expected: fn(&fs::FileType) -> bool,
    ) -> Result<bool, StoreError> {
        let path = self.path(relative);
        match fs::symlink_metadata(&path) {
            Ok(metadata) if is_expected(&metadata.file_type()) => Ok(true),
            Ok(_) => Err(StoreError::Corrupt { path: relative.to_owned(), reason: otherwise.to_owned() }),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(source) => Err(self.io_error(&path, source)),
        }
    }
}

/// Drops the `\\?\` prefix when the path means the same without it. Few other programs accept that form.
pub fn without_verbatim(path: &Path) -> PathBuf {
    let plain = path.to_str().and_then(|text| match text.strip_prefix(r"\\?\UNC\") {
        Some(share) => Some(format!(r"\\{share}")),
        None => text.strip_prefix(r"\\?\").map(str::to_owned),
    });
    match plain.map(PathBuf::from) {
        Some(plain) if std::path::absolute(&plain).is_ok_and(|absolute| absolute.as_os_str() == plain.as_os_str()) => {
            plain
        }
        _ => path.to_owned(),
    }
}
