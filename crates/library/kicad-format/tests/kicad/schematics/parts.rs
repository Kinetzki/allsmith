//! Compares what KiCad and we say about each component.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_electronics_model::{Circuit, Component};

use super::netlist::KicadPart;

/// Every difference, with both sides. Components that are not on the board are missing in KiCad's netlist.
pub fn differences(circuit: &Circuit, footprint: &dyn Fn(&Component) -> String, kicad: &[KicadPart]) -> Vec<String> {
    let mut ours: BTreeMap<&str, &Component> = BTreeMap::new();
    for component in circuit.components.iter().filter(|item| item.presence.on_board) {
        ours.insert(&component.reference, component);
    }
    let mut differences = Vec::new();
    for theirs in kicad {
        match ours.remove(theirs.reference.as_str()) {
            Some(component) => {
                let ours = as_in_kicad(component, footprint(component));
                // What KiCad keeps for its simulator has become a model or a source, or says nothing new (A410, A442).
                let mut theirs = theirs.clone();
                theirs.fields.retain(|name, _| !name.starts_with("Sim.") || ours.fields.contains_key(name));
                if ours != theirs {
                    differences.push(format!("KiCad has {theirs:?} and we have {ours:?}"));
                }
            }
            None => differences.push(format!("{} exists for KiCad, but not for us", theirs.reference)),
        }
    }
    differences.extend(ours.keys().map(|reference| format!("{reference} exists for us, but not for KiCad")));
    differences
}

fn as_in_kicad(component: &Component, footprint: String) -> KicadPart {
    let presence = component.presence;
    let marks = [
        (!component.fitted, "dnp"),
        (!presence.in_bill, "exclude_from_bom"),
        (!presence.in_placement, "exclude_from_pos_files"),
    ];
    let marks: BTreeSet<_> = marks.into_iter().filter(|(is_set, _)| *is_set).map(|(_, mark)| mark.to_owned()).collect();
    let value = if component.value.is_empty() { "~" } else { &component.value };
    KicadPart {
        reference: component.reference.clone(),
        value: value.to_owned(),
        footprint,
        fields: component.fields.clone().into_iter().filter(|(_, text)| !matches!(text.as_str(), "" | "~")).collect(),
        marks,
    }
}
