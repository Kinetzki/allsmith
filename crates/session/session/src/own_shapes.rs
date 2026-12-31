//! 3D shapes that somebody chooses for a footprint (R81).

use std::{
    path::PathBuf,
    sync::{Arc, OnceLock},
};

use allsmith_board_solid::ShapeFiles;
use allsmith_doc_model::{Command, DocError, FootprintId, Project};
use allsmith_electronics_model::{Axis, Board, ComponentModel, FootprintEdit, Length, ShapeOrigin, ShapePlace, check};
use allsmith_project_store::stored_name;
use allsmith_shape_placer::{place_turned, places};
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

#[derive(Debug, Clone)]
pub struct ShapeTurn {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub footprint: FootprintId,
    /// Its number among the 3D shapes of the footprint, counted from 0.
    pub index: usize,
    /// The axis of the footprint about which it is turned by a quarter, against the clock. Without one it goes on to the
    /// next of the places that come into question, and from the last of them to the first.
    pub about: Option<Axis>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct PlacedShape {
    pub outcome: ChangeOutcome,
    /// Its number among the 3D shapes of the footprint, counted from 0.
    pub index: usize,
    /// The shape stands at the first one. The others come into question as well (A564).
    pub places: Vec<ShapePlace>,
}

/// A STEP file that the project does not have yet.
pub(crate) struct NewFile {
    bytes: Vec<u8>,
    /// What the project's copy of it will be called.
    name: String,
    /// The form that loads faster, with its name.
    prepared: OnceLock<(String, Vec<u8>)>,
}

impl NewFile {
    pub fn new(bytes: Vec<u8>) -> Self {
        Self { name: stored_name(&bytes), bytes, prepared: OnceLock::new() }
    }

    /// The shape as it will be once the project has its copy.
    pub fn shape(&self, shape: ComponentModel) -> ComponentModel {
        ComponentModel { copy: Some(self.name.clone()), ..shape }
    }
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
    pub fn add_shape(&self, request: ShapeRequest) -> Result<PlacedShape, SessionError> {
        let ShapeRequest { actor, base_revision, footprint, path, source, license } = request;
        logged(actor, "add a 3D shape", || {
            let origin = ShapeOrigin::File { source, license };
            check::shape_origin(&origin)?;
            self.begin(actor, base_revision)?.model.project.catalog().footprint(footprint)?;
            let bytes = self.repository.read_external(&path, scope(actor)).map_err(while_importing)?;
            let file = NewFile::new(bytes);
            let shape = ComponentModel::new(path.file_name().unwrap_or_default().to_string_lossy());
            let shape = file.shape(ComponentModel { origin: Some(origin), ..shape });
            let loader = &self.workshop.loader;
            let goes_first = loader.change();
            let picture = loader.shapes().read(&shape, &file)?;
            drop(goes_first);

            let mut writer = self.begin(actor, base_revision)?;
            let project = &writer.model.project;
            let known = project.catalog().footprint(footprint)?;
            let places = places(known, picture.mesh(), thickness_under(project, footprint));
            let index = known.models.len();
            let mut copies = NewCopies::new(&*self.repository);
            copies.add(&file.bytes).map_err(while_writing)?;
            let edits = vec![FootprintEdit::AddShape { shape: shape.placed(&places[0]) }];
            let command = Command::EditFootprint { footprint, edits };
            let outcome = self.change(&mut writer, actor, &[command], Some("Add 3D shape".to_owned()))?;
            copies.keep();
            if let Some((name, form)) = file.prepared.get() {
                self.repository.keep_prepared_shape(name, form);
            }
            Ok(PlacedShape { outcome, index, places })
        })
    }

    /// Turns a 3D shape and sets it down on its footprint again, or moves it to the next place (A564, A565), as one undo
    /// step. Its scale stays.
    pub fn turn_shape(&self, request: ShapeTurn) -> Result<PlacedShape, SessionError> {
        let ShapeTurn { actor, base_revision, footprint, index, about } = request;
        logged(actor, "turn a 3D shape", || {
            let loader = &self.workshop.loader;
            let shape = shape_at(&self.begin(actor, base_revision)?.model.project, footprint, index)?.clone();
            let goes_first = loader.change();
            // Nobody has to wait for it. By the time the change begins it is there.
            loader.shapes().picture(&shape)?;
            drop(goes_first);

            let mut writer = self.begin(actor, base_revision)?;
            let project = &writer.model.project;
            let shape = shape_at(project, footprint, index)?;
            let picture = loader.shapes().picture(shape)?;
            let known = project.catalog().footprint(footprint)?;
            let (now, thickness) = (shape.place(), thickness_under(project, footprint));
            let scaled = |place: ShapePlace| ShapePlace { scale: now.scale, ..place };
            let mut places: Vec<_> = places(known, picture.mesh(), thickness).into_iter().map(scaled).collect();
            let label = match about {
                Some(about) => {
                    let turned = scaled(place_turned(known, picture.mesh(), thickness, now.rotation, about));
                    places.retain(|place| *place != turned);
                    places.insert(0, turned);
                    "Turn 3D shape"
                }
                None => {
                    let next = places.iter().position(|place| *place == now).map_or(0, |at| (at + 1) % places.len());
                    places.rotate_left(next);
                    "Move 3D shape"
                }
            };
            let edits = vec![FootprintEdit::PlaceShape { index, place: places[0] }];
            let command = Command::EditFootprint { footprint, edits };
            let outcome = self.change(&mut writer, actor, &[command], Some(label.to_owned()))?;
            Ok(PlacedShape { outcome, index, places })
        })
    }
}

fn shape_at(project: &Project, footprint: FootprintId, index: usize) -> Result<&ComponentModel, SessionError> {
    let shape = project.catalog().footprint(footprint)?.models.get(index);
    shape.ok_or_else(|| DocError::NotFound { what: "3D shape", id: index.to_string() }.into())
}

/// Of the board that the footprint is on, because a shape can go below it.
fn thickness_under(project: &Project, footprint: FootprintId) -> Length {
    let components = project.circuits.iter().flat_map(|circuit| &circuit.components);
    let users: Vec<_> = components.filter(|user| user.footprint == Some(footprint)).map(|user| user.id).collect();
    let is_on = |board: &&Arc<Board>| {
        users.iter().any(|user| board.placement(*user).is_some())
            || board.loose.iter().any(|loose| loose.footprint == footprint)
    };
    project.boards.iter().find(is_on).map_or(Board::USUAL_THICKNESS, |board| board.thickness)
}
