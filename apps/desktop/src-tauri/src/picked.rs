//! Files that the user has picked. The web view can name no others.

use std::{
    collections::BTreeSet,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use allsmith_session::{ErrorCode, SessionError};

#[derive(Default)]
pub struct PickedFiles(Mutex<BTreeSet<PathBuf>>);

impl PickedFiles {
    pub fn add(&self, path: PathBuf) {
        self.0.lock().unwrap_or_else(PoisonError::into_inner).insert(path);
    }

    pub fn check(&self, path: &Path) -> Result<(), SessionError> {
        if self.0.lock().unwrap_or_else(PoisonError::into_inner).contains(path) {
            return Ok(());
        }
        Err(SessionError::new(ErrorCode::InvalidArgs, "that file was not picked in this project"))
    }
}
