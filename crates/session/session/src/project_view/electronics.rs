//! Circuits, boards and the parts for them.

use std::sync::Arc;

use allsmith_doc_model::{BoardId, CircuitId};
use allsmith_electronics_model::{LibraryRef, Turn};
use allsmith_electronics_state::{BoardState, CircuitState};
use allsmith_flat_scene::FlatScene;
use allsmith_flat_view as flat_view;
use allsmith_part_library::PartSource;

use super::ProjectView;
use crate::{ElectronicParts, PartPicture, ProjectPart, SceneRequest, SessionError, model::not_found};

impl<'a> ProjectView<'a> {
    pub fn circuit(&self, circuit: CircuitId) -> Result<Arc<CircuitState>, SessionError> {
        self.model().circuit(circuit).cloned()
    }

    /// Its copper areas can still be those of an earlier version.
    pub fn board(&self, board: BoardId) -> Result<Arc<BoardState>, SessionError> {
        self.model().board(board).cloned()
    }

    /// Waits until its copper areas belong to this version.
    pub fn settled_board(&self, board: BoardId) -> Result<Arc<BoardState>, SessionError> {
        self.settle(board)?;
        self.board(board)
    }

    /// Fails as an export of the factory files would, so that nobody picks a file in vain.
    pub fn check_factory_files(&self, board: BoardId) -> Result<(), SessionError> {
        self.model().board_to_make(board, false).map(drop)
    }

    /// Of the library and of the project itself.
    pub fn electronic_parts(&self) -> ElectronicParts<'a> {
        ElectronicParts::new(&self.model().project, &*self.session.library)
    }

    /// A part as it would stand on a page or lie on a board.
    pub fn library_scene(&self, name: &LibraryRef, picture: PartPicture) -> Result<FlatScene, SessionError> {
        let parts = self.electronic_parts();
        Ok(match picture {
            PartPicture::Symbol { unit, turn, mirrored } => {
                flat_view::symbol(&parts.symbol(name)?, unit, turn, mirrored)
            }
            PartPicture::Footprint => flat_view::footprint(&parts.footprint(name)?),
        })
    }

    /// `unit` counts from 1 and means nothing for a footprint.
    pub fn project_part_scene(&self, part: ProjectPart, unit: u16) -> Result<FlatScene, SessionError> {
        let project = &self.model().project;
        match part {
            ProjectPart::Symbol { symbol: id } => {
                let symbol = project.symbols.iter().find(|symbol| symbol.id == id);
                let symbol = symbol.ok_or_else(|| not_found("symbol", id))?;
                Ok(flat_view::symbol(symbol, unit, Turn::default(), false))
            }
            ProjectPart::Footprint { footprint: id } => {
                let footprint = project.footprints.iter().find(|footprint| footprint.id == id);
                Ok(flat_view::footprint(footprint.ok_or_else(|| not_found("footprint", id))?))
            }
        }
    }

    /// A page of a schematic or a board, ready to draw.
    pub fn scene(&self, request: &SceneRequest) -> Result<FlatScene, SessionError> {
        match request {
            SceneRequest::Page { circuit, page } => {
                flat_view::page(self.model().circuit(*circuit)?, *page).ok_or_else(|| not_found("page", page))
            }
            SceneRequest::Board { board, view } => Ok(flat_view::board(self.model().board(*board)?, view)),
        }
    }

    /// The same, after waiting until the copper areas of a board belong to this version.
    pub fn settled_scene(&self, request: &SceneRequest) -> Result<FlatScene, SessionError> {
        if let SceneRequest::Board { board, .. } = request {
            self.settle(*board)?;
        }
        self.scene(request)
    }
}
