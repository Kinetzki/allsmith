//! Circuits and boards as a version of the project has them.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_doc_model::{BoardId, CircuitId};
use allsmith_electronics_builder::BoardVersion;
use allsmith_electronics_model::{Board, CopperThickness};
use allsmith_electronics_state::{BoardState, CircuitState, Outline};
use allsmith_fabrication_writer::{FabricationError, JlcpcbCopper, JlcpcbKind, JlcpcbOrder, Weight};

use crate::{
    ChangedItem, CopperToOrder, OrderedCopper, Problem, SessionError, TooFine,
    exchange::{Contents, Data},
    model::{Model, not_found},
    problems::check_can_be_made,
};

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

    /// The files that a manufacturer needs.
    pub fn fabrication(&self, id: BoardId, despite_problems: bool) -> Result<Contents, SessionError> {
        let (board, circuit) = self.board_to_make(id, despite_problems)?;
        let data = Data::File(allsmith_fabrication_writer::package(board, circuit)?);
        Ok(Contents { data, copper: Some(to_order(&board.board, None)), ..Contents::default() })
    }

    /// The files that JLCPCB asks for (D121).
    pub fn jlcpcb_order(&self, id: BoardId, despite_problems: bool) -> Result<JlcpcbOrder, SessionError> {
        let (board, circuit) = self.board_to_make(id, despite_problems)?;
        Ok(allsmith_fabrication_writer::jlcpcb(board, circuit)?)
    }

    /// The parts that the user can leave out of these files (D125).
    pub fn jlcpcb_kinds(&self, id: BoardId, despite_problems: bool) -> Result<Vec<JlcpcbKind>, SessionError> {
        let (board, circuit) = self.board_to_make(id, despite_problems)?;
        Ok(allsmith_fabrication_writer::jlcpcb_kinds(board, circuit))
    }

    /// The files with what the user has to know about them.
    pub fn for_jlcpcb(&self, id: BoardId, despite_problems: bool) -> Result<Contents, SessionError> {
        let JlcpcbOrder { files, without_number, by_hand, copper } = self.jlcpcb_order(id, despite_problems)?;
        let version = self.board_version(id)?;
        let found = version.finer_than(&|layer| copper.least_on(layer));
        let too_fine = TooFine { total: found.total, worst: found.worst.iter().map(Problem::from).collect() };
        let copper = Some(to_order(&version.state().board, Some(copper)));
        Ok(Contents { data: Data::Folder(files), without_number, by_hand, copper, too_fine, ..Contents::default() })
    }

    /// The board and its circuit, unless something speaks against making them.
    pub fn board_to_make(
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

/// JLCPCB sells copper by its weight, everyone else is told how thick it has to be (D123).
fn to_order(board: &Board, jlcpcb: Option<JlcpcbCopper>) -> CopperToOrder {
    let CopperThickness { outer, inner } = board.copper_thickness;
    let ordered = |thickness, weight: Option<Weight>| OrderedCopper {
        thickness,
        ounces: weight.and_then(|weight| weight.ounces),
    };
    CopperToOrder {
        outer: ordered(outer, jlcpcb.map(|copper| copper.outer)),
        inner: (board.copper_layers > 2).then(|| ordered(inner, jlcpcb.and_then(|copper| copper.inner))),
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
    let models = |model: &Model| by_id(&model.project.simulation_models, |model| model.id);
    let models = differing(&models(before), &models(after)).into_iter().map(ChangedItem::SimulationModel);
    circuits.chain(boards).chain(symbols).chain(footprints).chain(models).collect()
}

fn by_id<K: Ord, T>(items: &[Arc<T>], id: impl Fn(&T) -> K) -> BTreeMap<K, Arc<T>> {
    items.iter().map(|item| (id(item), Arc::clone(item))).collect()
}

/// Whatever a change leaves alone stays the same `Arc`.
fn differing<K: Ord + Copy, T>(old: &BTreeMap<K, Arc<T>>, new: &BTreeMap<K, Arc<T>>) -> Vec<K> {
    let is_same = |id: &K| matches!((old.get(id), new.get(id)), (Some(old), Some(new)) if Arc::ptr_eq(old, new));
    old.keys().chain(new.keys()).filter(|id| !is_same(id)).copied().collect()
}
