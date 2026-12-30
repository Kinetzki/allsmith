//! Circuits, boards and the parts for them.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_board_tools::{BoardFigures, Channels, channels, figures};
use allsmith_circuit_drafter::{NewReference, NumberOrder, renumbered};
use allsmith_doc_model::{BoardId, CircuitId, ComponentId};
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

    /// Which components a step that numbers them would call something else.
    pub fn renumbered(
        &self,
        circuit: CircuitId,
        order: NumberOrder,
        only: Option<&BTreeSet<ComponentId>>,
    ) -> Result<Vec<NewReference>, SessionError> {
        Ok(renumbered(&self.model().circuit(circuit)?.circuit, order, only))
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

    /// What there is on it in numbers. Its copper areas do not count, so nobody waits for them.
    pub fn board_figures(&self, board: BoardId) -> Result<BoardFigures, SessionError> {
        let version = self.model().board_version(board)?;
        Ok(figures(version.state(), &version.copper()))
    }

    /// Groups that are wired like these components, so that a board tool can lay them out like these.
    pub fn channels(&self, board: BoardId, components: &[String]) -> Result<Channels, SessionError> {
        let version = self.model().board_version(board)?;
        Ok(channels(version.state(), &version.copper(), components, &|| true)?)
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
