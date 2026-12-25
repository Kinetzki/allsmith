//! How far things stay apart. The router knows distances only between classes, and here everything with the same needs
//! has a class of its own.

use std::collections::BTreeSet;

use allsmith_copper_geometry::Clearance;
use allsmith_electronics_model::Minimums;

use crate::{
    grid::{STEP, Um, steps_up},
    ground::Ground,
    labels::Label,
    lists::Lists,
};

/// There is a distance for every pair of classes. A board needs a handful of them, but its file could ask for another
/// one at every pad.
const MOST_VALUES: usize = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// Of an area where something may not lie. Beside it, everything may.
    Nothing,
    /// Of the board's edge and its cut-outs.
    Edge,
    /// Of a hole without copper.
    Hole {
        to_copper: i64,
        /// Only holes that are drilled keep apart from each other.
        is_round: bool,
    },
    Copper(Clearance),
    /// Of the vias that the router lays, with the copper around their holes.
    NewVia {
        usual: i64,
        ring: i64,
    },
}

pub struct Distances {
    minimum: Minimums,
    /// Distances are rounded up to multiples of it, in nanometres.
    unit: i64,
    needs: Vec<Need>,
}

impl Distances {
    pub fn new(ground: &Ground) -> Self {
        let of_shapes = ground.copper.shapes().iter().map(|shape| shape.clearance);
        let clearances = of_shapes.chain(ground.copper.holes().iter().map(|hole| hole.clearance));
        let values: BTreeSet<i64> =
            clearances.flat_map(|clearance| [Some(clearance.usual), clearance.own]).flatten().collect();
        let mut unit = STEP;
        while values.iter().map(|value| rounded_up(*value, unit)).collect::<BTreeSet<_>>().len() > MOST_VALUES {
            unit *= 2;
        }
        Self { minimum: ground.state.board.rules.minimum, unit, needs: Vec::new() }
    }

    pub fn class(&mut self, need: Need) -> Label {
        let up = |value: i64| rounded_up(value, self.unit);
        let need = match need {
            Need::Copper(Clearance { own: Some(own), .. }) => Need::Copper(Clearance { own: Some(up(own)), usual: 0 }),
            Need::Copper(Clearance { own: None, usual }) => Need::Copper(Clearance { own: None, usual: up(usual) }),
            Need::Hole { to_copper, is_round } => Need::Hole { to_copper: up(to_copper), is_round },
            Need::NewVia { usual, ring } => Need::NewVia { usual: up(usual), ring },
            Need::Nothing | Need::Edge => need,
        };
        Label::Distance(position_in(&mut self.needs, need))
    }

    /// One rule for each pair, so that nothing is left to what the router does without one.
    pub fn write(&self, rules: &mut Lists) {
        for (index, need) in self.needs.iter().enumerate() {
            for (earlier, other) in self.needs[..=index].iter().enumerate() {
                let distance = Um(steps_up(self.between(*other, *need)));
                let (earlier, index) = (Label::Distance(earlier), Label::Distance(index));
                rules.add(format_args!("clearance {distance} (type {earlier}_{index})"));
            }
        }
    }

    fn between(&self, a: Need, b: Need) -> i64 {
        match (a.copper(), b.copper()) {
            (Some(a), Some(b)) => a.between(b, self.minimum.clearance.nm()),
            (Some(copper), None) => self.to_copper(b, copper).max(self.to_new_via(b, a)),
            (None, Some(copper)) => self.to_copper(a, copper).max(self.to_new_via(a, b)),
            // Neither of them moves.
            (None, None) => 0,
        }
    }

    fn to_copper(&self, from: Need, copper: Clearance) -> i64 {
        match from {
            Need::Edge => self.minimum.copper_to_edge.nm(),
            Need::Hole { to_copper, .. } => to_copper.max(copper.own.unwrap_or(0)),
            Need::Nothing | Need::Copper(_) | Need::NewVia { .. } => 0,
        }
    }

    /// The router keeps the holes of vias apart from those of pads and other vias, but it does not know that there is a
    /// hole where a pad has no copper.
    fn to_new_via(&self, from: Need, via: Need) -> i64 {
        match (from, via) {
            (Need::Hole { is_round: true, .. }, Need::NewVia { ring, .. }) => self.minimum.hole_to_hole.nm() - ring,
            _ => 0,
        }
    }
}

impl Need {
    fn copper(self) -> Option<Clearance> {
        match self {
            Self::Copper(clearance) => Some(clearance),
            Self::NewVia { usual, .. } => Some(Clearance { own: None, usual }),
            Self::Nothing | Self::Edge | Self::Hole { .. } => None,
        }
    }
}

fn rounded_up(value: i64, unit: i64) -> i64 {
    (value + unit - 1).div_euclid(unit) * unit
}

/// Where it is in the list, at whose end it is put when it is not there yet.
pub fn position_in<T: PartialEq>(list: &mut Vec<T>, item: T) -> usize {
    list.iter().position(|known| *known == item).unwrap_or_else(|| {
        list.push(item);
        list.len() - 1
    })
}
