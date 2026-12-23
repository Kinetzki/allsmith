use std::{fs, io, path::Path};

use super::steps::{self, Change, Step};
use crate::{
    StoreError,
    digest::{self, Digest},
    disk::Disk,
    folder::ProjectFolder,
    layout::{JOURNAL_FILE, PRIVATE_FOLDER, SAVE_FOLDER},
    read::read_limited,
};

/// Present while the staged files are taking their places.
const COMMITTED: &str = ".allsmith/save/committed";
/// Takes the place of `COMMITTED` while a failed save is being undone.
const UNDOING: &str = ".allsmith/save/undoing";
const UNFINISHED_MARKER: &str = ".allsmith/save/marker.tmp";

/// The part of the private folder where a save is prepared, applied and, if need be, undone.
pub struct SaveArea<'a> {
    folder: &'a ProjectFolder,
    disk: &'a dyn Disk,
}

impl<'a> SaveArea<'a> {
    pub fn new(folder: &'a ProjectFolder, disk: &'a dyn Disk) -> Self {
        Self { folder, disk }
    }

    /// On an error the old files are back in place, unless undoing failed too. Then `undo_failed_save`
    /// has to succeed before anything else touches the project.
    ///
    /// Fails with `ExternalChange` when another program changed one of the files meanwhile. Its version stays.
    pub fn save(&self, changes: &[Change<'_>]) -> Result<(), StoreError> {
        self.refuse_read_only(changes)?;
        if let Err(error) = self.stage_and_apply(changes) {
            if let Err(undo_error) = self.undo_failed_save() {
                tracing::error!(error = &undo_error as &dyn std::error::Error, "a failed save is not undone yet");
            }
            return Err(error);
        }
        self.tidy_up();
        Ok(())
    }

    /// For a project that was just opened: finishes a committed save and discards an uncommitted one.
    /// A committed one is undone when another program changed one of its files since.
    pub fn recover(&self) -> Result<(), StoreError> {
        if self.folder.has_folder(SAVE_FOLDER)? && self.folder.has_file(COMMITTED)? {
            let steps = self.read_marker(COMMITTED)?;
            match self.finish(&steps) {
                Ok(()) => tracing::info!(files = steps.len(), "finished an interrupted save"),
                Err(error @ StoreError::ExternalChange { .. }) => {
                    tracing::warn!(%error, "an interrupted save cannot be finished");
                }
                Err(error) => return Err(error),
            }
        }
        self.undo_failed_save()
    }

    /// Does nothing when no failed save is left.
    pub fn undo_failed_save(&self) -> Result<(), StoreError> {
        if !self.folder.has_folder(SAVE_FOLDER)? {
            return Ok(());
        }
        if self.folder.has_file(COMMITTED)? {
            self.rename(COMMITTED, UNDOING)?;
        }
        if self.folder.has_file(UNDOING)? {
            let steps = self.read_marker(UNDOING)?;
            self.revert(&steps)?;
            self.remove_file(UNDOING)?;
            tracing::info!(files = steps.len(), "undid a failed save");
        }
        self.tidy_up();
        Ok(())
    }

    fn stage_and_apply(&self, changes: &[Change<'_>]) -> Result<(), StoreError> {
        self.discard()?;
        self.create_folder(SAVE_FOLDER)?;
        for (index, change) in changes.iter().enumerate() {
            if let Some(content) = change.content {
                self.write_file(&staged(index), content.as_bytes())?;
            }
        }
        let steps: Vec<Step> = changes.iter().map(|change| change.step.clone()).collect();
        let marker = steps::encode(&steps)
            .map_err(|error| self.folder.io_error(&self.folder.path(COMMITTED), io::Error::other(error)))?;
        self.write_file(UNFINISHED_MARKER, &marker)?;
        self.rename(UNFINISHED_MARKER, COMMITTED)?;
        self.on(COMMITTED, |disk, path| disk.sync_file(path))?;
        self.finish(&steps)
    }

    /// Can be repeated after stopping anywhere.
    fn finish(&self, steps: &[Step]) -> Result<(), StoreError> {
        self.apply(steps)?;
        self.check_replaced(steps)?;
        self.remove_file(COMMITTED)
    }

    fn apply(&self, steps: &[Step]) -> Result<(), StoreError> {
        for (index, step) in steps.iter().enumerate() {
            let (staged, replaced) = (staged(index), replaced(index));
            let is_done = match step.after {
                Some(_) => !self.folder.has_file(&staged)?,
                None => self.folder.has_file(&replaced)?,
            };
            if is_done {
                continue;
            }
            if self.folder.has_file(&step.path)? {
                self.rename(&step.path, &replaced)?;
            }
            if step.after.is_some() {
                self.move_into_project(&staged, &step.path)?;
            }
        }
        Ok(())
    }

    /// Another program can write a file up to the moment it moves aside, so what was replaced is certain only now.
    fn check_replaced(&self, steps: &[Step]) -> Result<(), StoreError> {
        let mut paths = Vec::new();
        for (index, step) in steps.iter().enumerate() {
            if step.path != JOURNAL_FILE && self.digest_of(&replaced(index))? != step.before {
                paths.push(step.path.clone());
            }
        }
        paths.sort_unstable();
        if paths.is_empty() { Ok(()) } else { Err(StoreError::ExternalChange { paths }) }
    }

    /// Leaves alone what another program wrote. Can be repeated after stopping anywhere.
    fn revert(&self, steps: &[Step]) -> Result<(), StoreError> {
        for (index, step) in steps.iter().enumerate() {
            let (staged, replaced) = (staged(index), replaced(index));
            if step.after.is_some() && !self.folder.has_file(&staged)? && self.digest_of(&step.path)? == step.after {
                self.rename(&step.path, &staged)?;
            }
            if self.folder.has_file(&replaced)? && !self.folder.has_file(&step.path)? {
                self.move_into_project(&replaced, &step.path)?;
            }
        }
        Ok(())
    }

    /// Never replaces a file, because only another program can have put one there.
    fn move_into_project(&self, from: &str, to: &str) -> Result<(), StoreError> {
        if let Some((parent, _)) = to.split_once('/')
            && parent != PRIVATE_FOLDER
            && !self.folder.has_folder(parent)?
        {
            self.create_folder(parent)?;
        }
        self.disk.rename_new(&self.folder.path(from), &self.folder.path(to)).map_err(|source| match source.kind() {
            io::ErrorKind::AlreadyExists => StoreError::ExternalChange { paths: vec![to.to_owned()] },
            _ => StoreError::Io { path: to.to_owned(), source },
        })
    }

    fn digest_of(&self, path: &str) -> Result<Option<Digest>, StoreError> {
        if !self.folder.has_file(path)? {
            return Ok(None);
        }
        let path = self.folder.path(path);
        digest::of_file(&path).map(Some).map_err(|source| self.folder.io_error(&path, source))
    }

    /// Renaming would get around the read-only mark, which someone set for a reason.
    fn refuse_read_only(&self, changes: &[Change<'_>]) -> Result<(), StoreError> {
        for change in changes {
            if !self.folder.has_file(&change.step.path)? {
                continue;
            }
            let path = self.folder.path(&change.step.path);
            let metadata = fs::metadata(&path).map_err(|source| self.folder.io_error(&path, source))?;
            if metadata.permissions().readonly() {
                let source = io::Error::new(io::ErrorKind::PermissionDenied, "the file is read-only");
                return Err(self.folder.io_error(&path, source));
            }
        }
        Ok(())
    }

    fn read_marker(&self, marker: &str) -> Result<Vec<Step>, StoreError> {
        let bytes = read_limited(&self.folder.path(marker), marker)?;
        steps::decode(&bytes).map_err(|reason| StoreError::Corrupt { path: marker.to_owned(), reason })
    }

    /// Leftovers without a marker are harmless, and the next save starts by removing them.
    fn tidy_up(&self) {
        if let Err(error) = self.discard() {
            tracing::warn!(error = &error as &dyn std::error::Error, "could not remove the leftovers of a save");
        }
    }

    /// Only for when no marker is left.
    fn discard(&self) -> Result<(), StoreError> {
        if self.folder.has_folder(SAVE_FOLDER)? {
            self.on(SAVE_FOLDER, |disk, path| disk.remove_folder(path))?;
        }
        Ok(())
    }

    fn create_folder(&self, path: &str) -> Result<(), StoreError> {
        self.on(path, |disk, path| disk.create_folder(path))
    }

    fn write_file(&self, path: &str, bytes: &[u8]) -> Result<(), StoreError> {
        self.on(path, |disk, path| disk.write_file(path, bytes))
    }

    fn remove_file(&self, path: &str) -> Result<(), StoreError> {
        self.on(path, |disk, path| disk.remove_file(path))
    }

    fn rename(&self, from: &str, to: &str) -> Result<(), StoreError> {
        let result = self.disk.rename(&self.folder.path(from), &self.folder.path(to));
        // People know the project's files, not the ones in the save area.
        let named = if to.starts_with(SAVE_FOLDER) { from } else { to };
        result.map_err(|source| StoreError::Io { path: named.to_owned(), source })
    }

    fn on(&self, path: &str, operation: impl FnOnce(&dyn Disk, &Path) -> io::Result<()>) -> Result<(), StoreError> {
        let path = self.folder.path(path);
        operation(self.disk, &path).map_err(|source| self.folder.io_error(&path, source))
    }
}

fn staged(index: usize) -> String {
    format!("{SAVE_FOLDER}/{index}.new")
}

fn replaced(index: usize) -> String {
    format!("{SAVE_FOLDER}/{index}.old")
}
