//! What circuits and boards name in other documents. A file may hold links that lead nowhere (A168), a change may
//! not bring in new ones.

use allsmith_doc_checks::{Check, DocError, not_found};
use allsmith_ids::{ComponentId, FootprintId, LooseId, SupplyId, SymbolId};

use crate::{Board, Catalog, Circuit, Component};

/// Something that stays where it is, although the project lacks what it names.
#[derive(Debug, Clone, PartialEq)]
pub struct BrokenLink {
    pub of: LinkOwner,
    /// Says what is missing.
    pub reason: DocError,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LinkOwner {
    Component(ComponentId),
    Supply(SupplyId),
    /// The board itself, whose circuit is missing.
    Board,
    /// The place of a component on the board.
    Placement(ComponentId),
    Loose(LooseId),
}

pub fn broken_circuit_links(circuit: &Circuit, catalog: Catalog) -> Vec<BrokenLink> {
    let components = circuit.components.iter().flat_map(|component| {
        let of = LinkOwner::Component(component.id);
        let parts = [
            no_symbol(catalog, component.symbol),
            component.footprint.and_then(|id| no_footprint(catalog, id)),
            component.simulation_model().and_then(|id| catalog.simulation_model(id).err()),
        ];
        parts.into_iter().flatten().map(move |reason| BrokenLink { of, reason })
    });
    let supplies = circuit.pages.iter().flat_map(|page| &page.supplies).filter_map(|supply| {
        let reason = no_symbol(catalog, supply.symbol)?;
        Some(BrokenLink { of: LinkOwner::Supply(supply.id), reason })
    });
    components.chain(supplies).collect()
}

/// `circuit` is the one of the board, if the project has it.
pub fn broken_board_links(board: &Board, circuit: Option<&Circuit>, catalog: Catalog) -> Vec<BrokenLink> {
    let mut broken = Vec::new();
    match (board.circuit, circuit) {
        (Some(id), None) => broken.push(BrokenLink { of: LinkOwner::Board, reason: not_found::<Circuit>(id) }),
        _ => {
            let ids = board.placements.iter().map(|placement| placement.component);
            let lost = ids.filter(|id| circuit.and_then(|circuit| circuit.component(*id)).is_none());
            broken
                .extend(lost.map(|id| BrokenLink { of: LinkOwner::Placement(id), reason: not_found::<Component>(id) }));
        }
    }
    broken.extend(board.loose.iter().filter_map(|loose| {
        let reason = no_footprint(catalog, loose.footprint)?;
        Some(BrokenLink { of: LinkOwner::Loose(loose.id), reason })
    }));
    broken
}

pub fn circuit_links(circuit: &Circuit, catalog: Catalog) -> Check {
    none(broken_circuit_links(circuit, catalog))
}

pub fn board_links(board: &Board, circuit: Option<&Circuit>, catalog: Catalog) -> Check {
    none(broken_board_links(board, circuit, catalog))
}

fn none(broken: Vec<BrokenLink>) -> Check {
    broken.into_iter().next().map_or(Ok(()), |link| Err(link.reason))
}

fn no_symbol(catalog: Catalog, id: SymbolId) -> Option<DocError> {
    catalog.symbol(id).err()
}

fn no_footprint(catalog: Catalog, id: FootprintId) -> Option<DocError> {
    catalog.footprint(id).err()
}
