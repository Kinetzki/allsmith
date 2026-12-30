//! 3D shapes that somebody chooses for a footprint (R81).

use std::{path::PathBuf, sync::OnceLock};

use allsmith_board_solid::ShapeFiles;
use allsmith_doc_model::{Command, FootprintId};
use allsmith_electronics_model::{ComponentModel, FootprintEdit, ShapeOrigin, ShapePlace, check};
use allsmith_project_store::stored_name;
use allsmith_shape_placer::places;
use serde::Serialize;
use ts_rs::TS;

use crate::{
    Actor, ChangeOutcome, Session, SessionError,
    error_mapping::{while_importing, while_writing},
    exchange::scope,
    session::logged,
    shape_files::NewCopies,
};

#[derive(Debug, Clone)]
pub struct ShapeRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub footprint: FootprintId,
    /// Of a STEP file.
    pub path: PathBuf,
    /// Where the caller has it from, and what its licence allows (A580).
    pub source: String,
    pub license: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct AddedShape {
    pub outcome: ChangeOutcome,
    /// Its number among the 3D shapes of the footprint, counted from 0.
    pub index: usize,
    /// The shape stands at the first one. The others come into question as well (A564).
    pub places: Vec<ShapePlace>,
}

/// A STEP file that the project does not have yet.
struct NewFile {
    bytes: Vec<u8>,
    /// What the project's copy of it will be called.
    name: String,
    /// The form that loads faster, with its name.
    prepared: OnceLock<(String, Vec<u8>)>,
}

impl ShapeFiles for NewFile {
    fn content(&self, _shape: &ComponentModel) -> Result<Option<String>, String> {
        Ok(Some(self.name.clone()))
    }

    fn step(&self, _shape: &ComponentModel) -> Result<Vec<u8>, String> {
        Ok(self.bytes.clone())
    }

    fn prepared(&self, _name: &str) -> Option<Vec<u8>> {
        None
    }

    fn keep_prepared(&self, name: &str, form: &[u8]) {
        self.prepared.get_or_init(|| (name.to_owned(), form.to_vec()));
    }
}

impl Session {
    /// The shape of a STEP file comes to those that the footprint has (A562), as one undo step. The file is read before
    /// the change begins, so that nobody waits for it, and one that cannot be used leaves nothing behind.
    pub fn add_shape(&self, request: ShapeRequest) -> Result<AddedShape, SessionError> {
        let ShapeRequest { actor, base_revision, footprint, path, source, license } = request;
        logged(actor, "add a 3D shape", || {
            let origin = ShapeOrigin::File { source, license };
            check::shape_origin(&origin)?;
            self.begin(actor, base_revision)?.model.project.catalog().footprint(footprint)?;
            let bytes = self.repository.read_external(&path, scope(actor)).map_err(while_importing)?;
            let file = NewFile { name: stored_name(&bytes), bytes, prepared: OnceLock::new() };
            let shape = ComponentModel {
                copy: Some(file.name.clone()),
                origin: Some(origin),
                ..ComponentModel::new(path.file_name().unwrap_or_default().to_string_lossy())
            };
            let loader = &self.workshop.loader;
            let goes_first = loader.change();
            let picture = loader.shapes().read(&shape, &file)?;
            drop(goes_first);

            let mut writer = self.begin(actor, base_revision)?;
            let known = writer.model.project.catalog().footprint(footprint)?;
            let (index, places) = (known.models.len(), places(known, picture.mesh()));
            let mut copies = NewCopies::new(&*self.repository);
            copies.add(&file.bytes).map_err(while_writing)?;
            let edits = vec![FootprintEdit::AddShape { shape: shape.placed(&places[0]) }];
            let command = Command::EditFootprint { footprint, edits };
            let outcome = self.change(&mut writer, actor, &[command], Some("Add 3D shape".to_owned()))?;
            copies.keep();
            if let Some((name, form)) = file.prepared.get() {
                self.repository.keep_prepared_shape(name, form);
            }
            Ok(AddedShape { outcome, index, places })
        })
    }
}
