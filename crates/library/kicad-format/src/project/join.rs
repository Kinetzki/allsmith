//! Finds out which footprint on the board stands for which component.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::Arc,
};

use allsmith_electronics_model::{
    Component, ComponentId, Footprint, FootprintId, LibraryRef, LooseFootprint, LooseId, NetName, Placement,
};

use super::{Difference, KicadProject, Property};
use crate::{
    board::{BoardFile, Link, NO_VALUE},
    schematic::Schematic,
};

#[cfg(test)]
mod tests;

/// The net at each pad of a component, by the pad's number. `None` where KiCad has none.
pub type PadNets = BTreeMap<ComponentId, BTreeMap<String, Option<NetName>>>;

pub fn join(schematic: Option<Schematic>, board: Option<BoardFile>) -> KicadProject {
    match (schematic, board) {
        (Some(schematic), Some(board)) => together(schematic, board),
        (schematic, board) => {
            let (circuit, symbols, wanted, models) = match schematic {
                Some(Schematic { circuit, symbols, paths: _, footprints, models }) => {
                    (Some(circuit), symbols, footprints, models)
                }
                None => Default::default(),
            };
            let (board, footprints) = board.map(|file| (file.board, file.footprints)).unzip();
            let footprints = footprints.unwrap_or_default();
            let (pads, differences) = (PadNets::new(), Vec::new());
            KicadProject { circuit, board, symbols, footprints, models, pads, wanted, differences }
        }
    }
}

fn together(schematic: Schematic, file: BoardFile) -> KicadProject {
    let owners = owners(&schematic, &file);
    let Schematic { mut circuit, symbols, paths: _, footprints: mut wanted, models } = schematic;
    let BoardFile { mut board, footprints, links } = file;
    board.circuit = Some(circuit.id);

    let by_id: HashMap<FootprintId, &Footprint> = footprints.iter().map(|item| (item.id, item)).collect();
    let mut stands_for: HashMap<ComponentId, Arc<LooseFootprint>> = HashMap::new();
    let mut differences = Vec::new();
    for loose in std::mem::take(&mut board.loose) {
        if let Some(owner) = owners.get(&loose.id) {
            stands_for.insert(*owner, loose);
            continue;
        }
        if !links.get(&loose.id).is_some_and(|link| link.only_on_board) {
            let name = by_id.get(&loose.footprint).map(|footprint| &footprint.name);
            let reference = Some(&loose.reference).filter(|reference| !reference.is_empty()).or(name);
            differences.push(Difference::OnlyOnBoard { reference: reference.cloned().unwrap_or_default() });
        }
        board.loose.push(loose);
    }

    let mut pads = PadNets::new();
    for component in &mut circuit.components {
        let component = Arc::make_mut(component);
        let Some(loose) = stands_for.remove(&component.id) else {
            if component.presence.on_board {
                differences.push(Difference::OnlyInCircuit { reference: component.reference.clone() });
            }
            continue;
        };
        let footprint = by_id.get(&loose.footprint).copied();
        let library = links.get(&loose.id).and_then(|link| link.library.as_ref());
        compare(component, &loose, wanted.remove(&component.id).as_ref(), library, &mut differences);
        pads.insert(component.id, nets_at_pads(&loose, footprint));
        component.footprint = Some(loose.footprint);
        component.presence.on_board = true;
        component.presence.in_bill &= loose.presence.in_bill;
        component.presence.in_placement &= loose.presence.in_placement;
        board.placements.push(Arc::new(placement(component.id, &loose)));
    }
    let (circuit, board) = (Some(circuit), Some(board));
    KicadProject { circuit, board, symbols, footprints, models, pads, wanted, differences }
}

type OwnerOf<'a> = &'a dyn Fn(&LooseFootprint) -> Option<ComponentId>;

/// By KiCad's ids first, then by reference for those that are still without a partner (A189).
fn owners(schematic: &Schematic, file: &BoardFile) -> HashMap<LooseId, ComponentId> {
    let references: HashMap<String, ComponentId> =
        schematic.circuit.components.iter().map(|item| (item.reference.to_lowercase(), item.id)).collect();
    let path = |loose: &LooseFootprint| file.links.get(&loose.id).map(|link: &Link| link.path.as_str());
    let by_path = |loose: &LooseFootprint| path(loose).and_then(|path| schematic.paths.get(path)).copied();
    let by_reference = |loose: &LooseFootprint| references.get(&loose.reference.to_lowercase()).copied();
    let ways: [OwnerOf; 2] = [&by_path, &by_reference];

    let mut owners = HashMap::new();
    let mut taken = BTreeSet::new();
    for way in ways {
        for loose in &file.board.loose {
            if !owners.contains_key(&loose.id)
                && let Some(owner) = way(loose)
                && taken.insert(owner)
            {
                owners.insert(loose.id, owner);
            }
        }
    }
    owners
}

fn compare(
    component: &Component,
    loose: &LooseFootprint,
    named: Option<&LibraryRef>,
    on_board: Option<&LibraryRef>,
    differences: &mut Vec<Difference>,
) {
    let yes_or_no = |is_fitted: bool| if is_fitted { "yes" } else { "no" }.to_owned();
    let name = |name: Option<&LibraryRef>| name.map(LibraryRef::to_string).unwrap_or_default();
    // KiCad has the same text on the board for no value at all.
    let value = Some(&component.value).filter(|value| *value != NO_VALUE).cloned().unwrap_or_default();
    let properties = [
        (Property::Reference, component.reference.clone(), loose.reference.clone()),
        (Property::Value, value, loose.value.clone()),
        (Property::Footprint, name(named), name(on_board)),
        (Property::Fitted, yes_or_no(component.fitted), yes_or_no(loose.fitted)),
    ];
    for (property, circuit, board) in properties {
        if circuit != board {
            let reference = component.reference.clone();
            differences.push(Difference::Property { reference, property, circuit, board });
        }
    }
}

fn nets_at_pads(loose: &LooseFootprint, footprint: Option<&Footprint>) -> BTreeMap<String, Option<NetName>> {
    let pads = footprint.into_iter().flat_map(|footprint| &footprint.pads);
    let numbers = pads.map(|pad| &pad.number).filter(|number| !number.is_empty());
    numbers.map(|number| (number.clone(), loose.pads.get(number).cloned())).collect()
}

fn placement(component: ComponentId, loose: &LooseFootprint) -> Placement {
    Placement {
        component,
        at: loose.at,
        angle: loose.angle,
        side: loose.side,
        locked: loose.locked,
        reference_text: loose.reference_text,
        value_text: loose.value_text,
    }
}
