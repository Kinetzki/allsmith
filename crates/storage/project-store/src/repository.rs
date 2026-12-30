//! What the rest of the app can ask of an open project folder.

use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use crate::StoreError;

/// Relative path with forward slashes to file content.
pub type ProjectFiles = BTreeMap<String, String>;

/// The files of an exported folder: relative path with forward slashes to content.
pub type FolderFiles = BTreeMap<String, Vec<u8>>;

/// Whether an export may leave the project folder. Agent-supplied paths never may.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportScope {
    ProjectOnly,
    Anywhere,
}

/// Where an imported file went.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredImport {
    /// Made from the content.
    pub name: String,
    /// False when the same content was stored before.
    pub is_new: bool,
}

/// The folder of a file that another program made. What that file names is read here, and nothing outside.
pub trait SourceFolder: Send + Sync {
    /// `None` when there is no such file, or when the path leads out of the folder.
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, StoreError>;
    /// For a file that others can do without. So it says why it cannot be read, also when it has more bytes than this.
    fn read_at_most(&self, path: &str, bytes: u64) -> Result<Vec<u8>, StoreError>;
}

/// One open project folder. Holds the write lock until dropped.
pub trait ProjectRepository: Send + Sync {
    /// The folder's own name, used to name new projects.
    fn folder_name(&self) -> String;
    /// Whether a power loss during a save can damage files, because the drive uses FAT32 or exFAT.
    fn is_drive_fragile(&self) -> bool;
    /// `None` when the folder holds no project yet.
    fn load(&self) -> Result<Option<ProjectFiles>, StoreError>;
    /// What `load` would return now. Later saves still compare with what was loaded last.
    fn peek(&self) -> Result<Option<ProjectFiles>, StoreError>;
    /// Replaces the whole project. Afterwards the disk holds either all old or all new files,
    /// and the journal is empty.
    fn save(&self, files: &ProjectFiles) -> Result<(), StoreError>;

    /// Durably records one step of unsaved work, made on the files that were loaded or saved last.
    ///
    /// Fails once with `Corrupt` when the entries before it are gone. The next entry then starts a new journal,
    /// so it has to hold all the unsaved work.
    fn append_journal(&self, entry: &str) -> Result<(), StoreError>;
    /// Whether the journal should be started again, because it takes up much more than the work in it.
    fn is_journal_large(&self) -> bool;
    /// Durably replaces all entries with this one, which has to hold all the unsaved work.
    ///
    /// After a failure or a crash there are either the old entries or this one.
    fn restart_journal(&self, entry: &str) -> Result<(), StoreError>;
    /// Entries in order. A torn last entry is dropped.
    ///
    /// Fails with `ExternalChange`, and keeps the entries, when they were made on other files than the ones
    /// loaded last. They come back once those files are put back and loaded again.
    fn read_journal(&self) -> Result<Vec<String>, StoreError>;
    /// Like `read_journal`, whatever files the entries were made on. Later entries follow them.
    fn read_journal_over_changes(&self) -> Result<Vec<String>, StoreError>;
    fn clear_journal(&self) -> Result<(), StoreError>;

    fn store_import(&self, bytes: &[u8]) -> Result<StoredImport, StoreError>;
    fn read_import(&self, name: &str) -> Result<Vec<u8>, StoreError>;
    /// Takes back a stored import that no document uses.
    fn remove_import(&self, name: &str) -> Result<(), StoreError>;
    /// What was kept under this name, if it is still there. It is no part of the project and can be gone at any time.
    fn read_prepared_shape(&self, name: &str) -> Option<Vec<u8>>;
    /// Keeps a 3D shape in a form that loads faster. The oldest ones go when all of them become too large. Failing only
    /// costs time later, so it is logged and nothing else.
    fn keep_prepared_shape(&self, name: &str, form: &[u8]);

    /// Reads a file the caller wants to import. Relative paths start at the project folder.
    fn read_external(&self, path: &Path, scope: ExportScope) -> Result<Vec<u8>, StoreError>;
    /// The folder of a file the caller wants to open together with others that it names.
    fn open_folder_of(&self, path: &Path, scope: ExportScope) -> Result<Box<dyn SourceFolder>, StoreError>;

    /// Returns the final path. Relative paths start at the project folder.
    fn write_export(
        &self,
        path: &Path,
        bytes: &[u8],
        overwrite: bool,
        scope: ExportScope,
    ) -> Result<PathBuf, StoreError>;
    /// Fails as `write_export_folder` would because of what is there already, and changes nothing.
    fn check_export_folder(&self, path: &Path, overwrite: bool, scope: ExportScope) -> Result<(), StoreError>;
    /// Like `write_export`, for a whole folder: all of its files arrive or none.
    ///
    /// Fails with `ForeignFiles` when something else has written into the folder that is to be replaced.
    fn write_export_folder(
        &self,
        path: &Path,
        files: &FolderFiles,
        overwrite: bool,
        scope: ExportScope,
    ) -> Result<PathBuf, StoreError>;
}
