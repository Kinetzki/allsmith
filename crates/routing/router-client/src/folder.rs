//! The folder that everything about a round stays in.

use std::{
    fs::{self, File, OpenOptions},
    io,
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

const PREFIX: &str = "allsmith-router-";

/// Open in the folder as long as its program runs.
const IN_USE: &str = "in-use";

/// A virus scanner can hold on to a new file for a moment.
const TRIES: u32 = 20;
const PAUSE: Duration = Duration::from_millis(50);

/// Removed when it is dropped. What a crashed program leaves behind is up to `remove_abandoned`.
pub struct JobFolder {
    path: PathBuf,
    in_use: Option<File>,
}

impl JobFolder {
    pub fn new(parent: &Path) -> io::Result<Self> {
        let path = tempfile::Builder::new().prefix(PREFIX).tempdir_in(parent)?.keep();
        let in_use = claim(OpenOptions::new().create_new(true), &path)?;
        Ok(Self { path, in_use: Some(in_use) })
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for JobFolder {
    fn drop(&mut self) {
        if let Some(in_use) = self.in_use.take()
            && let Err(error) = remove(&self.path, in_use)
        {
            tracing::warn!(%error, "a folder of the router is still there; the next start removes it");
        }
    }
}

/// Removes the folders of programs that ended without doing it. One that is still in use stays.
pub fn remove_abandoned(parent: &Path) {
    let Ok(entries) = fs::read_dir(parent) else { return };
    for entry in entries.flatten() {
        let is_ours = entry.file_name().to_string_lossy().starts_with(PREFIX);
        let is_folder = || entry.file_type().is_ok_and(|kind| kind.is_dir());
        if is_ours
            && is_folder()
            && let Ok(in_use) = claim(&mut OpenOptions::new(), &entry.path())
            && let Err(error) = remove(&entry.path(), in_use)
        {
            tracing::warn!(%error, "an old folder of the router cannot be removed");
        }
    }
}

/// Only one can have a folder, and Windows takes it back when the program ends.
fn claim(options: &mut OpenOptions, folder: &Path) -> io::Result<File> {
    options.write(true).share_mode(0).open(folder.join(IN_USE))
}

/// The mark goes last. Without it, nobody would dare to remove the rest.
fn remove(folder: &Path, in_use: File) -> io::Result<()> {
    retried(|| {
        for entry in fs::read_dir(folder)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                fs::remove_dir_all(entry.path())?;
            } else if entry.file_name() != IN_USE {
                fs::remove_file(entry.path())?;
            }
        }
        Ok(())
    })?;
    drop(in_use);
    retried(|| fs::remove_dir_all(folder))
}

fn retried(mut action: impl FnMut() -> io::Result<()>) -> io::Result<()> {
    for _ in 1..TRIES {
        if action().is_ok() {
            return Ok(());
        }
        thread::sleep(PAUSE);
    }
    action()
}
