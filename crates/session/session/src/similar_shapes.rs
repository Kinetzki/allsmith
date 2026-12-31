//! KiCad's 3D shapes of similar footprints, for those that KiCad has no shape for (R83, R88).

use allsmith_board_solid::height_of;
use allsmith_doc_model::{Command, FootprintId};
use allsmith_electronics_model::{ComponentModel, Footprint, FootprintEdit, Length, LibraryRef, ShapeOrigin};
use allsmith_part_library::SimilarPart;

use crate::{
    Actor, ChangeOutcome, ErrorCode, Session, SessionError,
    bodies::is_close,
    error_mapping::while_writing,
    own_shapes::NewFile,
    session::logged,
    shape_files::{NewCopies, is_missing},
};

#[derive(Debug, Clone)]
pub struct SimilarRequest {
    pub actor: Actor,
    /// The revision the caller last read. Required for agents.
    pub base_revision: Option<u64>,
    pub footprints: Vec<FootprintId>,
    /// The footprint of KiCad whose shape stands in. Without one, each gets the shape of a footprint that differs only
    /// in the pad below or in its vias, and those that have no such footprint stay as they are.
    pub like: Option<LibraryRef>,
}

impl Session {
    /// Lets KiCad's shapes of similar footprints stand in, as one undo step. They come in the place of what KiCad does
    /// not have. Nothing changes where they stand in already.
    pub fn use_similar(&self, request: SimilarRequest) -> Result<ChangeOutcome, SessionError> {
        let SimilarRequest { actor, base_revision, footprints, like } = request;
        logged(actor, "use similar 3D shapes", || {
            let project = self.begin(actor, base_revision)?.model.project.clone();
            let mut chosen = Vec::with_capacity(footprints.len());
            for id in footprints {
                let footprint = project.catalog().footprint(id)?;
                let shape = match &like {
                    Some(like) => Some(self.similar_part(footprint, like)?.shape),
                    None => self.shape_of_same_body(footprint)?,
                };
                chosen.extend(shape.map(|shape| (id, shape)));
            }

            let mut writer = self.begin(actor, base_revision)?;
            let mut copies = NewCopies::new(&*self.repository);
            let mut commands = Vec::with_capacity(chosen.len());
            for (footprint, shape) in chosen {
                let known = writer.model.project.catalog().footprint(footprint)?;
                let copy = copies.add(&self.library.shape(&shape.file)?).map_err(while_writing)?;
                let shape = ComponentModel { copy: Some(copy), ..shape };
                if !known.models.contains(&shape) {
                    commands.push(Command::EditFootprint { footprint, edits: self.instead_of_missing(known, shape) });
                }
            }
            let outcome = self.change_if_any(&mut writer, actor, &commands, "Use similar 3D shapes")?;
            copies.keep();
            Ok(outcome)
        })
    }

    pub(crate) fn similar_part(&self, footprint: &Footprint, like: &LibraryRef) -> Result<SimilarPart, SessionError> {
        let found = self.library.similar(footprint)?.into_iter().find(|part| part.name == *like);
        found.ok_or_else(|| {
            let message = format!("KiCad has no 3D shape of {like} that fits on {}", footprint.name);
            SessionError::new(ErrorCode::NotFound, message)
        })
    }

    /// Of a footprint that differs only in the pad below or in its vias, unless it misses the height that somebody has
    /// entered.
    fn shape_of_same_body(&self, footprint: &Footprint) -> Result<Option<ComponentModel>, SessionError> {
        let best = self.library.similar(footprint)?.into_iter().next().filter(|part| part.has_same_body);
        let Some(SimilarPart { shape, .. }) = best else { return Ok(None) };
        let Some(entered) = footprint.height else { return Ok(Some(shape)) };
        Ok(is_close(entered, self.height_of_kicads(&shape)?).then_some(shape))
    }

    /// How far a shape of KiCad stands out from the board.
    pub(crate) fn height_of_kicads(&self, shape: &ComponentModel) -> Result<Length, SessionError> {
        let file = NewFile::new(self.library.shape(&shape.file)?);
        let picture = self.workshop.loader.shapes().read(&file.shape(shape.clone()), &file)?;
        Ok(height_of(shape, picture.mesh()))
    }

    /// One that stands in already goes, and so does the one that KiCad does not have. Others stay.
    fn instead_of_missing(&self, footprint: &Footprint, shape: ComponentModel) -> Vec<FootprintEdit> {
        let is_similar = |known: &ComponentModel| matches!(known.origin, Some(ShapeOrigin::Similar { .. }));
        let models = &footprint.models;
        let old = models.iter().position(is_similar);
        let old = old.or_else(|| models.iter().position(|known| is_missing(&*self.library, known)));
        let removed = old.map(|index| FootprintEdit::RemoveShape { index });
        removed.into_iter().chain([FootprintEdit::AddShape { shape }]).collect()
    }
}
