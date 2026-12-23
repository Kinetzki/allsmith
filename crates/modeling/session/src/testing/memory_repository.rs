//! A project folder that exists only in memory.

use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use allsmith_project_store::{ExportScope, ProjectFiles, ProjectRepository, StoreError, StoredImport};

/// Can be shared by several sessions, one after the other, to act out closing and reopening.
#[derive(Default)]
pub struct MemoryRepository(Mutex<Contents>);

#[derive(Default)]
struct Contents {
    files: Option<ProjectFiles>,
    journal: Vec<String>,
    is_journal_damaged: bool,
    is_journal_lost: bool,
    is_journal_blocked: bool,
    changed_outside: Vec<String>,
    is_drive_fragile: bool,
    imports: BTreeMap<String, Vec<u8>>,
    external: BTreeMap<PathBuf, Vec<u8>>,
    exports: BTreeMap<PathBuf, Vec<u8>>,
    fail_saves: bool,
    fail_journal: bool,
    saves: usize,
}

impl MemoryRepository {
    pub fn new() -> Self {
        Self::default()
    }

    /// Makes every save and export fail while `fail` is true.
    pub fn fail_saves(&self, fail: bool) {
        self.contents().fail_saves = fail;
    }

    /// Makes nothing more fit into the journal while `fail` is true.
    pub fn fail_journal(&self, fail: bool) {
        self.contents().fail_journal = fail;
    }

    /// Makes every access to the journal fail, as while another program holds it open.
    pub fn block_journal(&self, blocked: bool) {
        self.contents().is_journal_blocked = blocked;
    }

    /// The journal is gone. Like the real one, the repository says so once and then starts anew.
    pub fn lose_journal(&self) {
        let mut contents = self.contents();
        contents.journal.clear();
        contents.is_journal_lost = true;
    }

    /// Replaces one file of the saved project.
    pub fn write_outside(&self, file: &str, content: &str) {
        if let Some(files) = &mut self.contents().files {
            files.insert(file.to_owned(), content.to_owned());
        }
    }

    /// Acts as if another program had written `file` after the last journal entry.
    pub fn change_outside(&self, file: &str) {
        self.contents().changed_outside.push(file.to_owned());
    }

    /// Moves the project to a drive with FAT32.
    pub fn put_on_fragile_drive(&self) {
        self.contents().is_drive_fragile = true;
    }

    /// Makes the journal unreadable until it is cleared.
    pub fn damage_journal(&self) {
        self.contents().is_journal_damaged = true;
    }

    /// What the last save wrote.
    pub fn files(&self) -> Option<ProjectFiles> {
        self.contents().files.clone()
    }

    pub fn saves(&self) -> usize {
        self.contents().saves
    }

    pub fn journal(&self) -> Vec<String> {
        self.contents().journal.clone()
    }

    /// The names of the stored imports.
    pub fn imports(&self) -> Vec<String> {
        self.contents().imports.keys().cloned().collect()
    }

    pub fn remove_export(&self, path: impl AsRef<Path>) {
        self.contents().exports.remove(path.as_ref());
    }

    /// Puts a file where `read_external` finds it.
    pub fn add_external(&self, path: impl Into<PathBuf>, bytes: impl Into<Vec<u8>>) {
        self.contents().external.insert(path.into(), bytes.into());
    }

    pub fn export(&self, path: impl AsRef<Path>) -> Option<Vec<u8>> {
        self.contents().exports.get(path.as_ref()).cloned()
    }

    fn contents(&self) -> MutexGuard<'_, Contents> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl ProjectRepository for MemoryRepository {
    fn folder_name(&self) -> String {
        "memory".to_owned()
    }

    fn is_drive_fragile(&self) -> bool {
        self.contents().is_drive_fragile
    }

    fn load(&self) -> Result<Option<ProjectFiles>, StoreError> {
        Ok(self.contents().files.clone())
    }

    fn peek(&self) -> Result<Option<ProjectFiles>, StoreError> {
        self.load()
    }

    fn save(&self, files: &ProjectFiles) -> Result<(), StoreError> {
        let mut contents = self.contents();
        if contents.fail_saves {
            return Err(disk_error("project.json"));
        }
        contents.files = Some(files.clone());
        contents.journal.clear();
        contents.changed_outside.clear();
        contents.is_journal_damaged = false;
        contents.saves += 1;
        Ok(())
    }

