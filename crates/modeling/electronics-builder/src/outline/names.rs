//! Names for the sides of an edge that comes from no sketch.

use std::collections::HashMap;

use allsmith_doc_model::EntityId;
use allsmith_electronics_model::Point;
use allsmith_electronics_state::{BoardItem, FootprintOwner};
use sha2::{Digest, Sha256};

/// Joints and dimensions are saved with these names, so they must stay the same from release to release. A name follows
/// from where its side lies: what stays in its place keeps its name, and what was changed does not pass as the old one.
/// In a footprint the place on the footprint counts, so that its sides keep their names when it moves.
#[derive(Default)]
pub struct Names {
    used: HashMap<[u8; 32], u32>,
}

impl Names {
    /// The name of the side of this kind that these points define, in whichever order they are given.
    pub fn of(&mut self, owner: Option<FootprintOwner>, kind: &str, points: &[Point]) -> EntityId {
        let backwards: Vec<Point> = points.iter().rev().copied().collect();
        let points = points.min(backwards.as_slice());
        let mut text = owner.map(|owner| BoardItem::Footprint(owner).to_string()).unwrap_or_default();
        text += "/";
        text += kind;
        for point in points {
            text += &format!("/{},{}", point.x, point.y);
        }
        let place: [u8; 32] = Sha256::digest(text.as_bytes()).into();
        let count = self.used.entry(place).or_default();
        *count += 1;
        let digest: [u8; 32] = Sha256::digest(format!("{text}/{count}")).into();
        EntityId(uuid::Uuid::from_bytes(std::array::from_fn(|byte| digest[byte])))
    }
}
