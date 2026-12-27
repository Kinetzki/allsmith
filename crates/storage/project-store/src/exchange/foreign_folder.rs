use std::{
    io,
    path::Path,
    sync::atomic::{AtomicU64, Ordering},
};

use super::import_source;
use crate::{
    ExportScope, SourceFolder, StoreError,
    folder::ProjectFolder,
    read::{MAX_FILE_BYTES, MAX_TOTAL_BYTES, read_at_most},
};

/// What another program's files say about paths is no more trustworthy than what an agent says.
pub struct ForeignFolder {
    folder: ProjectFolder,
    /// How many bytes were read so far.
    total: AtomicU64,
}

impl ForeignFolder {
    pub fn open(path: &Path) -> Result<Self, StoreError> {
        Ok(Self { folder: ProjectFolder::open(path)?, total: AtomicU64::new(0) })
    }
}

impl SourceFolder for ForeignFolder {
    fn read(&self, path: &str) -> Result<Option<Vec<u8>>, StoreError> {
        match self.read_at_most(path, MAX_FILE_BYTES) {
            Ok(contents) => Ok(Some(contents)),
            Err(StoreError::OutsideProject { .. }) => Ok(None),
            Err(StoreError::Io { source, .. }) if source.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn read_at_most(&self, path: &str, bytes: u64) -> Result<Vec<u8>, StoreError> {
        let source = import_source(&self.folder, Path::new(path), ExportScope::ProjectOnly)?;
        let contents = read_at_most(&source, path, bytes)?;
        let length = contents.len() as u64;
        if self.total.fetch_add(length, Ordering::Relaxed) + length > MAX_TOTAL_BYTES {
            return Err(StoreError::TooLarge { path: "the project".to_owned() });
        }
        Ok(contents)
    }
}
