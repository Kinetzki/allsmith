//! Keeps a second writer out of the project.

use std::fs::{File, OpenOptions, TryLockError};

use crate::{StoreError, folder::ProjectFolder, layout::LOCK_FILE};

/// The system drops the lock with the process that holds it, so a crash leaves none behind.
/// The file itself stays: deleting it would let two programs lock two different files.
pub struct ProjectLock(File);

impl ProjectLock {
    pub fn acquire(folder: &ProjectFolder) -> Result<Self, StoreError> {
        folder.has_file(LOCK_FILE)?;
        let path = folder.path(LOCK_FILE);
        let mut options = OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        forbid_deleting(&mut options);
        let file = options.open(&path).map_err(|source| folder.io_error(&path, source))?;
        match file.try_lock() {
            Ok(()) => Ok(Self(file)),
            Err(TryLockError::WouldBlock) => Err(StoreError::Locked),
            Err(TryLockError::Error(source)) => Err(folder.io_error(&path, source)),
        }
    }

    pub fn file(&self) -> &File {
        &self.0
    }

    /// A network share drops the lock when it loses the connection for too long. The file handle is dead then.
    pub fn renew_if_lost(&mut self, folder: &ProjectFolder) -> Result<(), StoreError> {
        if let Err(error) = self.0.metadata() {
            tracing::warn!(%error, "the project lock was lost and has to be taken again");
            *self = Self::acquire(folder)?;
        }
        Ok(())
    }
}

impl Drop for ProjectLock {
    fn drop(&mut self) {
        // Windows may take a moment to release the lock of a file that is only closed.
        if let Err(error) = self.0.unlock() {
            tracing::warn!(%error, "could not release the project lock");
        }
    }
}

#[cfg(windows)]
fn forbid_deleting(options: &mut OpenOptions) {
    use std::os::windows::fs::OpenOptionsExt;

    const FILE_SHARE_READ: u32 = 1;
    const FILE_SHARE_WRITE: u32 = 2;
    options.share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE);
}

#[cfg(not(windows))]
fn forbid_deleting(_options: &mut OpenOptions) {}

#[cfg(all(test, windows))]
mod tests {
    use super::*;
    use crate::layout::PRIVATE_FOLDER;

    /// Windows cannot say anything about this device, just as about a file whose connection is gone.
    fn lost_lock() -> ProjectLock {
        let lock = ProjectLock(File::open("NUL").expect("opens"));
        lock.0.metadata().expect_err("stands in for a dead handle");
        lock
    }

    #[test]
    fn t_store_05_a_lock_that_was_lost_is_taken_again_unless_someone_else_has_it() {
        let folder = tempfile::tempdir().expect("temp folder");
        let folder = ProjectFolder::open(folder.path()).expect("opens");
        folder.ensure_folder(PRIVATE_FOLDER).expect("creates");
        let mut lock = lost_lock();

        let other = ProjectLock::acquire(&folder).expect("free");
        assert!(matches!(lock.renew_if_lost(&folder), Err(StoreError::Locked)));
        drop(other);
        lock.renew_if_lost(&folder).expect("free again");
        assert!(matches!(ProjectLock::acquire(&folder), Err(StoreError::Locked)));
        lock.renew_if_lost(&folder).expect("not lost any more");
    }
}