    fn append_journal(&self, entry: &str) -> Result<(), StoreError> {
        let mut contents = self.contents();
        contents.check_journal()?;
        if contents.fail_journal {
            return Err(disk_error("the journal"));
        }
        if std::mem::take(&mut contents.is_journal_lost) {
            return Err(missing("the journal"));
        }
        contents.journal.push(entry.to_owned());
        Ok(())
    }

    fn read_journal(&self) -> Result<Vec<String>, StoreError> {
        let contents = self.contents();
        contents.check_journal()?;
        if !contents.journal.is_empty() && !contents.changed_outside.is_empty() {
            return Err(StoreError::ExternalChange { paths: contents.changed_outside.clone() });
        }
        Ok(contents.journal.clone())
    }

    fn read_journal_over_changes(&self) -> Result<Vec<String>, StoreError> {
        let contents = self.contents();
        contents.check_journal()?;
        Ok(contents.journal.clone())
    }

    fn clear_journal(&self) -> Result<(), StoreError> {
        let mut contents = self.contents();
        if contents.is_journal_blocked {
            return Err(disk_error("the journal"));
        }
        contents.journal.clear();
        contents.changed_outside.clear();
        contents.is_journal_damaged = false;
        Ok(())
    }

    fn store_import(&self, bytes: &[u8]) -> Result<StoredImport, StoreError> {
        let mut contents = self.contents();
        let known = contents.imports.iter().find(|(_, stored)| *stored == bytes).map(|(name, _)| name.clone());
        let is_new = known.is_none();
        let name = known.unwrap_or_else(|| format!("{:064x}.step", contents.imports.len()));
        contents.imports.insert(name.clone(), bytes.to_vec());
        Ok(StoredImport { name, is_new })
    }

    fn read_import(&self, name: &str) -> Result<Vec<u8>, StoreError> {
        self.contents().imports.get(name).cloned().ok_or_else(|| missing(name))
    }

    fn remove_import(&self, name: &str) -> Result<(), StoreError> {
        self.contents().imports.remove(name).map(drop).ok_or_else(|| missing(name))
    }

    fn read_external(&self, path: &Path, scope: ExportScope) -> Result<Vec<u8>, StoreError> {
        check_scope(path, scope)?;
        self.contents().external.get(path).cloned().ok_or_else(|| missing(&path.to_string_lossy()))
    }

    fn write_export(
        &self,
        path: &Path,
        bytes: &[u8],
        overwrite: bool,
        scope: ExportScope,
    ) -> Result<PathBuf, StoreError> {
        check_scope(path, scope)?;
        let mut contents = self.contents();
        let label = path.to_string_lossy();
        if contents.fail_saves {
            return Err(disk_error(&label));
        }
        if !overwrite && contents.exports.contains_key(path) {
            return Err(StoreError::AlreadyExists { path: label.into_owned() });
        }
        contents.exports.insert(path.to_owned(), bytes.to_vec());
        Ok(path.to_owned())
    }
}

impl Contents {
    fn check_journal(&self) -> Result<(), StoreError> {
        if self.is_journal_blocked {
            return Err(disk_error("the journal"));
        }
        if self.is_journal_damaged {
            return Err(StoreError::Corrupt { path: "the journal".to_owned(), reason: "it was damaged".to_owned() });
        }
        Ok(())
    }
}

/// Only a relative path that never climbs counts as inside the project.
fn check_scope(path: &Path, scope: ExportScope) -> Result<(), StoreError> {
    let climbs = path.has_root() || path.components().any(|part| part.as_os_str() == "..");
    if scope == ExportScope::ProjectOnly && (climbs || path.is_absolute()) {
        return Err(StoreError::OutsideProject { path: path.to_string_lossy().into_owned() });
    }
    Ok(())
}

fn disk_error(path: &str) -> StoreError {
    StoreError::Io { path: path.to_owned(), source: io::Error::other("the disk is full") }
}

fn missing(path: &str) -> StoreError {
    StoreError::Io { path: path.to_owned(), source: io::ErrorKind::NotFound.into() }
}
