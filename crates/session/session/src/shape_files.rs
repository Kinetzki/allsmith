//! Where the 3D shapes of components come from: the project's own copies, otherwise the folder of KiCad (A138).

use std::{borrow::Cow, sync::Arc};

use allsmith_board_solid::ShapeFiles;
use allsmith_doc_model::Command;
use allsmith_electronics_model::{ComponentModel, Footprint, LibraryRef};
use allsmith_part_library::{PartSource, ShapeError};
use allsmith_project_store::{ProjectRepository, StoreError, StoredImport, stored_name};

pub(crate) struct ProjectShapes {
    pub repository: Arc<dyn ProjectRepository>,
    pub library: Arc<dyn PartSource>,
}

impl ShapeFiles for ProjectShapes {
    fn content(&self, shape: &ComponentModel) -> Result<Option<String>, String> {
        if let Some(copy) = &shape.copy {
            return Ok(Some(copy.clone()));
        }
        match self.library.shape(&shape.file) {
            Ok(file) => Ok(Some(stored_name(&file))),
            Err(ShapeError::NotFound { .. }) => Ok(None),
            Err(error) => Err(error.to_string()),
        }
    }

    fn step(&self, shape: &ComponentModel) -> Result<Vec<u8>, String> {
        match &shape.copy {
            Some(copy) => self.repository.read_import(copy).map_err(|error| error.to_string()),
            None => self.library.shape(&shape.file).map_err(|error| error.to_string()),
        }
    }

    fn prepared(&self, name: &str) -> Option<Vec<u8>> {
        self.repository.read_prepared_shape(name)
    }

    fn keep_prepared(&self, name: &str, form: &[u8]) {
        self.repository.keep_prepared_shape(name, form);
    }
}

/// The copies that a change brought into the project. They are taken away again unless the change stands.
pub(crate) struct NewCopies<'a> {
    repository: &'a dyn ProjectRepository,
    names: Vec<String>,
}

impl<'a> NewCopies<'a> {
    pub fn new(repository: &'a dyn ProjectRepository) -> Self {
        Self { repository, names: Vec::new() }
    }

    /// Copies the 3D shapes of new footprints, so that the project looks the same on a computer without KiCad and without
    /// the user's own library. A shape that cannot be copied is still taken from KiCad's folder wherever there is one.
    pub fn make<'c>(&mut self, library: &dyn PartSource, commands: &'c [Command]) -> Cow<'c, [Command]> {
        let lacks_copies = |command: &Command| match command {
            Command::AddFootprint { footprint } => footprint.models.iter().any(|model| model.copy.is_none()),
            _ => false,
        };
        if !commands.iter().any(lacks_copies) {
            return Cow::Borrowed(commands);
        }
        let copied = |command: &Command| match command {
            Command::AddFootprint { footprint } => {
                let mut footprint = Footprint::clone(footprint);
                for model in footprint.models.iter_mut().filter(|model| model.copy.is_none()) {
                    model.copy = self.copy(library, footprint.source.as_ref(), model);
                }
                Command::AddFootprint { footprint: Arc::new(footprint) }
            }
            other => other.clone(),
        };
        commands.iter().map(copied).collect()
    }

    /// `source` is what the library calls the footprint.
    fn copy(
        &mut self,
        library: &dyn PartSource,
        source: Option<&LibraryRef>,
        shape: &ComponentModel,
    ) -> Option<String> {
        let refused = |error: &dyn std::error::Error| {
            tracing::warn!(%error, "a 3D shape cannot be copied into the project");
        };
        let file = if shape.is_from_file() {
            library.shape_from_file(source?, shape).inspect_err(|error| refused(error)).ok()?
        } else {
            match library.shape(&shape.file) {
                Err(ShapeError::NoFolder | ShapeError::NotFound { .. }) => return None,
                file => file.inspect_err(|error| refused(error)).ok()?,
            }
        };
        self.add(&file).inspect_err(|error| refused(error)).ok()
    }

    /// Returns what the copy is called.
    pub fn add(&mut self, file: &[u8]) -> Result<String, StoreError> {
        let StoredImport { name, is_new } = self.repository.store_import(file)?;
        if is_new {
            self.names.push(name.clone());
        }
        Ok(name)
    }

    pub fn keep(mut self) {
        self.names.clear();
    }
}

impl Drop for NewCopies<'_> {
    fn drop(&mut self) {
        for name in &self.names {
            if let Err(error) = self.repository.remove_import(name) {
                tracing::warn!(%error, "the copy of a 3D shape that nobody needs stays in the project");
            }
        }
    }
}
