//! What still lacks a place or a connection.

use allsmith_electronics_state::{BoardItem, BoardRule};

use crate::{
    findings::{Finding, Findings},
    ground::Ground,
};

pub fn check(ground: &Ground, findings: &mut Findings) {
    for footprint in ground.state.footprints.iter().filter(|footprint| !footprint.is_placed) {
        findings.add(BoardRule::NotPlaced, || Finding {
            items: vec![BoardItem::Footprint(footprint.owner)],
            at: footprint.at,
            layer: None,
            sizes: None,
            text: format!("{} has no place on the board", ground.component(footprint.owner)),
        });
    }
    for open in &ground.state.open_connections {
        findings.add(BoardRule::UnconnectedItems, || {
            let [from, to] = open.items.map(|item| ground.name(item, Some(&open.net)));
            Finding {
                items: open.items.to_vec(),
                at: open.from,
                layer: None,
                sizes: None,
                text: format!("{from} still has to be connected to {to}"),
            }
        });
    }
}
