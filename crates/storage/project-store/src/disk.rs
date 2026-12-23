//! The disk operations that saving and journaling are made of.

use std::{
    fs::{self, File, OpenOptions},
    io::{self, Seek, SeekFrom, Write},
    path::Path,
    thread,
    time::Duration,
};

use tempfile::TempPath;

/// A seam for tests, which stop a save at each of these calls.
pub trait Disk: Send + Sync {
    fn create_folder(&self, path: &Path) -> io::Result<()>;
    /// Returns once the content has reached the disk.
    fn write_file(&self, path: &Path, bytes: &[u8]) -> io::Result<()>;
    /// Replaces what the file holds from `start` on. Returns once that has reached the disk.
    fn write_from(&self, path: &Path, start: u64, bytes: &[u8]) -> io::Result<()>;
    /// On NTFS this also makes every earlier rename and removal durable, in the order they were made.
    fn sync_file(&self, path: &Path) -> io::Result<()>;
    /// Replaces an existing file.
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Fails with `AlreadyExists` where `rename` would replace a file.
    fn rename_new(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn remove_file(&self, path: &Path) -> io::Result<()>;
    fn remove_folder(&self, path: &Path) -> io::Result<()>;
}

pub struct RealDisk;

impl Disk for RealDisk {
    fn create_folder(&self, path: &Path) -> io::Result<()> {
        fs::create_dir(path)
    }

    fn write_file(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        let mut file = File::create(path)?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    fn write_from(&self, path: &Path, start: u64, bytes: &[u8]) -> io::Result<()> {
        let mut file = OpenOptions::new().write(true).create(true).truncate(false).open(path)?;
        file.set_len(start)?;
        file.seek(SeekFrom::Start(start))?;
        file.write_all(bytes)?;
        file.sync_all()
    }

    fn sync_file(&self, path: &Path) -> io::Result<()> {
        OpenOptions::new().write(true).open(path)?.sync_all()
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        retry_while_in_use(|| fs::rename(from, to))
    }

    fn rename_new(&self, from: &Path, to: &Path) -> io::Result<()> {
        retry_while_in_use(|| {
            let mut file = TempPath::try_from_path(from)?;
            // Otherwise a failure would delete the file.
            file.disable_cleanup(true);
            file.persist_noclobber(to).map_err(|failure| failure.error)
        })
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        retry_while_in_use(|| fs::remove_file(path))
    }

    fn remove_folder(&self, path: &Path) -> io::Result<()> {
        retry_while_in_use(|| fs::remove_dir_all(path))
    }
}

/// Virus scanners and the search indexer open new files for a moment and make these calls fail.
fn retry_while_in_use(mut operation: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    const DELAYS_MS: [u64; 5] = [10, 20, 40, 80, 160];

    for delay in DELAYS_MS {
        match operation() {
            Err(error) if is_in_use(&error) => thread::sleep(Duration::from_millis(delay)),
            result => return result,
        }
    }
    operation()
}

fn is_in_use(error: &io::Error) -> bool {
    const ERROR_ACCESS_DENIED: i32 = 5;
    const ERROR_SHARING_VIOLATION: i32 = 32;
    const ERROR_LOCK_VIOLATION: i32 = 33;

    cfg!(windows)
        && matches!(error.raw_os_error(), Some(ERROR_ACCESS_DENIED | ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn renaming_to_a_new_name_never_replaces_or_loses_a_file() {
        let folder = tempfile::tempdir().expect("temp folder");
        let [from, to] = ["from", "to"].map(|name| folder.path().join(name));
        fs::write(&from, "mine").expect("writes");
        fs::write(&to, "theirs").expect("writes");
        let error = RealDisk.rename_new(&from, &to).expect_err("the name is taken");
        assert_eq!(error.kind(), io::ErrorKind::AlreadyExists);
        assert_eq!(fs::read_to_string(&from).expect("still there"), "mine");
        assert_eq!(fs::read_to_string(&to).expect("still there"), "theirs");

        fs::remove_file(&to).expect("deletes");
        RealDisk.rename_new(&from, &to).expect("the name is free");
        assert!(!from.exists());
        assert_eq!(fs::read_to_string(&to).expect("moved"), "mine");
    }
}
