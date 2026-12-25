//! Which components belong at the edge of the board, and which of their sides has to face outwards.
//!
//! Measured over the 8,000 connectors of KiCad's library and its demo boards: a body that reaches further over the
//! pads on one side tells the opening of three quarters of the footprints that are named horizontal, and on the boards
//! this side faces outwards for 30 of 32. For upright ones it says nothing.

use std::cmp::Reverse;

use allsmith_electronics_model::{Bounds, Layer, Pad, Side};
use allsmith_electronics_state::PlacedFootprint;

use crate::rooms::drawn;

/// A side of a footprint or of the board: to the right, up, to the left or down.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Way(pub usize);

impl Way {
    pub const ALL: [Self; 4] = [Self(0), Self(1), Self(2), Self(3)];
    pub const DOWN: Self = Self(3);

    pub fn opposite(self) -> Self {
        self.turned(2)
    }

    /// After so many quarter turns counterclockwise.
    pub fn turned(self, quarters: usize) -> Self {
        Self((self.0 + quarters) % 4)
    }

    /// Where it points for a footprint on this side of the board, seen from the front.
    pub fn on(self, side: Side) -> Self {
        match side {
            Side::Front => self,
            Side::Back => Self((4 - self.0) % 4),
        }
    }

    pub fn is_level(self) -> bool {
        self.0.is_multiple_of(2)
    }

    /// How far something reaches in this direction from the origin.
    pub fn reach(self, bounds: Bounds) -> i64 {
        [bounds.max.x, bounds.max.y, -bounds.min.x, -bounds.min.y][self.0]
    }
}

/// How a component stands at the edge of the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Front {
    /// This side faces outwards, and the edge lies so far from the origin, or further if the pads need it.
    Known(Way, i64),
    /// It has none, so it stands with its long side along the edge.
    Unknown,
}

/// Further than the pads, and further than on the opposite side.
const LEAST_OPENING: i64 = 1_000_000;
/// Headers with fewer pins are mostly jumpers and test points, which stand anywhere.
const LEAST_PINS: usize = 4;

/// None for components that do not belong at the edge.
pub fn front(placed: &PlacedFootprint, pins: usize) -> Option<Front> {
    let footprint = &placed.footprint;
    let library = footprint.source.as_ref().map_or("", |source| source.library.as_str());
    let is_module = library.starts_with("RF_Module");
    let is_named = ["Connector", "TerminalBlock"].iter().any(|start| library.starts_with(start));
    let letters = placed.reference.split(|letter: char| !letter.is_ascii_alphabetic()).next().unwrap_or("");
    if !is_module && !is_named && !["J", "P", "CN", "CON"].contains(&letters) {
        return None;
    }
    let body = drawn(footprint, Layer::Body(Side::Front)).or_else(|| drawn(footprint, Layer::Courtyard(Side::Front)));
    let told = body.filter(|_| !footprint.name.to_lowercase().contains("vertical")).and_then(|body| {
        let way = opening(body, around(footprint.pads.iter().filter(|pad| is_connected(pad)))?);
        // Wires go into terminal blocks from below, as KiCad's library draws them.
        way.or(library.starts_with("TerminalBlock").then_some(Way::DOWN)).map(|way| (way, body))
    });
    match told {
        Some((way, body)) => {
            // What stands out further than the print hangs over the edge, such as the shell of a plug.
            let print = drawn(footprint, Layer::Print(Side::Front)).map_or(i64::MAX, |print| way.reach(print));
            Some(Front::Known(way, print.min(way.reach(body))))
        }
        None if is_module || pins < LEAST_PINS => None,
        None => Some(Front::Unknown),
    }
}

fn opening(body: Bounds, pads: Bounds) -> Option<Way> {
    let over = |way: Way| way.reach(body) - way.reach(pads);
    let way = Way::ALL.into_iter().min_by_key(|way| Reverse(over(*way)))?;
    (over(way) >= LEAST_OPENING && over(way) - over(way.opposite()) >= LEAST_OPENING).then_some(way)
}

/// Not only there to hold the component or to shield it.
fn is_connected(pad: &Pad) -> bool {
    let number = pad.number.as_str();
    let is_numbered =
        |letter: char| number.strip_prefix(letter).is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_digit()));
    !(number.is_empty()
        || ["MP", "SH", "MH"].iter().any(|start| number.starts_with(start))
        || is_numbered('S')
        || is_numbered('G'))
}

fn around<'a>(pads: impl Iterator<Item = &'a Pad>) -> Option<Bounds> {
    pads.filter_map(|pad| Bounds::around(&pad.patches())).reduce(Bounds::and)
}

#[cfg(test)]
mod tests {
    use allsmith_electronics_model::Point;

    use super::*;

    fn um([left, low, right, high]: [i64; 4]) -> Bounds {
        Bounds { min: Point::um(left, low), max: Point::um(right, high) }
    }

    #[test]
    fn t_place_01_the_opening_is_where_the_body_reaches_furthest_over_the_pads() {
        let pads = [-5_000, -500, 5_000, 500];
        let cases = [
            ([-6_000, -9_000, 6_000, 1_000], Some(3)),
            ([-6_000, -1_000, 6_000, 9_000], Some(1)),
            ([-5_500, -1_000, 9_000, 1_000], Some(0)),
            ([-9_000, -1_000, 5_500, 1_000], Some(2)),
            ([-6_000, -1_500, 6_000, 1_500], None),
            // As far on both sides, and too little.
            ([-5_500, -4_000, 5_500, 4_500], None),
            ([-5_500, -1_400, 5_500, 600], None),
        ];
        for (body, expected) in cases {
            assert_eq!(opening(um(body), um(pads)), expected.map(Way), "{body:?}");
        }
    }

    #[test]
    fn t_place_01_ways_turn_and_flip_like_footprints() {
        assert_eq!(Way(0).turned(1), Way(1));
        assert_eq!(Way::DOWN.turned(1), Way(0));
        assert_eq!(Way::ALL.map(|way| way.on(Side::Back)), [Way(0), Way(3), Way(2), Way(1)]);
        assert_eq!(Way::ALL.map(|way| way.reach(um([-1, -2, 3, 4]))), [3_000, 4_000, 1_000, 2_000]);
    }
}
