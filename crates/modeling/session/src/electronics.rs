//! Questions about circuits and boards.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_doc_model::{BoardId, CircuitId};
use allsmith_electronics_builder::BoardVersion;
use allsmith_electronics_model::{LibraryRef, Turn};
use allsmith_electronics_state::{BoardState, CircuitState, Outline};
use allsmith_fabrication_writer::FabricationError;
use allsmith_flat_scene::FlatScene;
use allsmith_flat_view as flat_view;
use allsmith_part_library::PartSource;

use crate::{
    ChangedItem, PartPicture, ProjectPart, SceneRequest, Session, SessionError,
    model::{Model, not_found},
    problems::check_can_be_made,
};

impl Session {
    pub fn circuit(&self, circuit: CircuitId) -> Result<Arc<CircuitState>, SessionError> {
        self.current.read().model.circuit(circuit).cloned()
    }

    pub fn board(&self, board: BoardId) -> Result<Arc<BoardState>, SessionError> {
        self.current.read().model.board(board).cloned()
    }

    /// Waits until its copper areas belong to the current version of the board.
    pub fn settled_board(&self, board: BoardId) -> Result<Arc<BoardState>, SessionError> {
        self.current.read().model.settled_board(board).cloned()
    }

    /// Fails as an export of the factory files would, so that nobody picks a file in vain.
    pub fn check_factory_files(&self, board: BoardId) -> Result<(), SessionError> {
        self.current.read().model.board_to_make(board, false).map(drop)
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
        let project = &self.current.read().model.project;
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
        self.current.read().model.scene(request, Model::board)
    }

    /// The same, after waiting until the copper areas of a board belong to its current version.
    pub fn settled_scene(&self, request: &SceneRequest) -> Result<FlatScene, SessionError> {
        self.current.read().model.scene(request, Model::settled_board)
    }
}

/// How complete a board has to be for a question.
pub(crate) type GetBoard = for<'m> fn(&'m Model, BoardId) -> Result<&'m Arc<BoardState>, SessionError>;

impl Model {
    pub fn circuit(&self, id: CircuitId) -> Result<&Arc<CircuitState>, SessionError> {
        self.built.electronics.circuits.get(&id).ok_or_else(|| not_found("circuit", id))
    }

    pub fn board(&self, id: BoardId) -> Result<&Arc<BoardState>, SessionError> {
        Ok(self.board_version(id)?.state())
    }

    pub fn settled_board(&self, id: BoardId) -> Result<&Arc<BoardState>, SessionError> {
        self.settle(id, &|| true)?;
        self.board(id)
    }

    /// Works out what is missing, unless nobody wants it any longer.
    pub fn settle(&self, id: BoardId, is_wanted: &(dyn Fn() -> bool + Sync)) -> Result<(), SessionError> {
        self.board_version(id)?.settle(is_wanted);
        Ok(())
    }

    pub fn board_version(&self, id: BoardId) -> Result<&BoardVersion, SessionError> {
        let version = self.built.electronics.boards.get(&id).ok_or_else(|| not_found("board", id))?;
        Ok(version)
    }

    fn scene(&self, request: &SceneRequest, board: GetBoard) -> Result<FlatScene, SessionError> {
        match request {
            SceneRequest::Page { circuit, page } => {
                flat_view::page(self.circuit(*circuit)?, *page).ok_or_else(|| not_found("page", page))
            }
            SceneRequest::Board { board: id, view } => Ok(flat_view::board(board(self, *id)?, view)),
        }
    }

    /// The files that a manufacturer needs.
    pub fn fabrication(&self, id: BoardId, despite_problems: bool) -> Result<Vec<u8>, SessionError> {
        let (board, circuit) = self.board_to_make(id, despite_problems)?;
        Ok(allsmith_fabrication_writer::package(board, circuit)?)
    }

    /// The board and its circuit, unless something speaks against making them.
    fn board_to_make(
        &self,
        id: BoardId,
        despite_problems: bool,
    ) -> Result<(&BoardState, Option<&CircuitState>), SessionError> {
        let board = self.settled_board(id)?;
        let circuit = board.board.circuit.and_then(|id| self.built.electronics.circuits.get(&id)).map(AsRef::as_ref);
        // Nobody can want such files, whatever else they accept.
        if let Outline::Missing { reason } = &board.outline {
            return Err(FabricationError::NoOutline { reason: reason.clone() }.into());
        }
        if !despite_problems {
            check_can_be_made(board, circuit)?;
        }
        Ok((board, circuit))
    }
}

/// What differs, including things that exist on one side only.
pub(crate) fn changes(before: &Model, after: &Model) -> Vec<ChangedItem> {
    let (old, new) = (&before.built.electronics, &after.built.electronics);
    let circuits = differing(&old.circuits, &new.circuits).into_iter().map(ChangedItem::Circuit);
    let boards = differing(&old.boards, &new.boards).into_iter().map(ChangedItem::Board);
    let symbols = |model: &Model| by_id(&model.project.symbols, |symbol| symbol.id);
    let symbols = differing(&symbols(before), &symbols(after)).into_iter().map(ChangedItem::Symbol);
    let footprints = |model: &Model| by_id(&model.project.footprints, |footprint| footprint.id);
    let footprints = differing(&footprints(before), &footprints(after)).into_iter().map(ChangedItem::Footprint);
    circuits.chain(boards).chain(symbols).chain(footprints).collect()
}

fn by_id<K: Ord, T>(items: &[Arc<T>], id: impl Fn(&T) -> K) -> BTreeMap<K, Arc<T>> {
    items.iter().map(|item| (id(item), Arc::clone(item))).collect()
}

/// Whatever a change leaves alone stays the same `Arc`.
fn differing<K: Ord + Copy, T>(old: &BTreeMap<K, Arc<T>>, new: &BTreeMap<K, Arc<T>>) -> Vec<K> {
    let is_same = |id: &K| matches!((old.get(id), new.get(id)), (Some(old), Some(new)) if Arc::ptr_eq(old, new));
    old.keys().chain(new.keys()).filter(|id| !is_same(id)).copied().collect()
}
