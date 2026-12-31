//! Names of nets and parts in the files of a project, and of the project itself.

use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_electronics_model::{Footprint, FootprintId, NetName, SymbolId};
use allsmith_electronics_state::{BoardState, CircuitState};

use super::{
    file_names::{NAMELESS_PART, Taken, file_name, part_file_name},
    nets::NetNames,
    shapes::ShapeFolder,
};
use crate::{escapes, left_out::LeftOuts};

/// For a project that is called nothing that a file can be called.
const NAMELESS: &str = "Project";
/// What is listed for names that become others.
pub(super) const OTHER_FOOTPRINTS: &str = "names of footprints that KiCad cannot tell apart or write";
pub(super) const OTHER_SYMBOLS: &str = "names of symbols that KiCad cannot tell apart or write";

/// What everything is called in the files of a project.
pub(super) struct Names {
    /// Of the project, of its files without their endings, and of its library.
    pub project: String,
    pub nets: NetNames,
    pub shapes: ShapeFolder,
    footprints: BTreeMap<FootprintId, String>,
    symbols: BTreeMap<SymbolId, String>,
}

impl Names {
    pub fn new(
        project: &str,
        circuit: Option<&CircuitState>,
        board: Option<&BoardState>,
        footprints: &[&Footprint],
    ) -> Self {
        let project = file_name(project, NAMELESS);
        let shapes = ShapeFolder::for_all(format!("${{KIPRJMOD}}/{project}.3dshapes"), footprints);
        let footprints = footprints.iter().map(|part| (part.id, part_file_name(&part.name)));
        let symbols = circuit.into_iter().flat_map(|state| state.symbols.values());
        let symbols = symbols.map(|part| (part.id, symbol_name(&part.name)));
        Self {
            project,
            nets: NetNames::new(named_nets(circuit, board)),
            shapes,
            footprints: without_doubles(footprints),
            symbols: without_doubles(symbols),
        }
    }

    /// Such as `Blinker:R_0603`.
    pub fn footprint(&self, id: FootprintId) -> String {
        self.in_library(self.footprints.get(&id))
    }

    /// None for one that the project does not have.
    pub fn known_footprint(&self, id: FootprintId) -> Option<String> {
        self.footprints.contains_key(&id).then(|| self.footprint(id))
    }

    /// Without the library, which is also the name of its file.
    pub fn footprint_in_library(&self, id: FootprintId) -> &str {
        self.footprints.get(&id).map_or(NAMELESS_PART, String::as_str)
    }

    pub fn symbol(&self, id: SymbolId) -> String {
        self.in_library(self.symbols.get(&id))
    }

    pub fn symbol_in_library(&self, id: SymbolId) -> &str {
        self.symbols.get(&id).map_or(NAMELESS_PART, String::as_str)
    }

    fn in_library(&self, name: Option<&String>) -> String {
        format!("{}:{}", self.project, name.map_or(NAMELESS_PART, String::as_str))
    }
}

/// Lists the names that KiCad cannot hold.
pub(super) fn note_changes(
    names: &Names,
    circuit: Option<&CircuitState>,
    footprints: &[&Footprint],
    file: &str,
) -> LeftOuts {
    let mut left_out = LeftOuts::default();
    let mut add = |what: &str, count: usize| (0..count).for_each(|_| left_out.add_unwritten(what, file));
    add("names of nets that mean something else in KiCad", names.nets.replaced());
    let footprints = footprints.iter().filter(|part| is_changed(names.footprint_in_library(part.id), &part.name));
    add(OTHER_FOOTPRINTS, footprints.count());
    let symbols = circuit.into_iter().flat_map(|state| state.symbols.values());
    let symbols = symbols.filter(|part| is_changed(names.symbol_in_library(part.id), &part.name));
    add(OTHER_SYMBOLS, symbols.count());
    left_out
}

/// Those of the project and those on its board, each once, in the order of their ids.
pub(super) fn all_footprints<'s>(
    of_project: &'s [Arc<Footprint>],
    board: Option<&'s BoardState>,
) -> Vec<&'s Footprint> {
    let on_board = board.into_iter().flat_map(|state| &state.footprints).map(|placed| &placed.footprint);
    let parts: BTreeMap<FootprintId, &Footprint> =
        of_project.iter().chain(on_board).map(|part| (part.id, &**part)).collect();
    parts.into_values().collect()
}

/// The names of the others are made up in KiCad just as they are here (A119).
fn named_nets<'s>(circuit: Option<&'s CircuitState>, board: Option<&'s BoardState>) -> BTreeSet<&'s NetName> {
    let of_circuit = circuit.into_iter().flat_map(|state| state.netlist.nets()).filter(|net| net.is_named);
    let on_board = board.into_iter().flat_map(|state| {
        let pads = state.footprints.iter().flat_map(|placed| placed.nets.iter().flatten());
        state.board.nets().chain(pads)
    });
    let is_made_up = |net: &&NetName| {
        let known = circuit.and_then(|state| state.netlist.net(net));
        known.is_some_and(|net| !net.is_named)
    };
    of_circuit.map(|net| &net.name).chain(on_board.filter(|net| !is_made_up(net))).collect()
}

fn without_doubles<Id: Ord>(names: impl Iterator<Item = (Id, String)>) -> BTreeMap<Id, String> {
    let mut taken = Taken::default();
    names.map(|(id, name)| (id, taken.free(name))).collect()
}

/// How a library calls a symbol: with names in braces for what KiCad allows in no such name.
pub(super) fn symbol_name(name: &str) -> String {
    escapes::with_named_ends(&escapes::written_item_name(name)).into_owned()
}

/// Whether KiCad has something else for the name of a part when this stands in its file.
pub(super) fn is_changed(written: &str, name: &str) -> bool {
    escapes::item_name(written) != name
}
