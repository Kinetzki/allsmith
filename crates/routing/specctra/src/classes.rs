//! How wide the router lays the tracks of each net, with which vias, and how far from other nets.

use std::{collections::BTreeMap, fmt::Write};

use allsmith_copper_geometry::Clearance;
use allsmith_electronics_model::{NetClass, NetName};

use crate::{
    distances::{Distances, Need, position_in},
    grid::{Um, steps_up},
    ground::Ground,
    labels::Label,
    lists::Lists,
};

/// In nanometres.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViaKind {
    pub diameter: i64,
    pub hole: i64,
}

pub struct Classes {
    pub vias: Vec<ViaKind>,
    /// Each kind of via with its distances.
    uses: Vec<(usize, Label)>,
    /// The nets with the same width, distances and vias.
    nets: BTreeMap<(i64, Label, usize), Vec<usize>>,
}

impl Classes {
    pub fn new(ground: &Ground, nets: &[NetName], distances: &mut Distances) -> Self {
        let mut classes = Self { vias: Vec::new(), uses: Vec::new(), nets: BTreeMap::new() };
        for (index, net) in nets.iter().enumerate() {
            let class = ground.state.board.rules.class_of(Some(net));
            let kind = via_kind(ground, class);
            let usual = ground.copper.clearance_of(Some(net)).usual;
            let ring = (kind.diameter - kind.hole) / 2;
            let via = position_in(&mut classes.vias, kind);
            let used = (via, distances.class(Need::NewVia { usual, ring }));
            let used = position_in(&mut classes.uses, used);
            let distance = distances.class(Need::Copper(Clearance { own: None, usual }));
            classes.nets.entry((track_width(ground, class), distance, used)).or_default().push(index);
        }
        classes
    }

    /// The shapes of the vias, with copper on all layers.
    pub fn write_vias(&self, library: &mut Lists, layer_count: usize) {
        for (index, via) in self.vias.iter().enumerate() {
            library.around(format_args!("padstack {}", Label::Via(index)), |padstack| {
                for layer in (0..layer_count).map(Label::Layer) {
                    padstack.add(format_args!("shape (circle {layer} {} 0 0)", Um(steps_up(via.diameter))));
                }
                padstack.add("attach off");
                padstack.add(format_args!("freerouting_drill_diameter {}", Um(steps_up(via.hole))));
            });
        }
    }

    pub fn write_rules(&self, network: &mut Lists) {
        for (index, (via, distance)) in self.uses.iter().enumerate() {
            network.add(format_args!("via {} {} {distance}", Label::ViaUse(index), Label::Via(*via)));
        }
        for index in 0..self.uses.len() {
            network.add(format_args!("via_rule {} {}", Label::ViaRule(index), Label::ViaUse(index)));
        }
        for (index, ((width, distance, used), nets)) in self.nets.iter().enumerate() {
            let mut names = String::new();
            for net in nets {
                let _ = write!(names, " {}", Label::Net(*net));
            }
            network.around(format_args!("class {}{names}", Label::NetClass(index)), |class| {
                class.add(format_args!("clearance_class {distance}"));
                class.add(format_args!("via_rule {}", Label::ViaRule(*used)));
                class.add(format_args!("rule (width {})", Um(steps_up(*width))));
            });
        }
    }
}

/// Classes can ask for less than the board allows, and what is too narrow would be thrown away afterwards.
pub fn track_width(ground: &Ground, class: &NetClass) -> i64 {
    class.track_width.max(ground.state.board.rules.minimum.track_width).nm()
}

fn via_kind(ground: &Ground, class: &NetClass) -> ViaKind {
    let minimum = &ground.state.board.rules.minimum;
    let hole = class.via_hole.max(minimum.hole).nm();
    let diameter = class.via_diameter.max(minimum.via_diameter).nm().max(hole + 2 * minimum.ring.nm());
    ViaKind { diameter, hole }
}
