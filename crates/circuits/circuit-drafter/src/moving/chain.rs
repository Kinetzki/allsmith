use std::collections::BTreeSet;

use allsmith_electronics_model::{Point, WireId};

use crate::{
    field::Field,
    touch::{Line, What},
};

/// A chain is not followed further back than this.
const MOST_WIRES: usize = 8;

/// Wires that lead to a point at which something moves, and that can be laid anew because nothing else hangs on them.
#[derive(Debug)]
pub struct Chain {
    /// From where the chain is held to the point at which something moves. Only the latter if no wire can be laid anew.
    pub points: Vec<Point>,
    /// Those that run between the points, in the same order.
    pub wires: Vec<WireId>,
    /// If the chain is held in the middle of a wire, that wire. Its part up to the second point can be laid anew, too.
    pub rest: Option<WireId>,
}

impl Chain {
    /// Leads back from a point through all joints at which nothing but the ends of two wires meet.
    pub fn back_from(field: &Field, moving: &BTreeSet<usize>, at: Point) -> Self {
        let mut chain = Self { points: vec![at], wires: Vec::new(), rest: None };
        let (mut here, mut last) = (at, None);
        while chain.wires.len() < MOST_WIRES {
            let mut there = field.touching(&Line::at(here));
            // At the first point, something moves by nature.
            there.retain(|index| last != Some(*index) && (here != at || !moving.contains(index)));
            let [index] = there[..] else { break };
            let thing = field.thing(index);
            let (What::Wire(id), line) = (thing.what, thing.line) else { break };
            let Some(far) = line.other_end(here) else { break };
            if far == here || !line.is_straight() || moving.contains(&index) {
                break;
            }
            let others = field.touching(&line).into_iter().filter(|other| *other != index);
            let hanging = others.flat_map(|other| line.contacts(&field.thing(other).line));
            let hanging = hanging.filter(|place| *place != here && *place != far);
            if let Some(place) = hanging.min_by_key(|place| (place.x - here.x).abs() + (place.y - here.y).abs()) {
                chain.points.push(place);
                chain.rest = Some(id);
                break;
            }
            chain.points.push(far);
            chain.wires.push(id);
            (here, last) = (far, Some(index));
        }
        chain.points.reverse();
        chain.wires.reverse();
        chain
    }

    /// All wires that it consists of.
    pub fn ids(&self) -> impl Iterator<Item = WireId> {
        self.rest.into_iter().chain(self.wires.iter().copied())
    }
}
