//! What is on disk: the saved project plus the journal of unsaved steps.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_doc_model::{
    Project,
    files::{ProjectFiles, from_files, from_mixed_files, to_files},
    name_from,
};
use allsmith_project_store::{ProjectRepository, StoreError};
use serde_json::json;

use crate::{
    ErrorCode, Recovery, SessionError, Warning,
    error_mapping::{while_reading, while_writing},
};

/// One journal line: every file that changed, with `None` for deleted ones.
type Entry = BTreeMap<String, Option<String>>;

pub(crate) struct Persistence {
    repository: Arc<dyn ProjectRepository>,
    recovery: Recovery,
    /// The project as it was last loaded or saved.
    saved: ProjectFiles,
    /// The files that saved project and journal add up to.
    recoverable: ProjectFiles,
    /// The last entry could not be written, so the journal lacks some of the unsaved work.
    is_behind: bool,
}

impl Persistence {
    /// Reads the saved project, or starts an empty one named after the folder.
    pub fn open(repository: Arc<dyn ProjectRepository>) -> Result<(Self, Project), SessionError> {
        let (saved, project) = match repository.load().map_err(while_reading)? {
            Some(files) => {
                let project = from_files(&files)?;
                (files, project)
            }
            None => {
                // The root of a drive has no name.
                let name = name_from(&repository.folder_name()).unwrap_or_else(|| "Untitled".to_owned());
                (ProjectFiles::new(), Project::new(name))
            }
        };
        let recovery = match repository.read_journal() {
            Ok(entries) if entries.is_empty() => Recovery::None,
            Ok(_) | Err(StoreError::ExternalChange { .. }) => Recovery::Available,
            Err(error @ (StoreError::Corrupt { .. } | StoreError::TooLarge { .. })) => {
                tracing::warn!(%error, "the recovery journal is damaged");
                Recovery::Damaged
            }
            // It may well be readable a moment later, so nobody should be asked to discard it.
            Err(error) => return Err(while_reading(error)),
        };
        Ok((Self { repository, recovery, recoverable: saved.clone(), saved, is_behind: false }, project))
    }

    pub fn recovery(&self) -> Recovery {
        self.recovery
    }

    pub fn is_behind(&self) -> bool {
        self.is_behind
    }

    /// Also empties the journal, so it is refused while that still holds someone's work.
    pub fn save(&mut self, project: &Project) -> Result<(), SessionError> {
        if self.recovery != Recovery::None {
            let message = "the recovery record of an earlier session has to be restored or discarded before saving";
            return Err(SessionError::new(ErrorCode::RecoveryPending, message));
        }
        let files = to_files(project);
        self.repository.save(&files).map_err(while_writing)?;
        self.saved.clone_from(&files);
        self.recoverable = files;
        self.is_behind = false;
        Ok(())
    }

    /// Work continues without a journal, so a failure is only a warning.
    pub fn journal(&mut self, project: &Project) -> Option<Warning> {
        if self.recovery != Recovery::None {
            self.is_behind = true;
            return Some(Warning::RecoveryUnavailable);
        }
        let files = to_files(project);
        self.is_behind = match self.record(&files) {
            Ok(()) => {
                self.recoverable = files;
                false
            }
            Err(error) => {
                tracing::warn!(%error, "unsaved work could not be journaled");
                true
            }
        };
        self.is_behind.then_some(Warning::RecoveryUnavailable)
    }

    fn record(&self, files: &ProjectFiles) -> Result<(), StoreError> {
        let step = difference(&self.recoverable, files);
        if !step.is_empty() && self.repository.is_journal_large() {
            match self.repository.restart_journal(&line(&self.all_work(files, &step))) {
                Err(error) => tracing::warn!(%error, "the journal could not be started again and goes on growing"),
                done => return done,
            }
        }
        if !self.is_behind {
            match self.append(&step) {
                Err(error) => tracing::warn!(%error, "repeating all unsaved work in the journal"),
                done => return done,
            }
        }
        // A failure can mean that the journal is gone. What is written next must not rely on it.
        self.append(&self.all_work(files, &step))
    }

    /// Fits a journal that is empty as well as one that holds everything up to `step`.
    fn all_work(&self, files: &ProjectFiles, step: &Entry) -> Entry {
        let mut work = difference(&self.saved, files);
        work.extend(step.clone());
        work
    }

    fn append(&self, entry: &Entry) -> Result<(), StoreError> {
        if entry.is_empty() { Ok(()) } else { self.repository.append_journal(&line(entry)) }
    }

    /// The project as the journal left it. With `over_changes` its files go over the ones that changed since.
    pub fn read_recovered(&self, over_changes: bool) -> Result<Recovered, SessionError> {
        let entries = match over_changes {
            true => self.repository.read_journal_over_changes(),
            false => self.repository.read_journal(),
        };
        let entries = entries.map_err(|error| match error {
            StoreError::ExternalChange { paths } => {
                let files = paths.join(", ");
                let message = format!(
                    "files changed after the unsaved work was recorded: {files}; put them back to restore the work, \
                     or discard it"
                );
                SessionError::new(ErrorCode::ExternalChangeConflict, message).with_details(json!({ "files": paths }))
            }
            error => while_reading(error),
        })?;
        let mut files = self.saved.clone();
        for line in entries {
            let entry: Entry = serde_json::from_str(&line).map_err(|error| {
                while_reading(StoreError::Corrupt { path: "the recovery journal".into(), reason: error.to_string() })
            })?;
            for (path, content) in entry {
                match content {
                    Some(content) => files.insert(path, content),
                    None => files.remove(&path),
                };
            }
        }
        let project = if over_changes { from_mixed_files(&files)? } else { from_files(&files)? };
        Ok(Recovered { project, files })
    }

    /// Goes on from the restored work. Its journal stays until the next save.
    pub fn accept(&mut self, files: ProjectFiles) {
        self.recoverable = files;
        self.recovery = Recovery::None;
    }

    pub fn discard_journal(&mut self) -> Result<(), SessionError> {
        self.repository.clear_journal().map_err(while_writing)?;
        self.recovery = Recovery::None;
        Ok(())
    }
}

pub(crate) struct Recovered {
    pub project: Project,
    pub files: ProjectFiles,
}

fn line(entry: &Entry) -> String {
    json!(entry).to_string()
}

fn difference(old: &ProjectFiles, new: &ProjectFiles) -> Entry {
    let written = new.iter().filter(|(path, content)| old.get(*path) != Some(content));
    let deleted = old.keys().filter(|path| !new.contains_key(*path));
    written
        .map(|(path, content)| (path.clone(), Some(content.clone())))
        .chain(deleted.map(|path| (path.clone(), None)))
        .collect()
}
