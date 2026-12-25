use allsmith_electronics_model::{Board, BoardOutline, Circuit, Footprint, Symbol, check};

use super::values::{Check, Within, ensure, invalid, unused_id};
use crate::{
    DocError, FeatureKind, FootprintId, Project, SymbolId,
    lookup::{find, not_found},
};

pub(super) fn new_circuit(project: &Project, circuit: &Circuit) -> Check {
    unused_id("id", &project.circuits, circuit.id)?;
    check::circuit(circuit)?;
    check::circuit_links(circuit, project.catalog())
}

pub(super) fn new_board(project: &Project, board: &Board) -> Check {
    unused_id("id", &project.boards, board.id)?;
    check::board(board)?;
    outline(project, &board.outline).within("outline")?;
    let circuit = match board.circuit {
        None => None,
        Some(id) if project.board_of(id).is_some() => {
            return Err(invalid("circuit", "has a board already"));
        }
        Some(id) => Some(project.circuit(id).ok_or_else(|| not_found::<Circuit>(id))?),
    };
    check::board_links(board, circuit.map(AsRef::as_ref), project.catalog())
}

/// What a board is to follow has to be there. Once it follows a sketch, that can still be deleted (A168).
pub(crate) fn outline(project: &Project, outline: &BoardOutline) -> Check {
    let BoardOutline::Sketch { part, sketch } = outline else { return Ok(()) };
    let feature = find(&find(&project.parts, *part)?.features, *sketch)?;
    ensure(matches!(feature.kind, FeatureKind::Sketch { .. }), "sketch", "must be a sketch")
}

pub(super) fn new_symbol(project: &Project, symbol: &Symbol) -> Check {
    unused_id("id", &project.symbols, symbol.id)?;
    check::symbol(symbol)
}

pub(super) fn new_footprint(project: &Project, footprint: &Footprint) -> Check {
    unused_id("id", &project.footprints, footprint.id)?;
    check::footprint(footprint)
}

pub(super) fn unused_symbol(project: &Project, id: SymbolId) -> Check {
    find(&project.symbols, id)?;
    let components = project.circuits.iter().flat_map(|circuit| &circuit.components);
    let pages = project.circuits.iter().flat_map(|circuit| &circuit.pages);
    let supplies = pages.flat_map(|page| &page.supplies).filter(|supply| supply.symbol == id);
    let by = components
        .filter(|component| component.symbol == id)
        .map(|component| component.reference.clone())
        .chain(supplies.map(|supply| supply.net.to_string()));
    not_in_use("symbol", by)
}

pub(super) fn unused_footprint(project: &Project, id: FootprintId) -> Check {
    find(&project.footprints, id)?;
    let components = project.circuits.iter().flat_map(|circuit| &circuit.components);
    let loose = project.boards.iter().flat_map(|board| &board.loose).filter(|loose| loose.footprint == id);
    let by = components
        .filter(|component| component.footprint == Some(id))
        .map(|component| component.reference.clone())
        .chain(loose.map(|loose| loose.reference.clone()));
    not_in_use("footprint", by)
}

/// Enough to find them. A project can hold thousands.
const NAMED_USERS: usize = 20;

fn not_in_use(what: &'static str, by: impl Iterator<Item = String>) -> Check {
    let mut by: Vec<String> = by.take(NAMED_USERS + 1).collect();
    if by.is_empty() {
        return Ok(());
    }
    if by.len() > NAMED_USERS {
        by[NAMED_USERS] = "others".to_owned();
    }
    Err(DocError::InUse { what, by })
}
