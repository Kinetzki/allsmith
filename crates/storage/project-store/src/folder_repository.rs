use std::{
    path::{Path, PathBuf},
    sync::{Mutex, MutexGuard, PoisonError},
};

use crate::{
    ExportScope, ProjectFiles, ProjectRepository, StoreError, StoredImport,
    baseline::Baseline,
    disk::{Disk, RealDisk},
    documents, drive,
    exchange::{self, Existing},
    folder::{ProjectFolder, without_verbatim},
    imports,
    journal::Journal,
    layout::{JOURNAL_FILE, PRIVATE_FOLDER, SCRATCH_FOLDER},
    lock::ProjectLock,
    read::read_limited,
    save::{Change, SaveArea, changes_between},
};

/// A project folder on the local file system.
pub struct FolderRepository {
    folder: ProjectFolder,
    is_drive_fragile: bool,
    disk: Box<dyn Disk>,
    state: Mutex<State>,
}

struct State {
    baseline: Baseline,
    journal: Journal,
    lock: ProjectLock,
}

impl FolderRepository {
    /// Takes the lock and finishes or discards a save that was interrupted. The folder has to exist.
    pub fn open(folder: &Path) -> Result<Self, StoreError> {
        Self::open_with(folder, Box::new(RealDisk))
    }

    pub(crate) fn open_with(folder: &Path, disk: Box<dyn Disk>) -> Result<Self, StoreError> {
        let folder = ProjectFolder::open(folder)?;
        folder.ensure_folder(PRIVATE_FOLDER)?;
        let lock = ProjectLock::acquire(&folder)?;
        SaveArea::new(&folder, disk.as_ref()).recover()?;
        if folder.has_folder(SCRATCH_FOLDER)?
            && let Err(error) = disk.remove_folder(&folder.path(SCRATCH_FOLDER))
        {
            tracing::warn!(%error, "could not remove unfinished exports");
        }
        folder.has_file(JOURNAL_FILE)?;
        let is_drive_fragile = drive::is_fragile(lock.file());
        if is_drive_fragile {
            tracing::warn!("a power loss during a save can damage this project, because its drive uses FAT32 or exFAT");
        }
        let state = State { baseline: Baseline::default(), journal: Journal::new(&folder), lock };
        Ok(Self { folder, is_drive_fragile, disk, state: Mutex::new(state) })
    }

    /// Everything that touches the project files or the journal starts here, because a failed save
    /// that could not be undone at the time leaves them half changed.
    fn begin(&self) -> Result<MutexGuard<'_, State>, StoreError> {
        // A panic leaves nothing half changed in here, so the state stays usable after one.
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.lock.renew_if_lost(&self.folder)?;
        self.save_area().undo_failed_save()?;
        Ok(state)
    }

    fn save_area(&self) -> SaveArea<'_> {
        SaveArea::new(&self.folder, self.disk.as_ref())
    }
}

impl ProjectRepository for FolderRepository {
    fn folder_name(&self) -> String {
        self.folder.name()
    }

    fn is_drive_fragile(&self) -> bool {
        self.is_drive_fragile
    }

    fn load(&self) -> Result<Option<ProjectFiles>, StoreError> {
        let mut state = self.begin()?;
        let files = documents::read(&self.folder)?;
        state.baseline = files.as_ref().map(Baseline::of).unwrap_or_default();
        // The entries that are known so far may build on other files than these.
        state.journal = Journal::new(&self.folder);
        Ok(files)
    }

    fn peek(&self) -> Result<Option<ProjectFiles>, StoreError> {
        let _state = self.begin()?;
        documents::read(&self.folder)
    }

    fn save(&self, files: &ProjectFiles) -> Result<(), StoreError> {
        documents::validate(files)?;
        let mut state = self.begin()?;
        let on_disk = documents::read_baseline(&self.folder)?;
        let paths = state.baseline.differences(&on_disk);
        if !paths.is_empty() {
            tracing::warn!(files = paths.len(), "refused to save over outside changes");
            return Err(StoreError::ExternalChange { paths });
        }
        let next = Baseline::of(files);
        let mut changes = changes_between(&on_disk, &next, files);
        let written_or_removed = changes.len();
        if !state.journal.is_empty()? {
            changes.push(Change::remove_journal());
        }
        if !changes.is_empty() {
            self.save_area().save(&changes)?;
        }
        state.baseline = next;
        state.journal = Journal::new(&self.folder);
        tracing::info!(files = files.len(), changed = written_or_removed, "saved the project");
        Ok(())
    }

    fn append_journal(&self, entry: &str) -> Result<(), StoreError> {
        let state = &mut *self.begin()?;
        state.journal.append(self.disk.as_ref(), &state.baseline, entry)
    }

    fn read_journal(&self) -> Result<Vec<String>, StoreError> {
        let state = &mut *self.begin()?;
        state.journal.read(Some(&state.baseline))
    }

    fn read_journal_over_changes(&self) -> Result<Vec<String>, StoreError> {
        self.begin()?.journal.read(None)
    }

    fn clear_journal(&self) -> Result<(), StoreError> {
        self.begin()?.journal.clear(self.disk.as_ref())
    }

    fn store_import(&self, bytes: &[u8]) -> Result<StoredImport, StoreError> {
        imports::store(&self.folder, bytes)
    }

    fn read_import(&self, name: &str) -> Result<Vec<u8>, StoreError> {
        imports::read(&self.folder, name)
    }

    fn remove_import(&self, name: &str) -> Result<(), StoreError> {
        imports::remove(&self.folder, name)
    }

    fn read_external(&self, path: &Path, scope: ExportScope) -> Result<Vec<u8>, StoreError> {
        let source = exchange::import_source(&self.folder, path, scope)?;
        read_limited(&source, &self.folder.label(&source))
    }

    fn write_export(
        &self,
        path: &Path,
        bytes: &[u8],
        overwrite: bool,
        scope: ExportScope,
    ) -> Result<PathBuf, StoreError> {
        let target = exchange::export_target(&self.folder, path, scope)?;
        let existing = if overwrite { Existing::Replace } else { Existing::Keep };
        exchange::write_whole(&target.path, &target.scratch, bytes, existing).map_err(|source| {
            if !overwrite && source.kind() == std::io::ErrorKind::AlreadyExists {
                StoreError::AlreadyExists { path: self.folder.label(&target.path) }
            } else {
                self.folder.io_error(&target.path, source)
            }
        })?;
        Ok(without_verbatim(&target.path))
    }
}
