//! Circuits, boards and the parts for them.

use std::sync::Arc;

use allsmith_doc_model::{BoardId, CircuitId};
use allsmith_electronics_model::{LibraryRef, Turn};
use allsmith_electronics_state::{BoardState, CircuitState};
use allsmith_flat_scene::FlatScene;
use allsmith_flat_view as flat_view;
use allsmith_part_library::PartSource;

use super::ProjectView;
use crate::{
    ElectronicParts, JlcpcbKind, PartPicture, ProjectPart, SceneRequest, SessionError, model::not_found,
    own_library::component_of,
};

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

    /// The same for the files for JLCPCB, which a component can keep back, too (A534).
    pub fn check_files_for_jlcpcb(&self, board: BoardId, despite_problems: bool) -> Result<(), SessionError> {
        self.model().jlcpcb_order(board, despite_problems).map(drop)
    }

    /// What JLCPCB can solder, for the user to choose from (D125). A board that cannot be made is refused as in an
    /// export, so that nobody chooses in vain.
    pub fn jlcpcb_kinds(&self, board: BoardId, despite_problems: bool) -> Result<Vec<JlcpcbKind>, SessionError> {
        self.model().jlcpcb_kinds(board, despite_problems)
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
        let symbol = match part {
            ProjectPart::Footprint { footprint } => {
                return Ok(flat_view::footprint(project.catalog().footprint(footprint)?));
            }
            ProjectPart::Symbol { symbol } => symbol,
            ProjectPart::Component { circuit, component } => component_of(project, circuit, component)?.symbol,
        };
        Ok(flat_view::symbol(project.catalog().symbol(symbol)?, unit, Turn::default(), false))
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
