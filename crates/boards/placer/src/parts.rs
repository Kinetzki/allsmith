use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

use allsmith_electronics_model::{Bounds, Footprint, Frame, Layer, NetName, Point, Side, Turn};
use allsmith_electronics_state::PlacedFootprint;

use crate::{
    connectors::{Front, front},
    cover::Edge,
    rooms::{outlines, rooms},
    seats::Seat,
    strips::{Strip, strips, surface},
};

/// A component that gets a place.
pub struct Part {
    pub placed: Arc<PlacedFootprint>,
    /// Those with the same footprint on the same side have the same number.
    pub kind: usize,
    pub pins: usize,
    pub is_chip: bool,
    /// Without repetition.
    pub nets: Vec<NetName>,
    /// For each number of quarter turns.
    pub poses: [Pose; 4],
    pub front: Option<Front>,
    /// Where it can stand at the edge of the board. Without any it stands anywhere.
    pub seats: Vec<Seat>,
    /// Its share of the distance to its neighbours, which is made smaller where there is little room.
    pub air: i64,
}

/// A component in one of its four angles, seen from its origin.
pub struct Pose {
    /// What it takes up on the front and on the back of the board.
    pub rooms: [Vec<Bounds>; 2],
    /// Around all of that.
    pub bounds: Bounds,
    pub strips: Vec<Strip>,
    /// Around all pads and holes.
    pub pads: Option<Bounds>,
    /// The middles of the pads on each net.
    pub spots: Vec<Vec<Point>>,
    /// Around them.
    pub reach: Vec<Bounds>,
}

/// Tracks have to pass between components: one or two beside small ones, more beside those with many pins. This is
/// about the least that KiCad's demo boards leave, where half of the small parts are nearer than 0.4 mm to each other.
const LEAST_AIR: i64 = 400_000;
const AIR_PER_PIN: i64 = 10_000;
const SMALL_PINS: i64 = 8;
const MOST_AIR: i64 = 1_000_000;

fn air(pins: usize) -> i64 {
    let beyond = (pins as i64 - SMALL_PINS).max(0);
    (LEAST_AIR + beyond * AIR_PER_PIN).min(MOST_AIR)
}

/// In the order in which people count them, so that the order in the board's document does not matter.
pub fn parts(footprints: &[Arc<PlacedFootprint>]) -> Vec<Part> {
    let mut footprints = footprints.to_vec();
    footprints.sort_by_cached_key(|placed| by_reference(placed));
    let mut kinds: BTreeMap<_, usize> = BTreeMap::new();
    let parts = footprints.into_iter().map(|placed| {
        let count = kinds.len();
        let kind = *kinds.entry((placed.footprint.id, placed.side == Side::Back)).or_insert(count);
        part(placed, kind)
    });
    parts.collect()
}

pub fn by_reference(placed: &PlacedFootprint) -> impl Ord + use<> {
    (natural(&placed.reference), placed.owner)
}

/// Letters first, then the number: R2 comes before R10.
fn natural(reference: &str) -> (String, u64, String) {
    let letters: String = reference.chars().take_while(|letter| !letter.is_ascii_digit()).collect();
    let number: String = reference.chars().skip_while(|letter| !letter.is_ascii_digit()).collect();
    let digits: String = number.chars().take_while(char::is_ascii_digit).collect();
    (letters, digits.parse().unwrap_or(0), number)
}

fn part(placed: Arc<PlacedFootprint>, kind: usize) -> Part {
    let mut spots: BTreeMap<&NetName, Vec<Point>> = BTreeMap::new();
    for (pad, net) in placed.footprint.pads.iter().zip(&placed.nets) {
        if let Some(net) = net {
            spots.entry(net).or_default().push(pad.at);
        }
    }
    let pins = pins(&placed.footprint);
    let strips = strips(&placed);
    let outlines = outlines(&placed.footprint, &strips);
    let spots: Vec<(&NetName, Vec<Point>)> = spots.into_iter().collect();
    let turns = [Turn::None, Turn::Quarter, Turn::Half, Turn::ThreeQuarters];
    let poses = turns.map(|turn| pose(&placed, turn, &strips, &outlines, &spots));
    let nets = spots.into_iter().map(|(net, _)| net.clone()).collect();
    let front = front(&placed, pins).filter(|_| !has_edge_lines(&placed));
    let is_chip = is_chip(&placed);
    Part { kind, pins, is_chip, nets, poses, front, seats: Vec::new(), air: air(pins) / 2, placed }
}

fn pins(footprint: &Footprint) -> usize {
    let numbers = footprint.pads.iter().map(|pad| pad.number.as_str());
    numbers.filter(|number| !number.is_empty()).collect::<BTreeSet<_>>().len()
}

/// Something that other components serve, but no connector.
pub fn is_chip(placed: &PlacedFootprint) -> bool {
    let pins = pins(&placed.footprint);
    pins >= LEAST_CHIP && front(placed, pins).is_none()
}

/// Single transistors and regulators have fewer pins.
const LEAST_CHIP: usize = 5;

fn pose(
    placed: &PlacedFootprint,
    turn: Turn,
    strips: &[Strip],
    outlines: &[Vec<Vec<Edge>>; 2],
    spots: &[(&NetName, Vec<Point>)],
) -> Pose {
    let turned = PlacedFootprint { at: Point::ORIGIN, angle: turn.into(), ..placed.clone() };
    let frame = turned.frame();
    let rooms = rooms(&turned, outlines);
    let strips: Vec<Strip> =
        strips.iter().map(|strip| Strip { area: moved(strip.area, &frame), ..strip.clone() }).collect();
    let spots: Vec<Vec<Point>> =
        spots.iter().map(|(_, spots)| spots.iter().map(|spot| frame.point(*spot)).collect()).collect();
    let nowhere = Bounds { min: Point::ORIGIN, max: Point::ORIGIN };
    Pose {
        bounds: rooms.iter().flatten().copied().reduce(Bounds::and).unwrap_or(nowhere),
        pads: strips.iter().map(|strip| strip.area).reduce(Bounds::and),
        reach: spots.iter().map(|spots| Bounds::of(spots.iter().copied()).unwrap_or(nowhere)).collect(),
        rooms,
        strips,
        spots,
    }
}

fn moved(bounds: Bounds, frame: &Frame) -> Bounds {
    let corners = [bounds.min, bounds.max].map(|corner| frame.point(corner));
    Bounds::of(corners).unwrap_or(bounds)
}

fn has_edge_lines(placed: &PlacedFootprint) -> bool {
    placed.footprint.drawings.iter().any(|drawing| drawing.layer == Layer::Edge)
}

impl Part {
    /// Holes to screw the board down with belong into its corners.
    pub fn is_mounting_hole(&self) -> bool {
        let source = self.placed.footprint.source.as_ref();
        source.is_some_and(|source| source.library.starts_with("MountingHole"))
    }

    /// With its air, in square millimetres.
    pub fn surface(&self) -> f64 {
        surface(self.poses[0].bounds.grown(self.air))
    }

    /// Of its shorter side, with its air.
    pub fn width(&self) -> i64 {
        let bounds = self.poses[0].bounds;
        bounds.width().min(bounds.height()) + 2 * self.air
    }
}

#[cfg(test)]
mod tests {
    use super::natural;

    #[test]
    fn t_place_01_parts_are_taken_in_the_order_in_which_people_count() {
        let mut references = ["R10", "R2", "C1", "R2A", "", "TP", "7"];
        references.sort_by_cached_key(|reference| natural(reference));
        assert_eq!(references, ["", "7", "C1", "R2", "R2A", "R10", "TP"]);
    }
}
