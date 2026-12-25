use std::collections::{BTreeMap, HashMap};

use allsmith_electronics_model::{Wire, WireId};
use allsmith_electronics_state::CircuitRule;

use crate::{
    drawing::{End, Place},
    findings::{Finding, Findings},
    survey::Survey,
    words,
};

/// Wires that connect nothing, and those of a net that have a loose end.
pub fn check(survey: &Survey, findings: &mut Findings) {
    let mut floating = Vec::new();
    for (page, sheet) in survey.state.circuit.pages.iter().enumerate() {
        for wire in &sheet.wires {
            let Some(net) = survey.net_of_wire(wire) else {
                floating.push((page, &**wire));
                continue;
            };
            let ends = [(page, wire.from), (page, wire.to)];
            let Some(loose) = ends.into_iter().find(|place| is_loose(survey, *place, wire)) else { continue };
            findings.warning(CircuitRule::UnconnectedWireEndpoint, || Finding {
                items: vec![survey.item(End::Wire(page, wire))],
                place: survey.on_page(loose),
                text: format!("{} ends without a connection", words::wire(Some(net))),
            });
        }
    }
    for wires in hanging_together(survey, &floating) {
        findings.error(CircuitRule::WireDangling, || Finding {
            items: wires.iter().map(|(page, wire)| survey.item(End::Wire(*page, wire))).collect(),
            place: wires.first().map_or_else(Default::default, |(page, wire)| survey.place_of(End::Wire(*page, wire))),
            text: match wires.len() {
                1 => "a wire is not connected to anything".to_owned(),
                count => format!("{count} wires are connected with each other, but with nothing else"),
            },
        });
    }
}

fn is_loose(survey: &Survey, place: Place, wire: &Wire) -> bool {
    let is_alone = survey.drawing.at(place).all(|end| matches!(end, End::Wire(_, other) if other.id == wire.id));
    is_alone && survey.drawing.over(place).next().is_none()
}

type OnPage<'a> = (usize, &'a Wire);

/// Those that hang together are one mistake. Each group comes in the order of the document.
fn hanging_together<'a>(survey: &Survey, wires: &[OnPage<'a>]) -> Vec<Vec<OnPage<'a>>> {
    let indexes: HashMap<WireId, usize> = wires.iter().enumerate().map(|(index, (_, wire))| (wire.id, index)).collect();
    // Each names one that it hangs together with. The first of a group names itself.
    let mut before: Vec<usize> = (0..wires.len()).collect();
    for (index, (page, wire)) in wires.iter().enumerate() {
        for place in [(*page, wire.from), (*page, wire.to)] {
            let index_of = |end| match end {
                End::Wire(_, wire) => indexes.get(&wire.id).copied(),
                _ => None,
            };
            let ending = survey.drawing.at(place).find_map(index_of);
            for other in ending.into_iter().chain(survey.drawing.over(place).filter_map(index_of)) {
                let (a, b) = (first(&mut before, index), first(&mut before, other));
                before[a.max(b)] = a.min(b);
            }
        }
    }
    let mut groups: BTreeMap<usize, Vec<OnPage>> = BTreeMap::new();
    for (index, wire) in wires.iter().enumerate() {
        groups.entry(first(&mut before, index)).or_default().push(*wire);
    }
    groups.into_values().collect()
}

fn first(before: &mut [usize], mut index: usize) -> usize {
    while before[index] != index {
        before[index] = before[before[index]];
        index = before[index];
    }
    index
}
