//! T-SEAT-06: a part that is far larger than what its footprint draws.

use allsmith_electronics_model::Board;
use allsmith_shape_placer::places;

use crate::support::{blocks, flat, part, plated, stood};

/// The middle of these is not that of the drawing, in micrometres.
const PADS: [[i64; 2]; 4] = [[-1_000, 0], [3_000, 0], [-1_000, 2_000], [3_000, 2_000]];
const MIDDLE: [f64; 2] = [1.0, 1.0];

#[test]
fn t_seat_06_a_part_that_is_far_too_large_stands_over_the_middle_of_the_pads() {
    let shape = blocks(&[[[0.0; 3], [60.0, 40.0, 30.0]]]);
    for pad in [plated, flat] {
        let pads = PADS.iter().zip(["1", "2", "3", "4"]).map(|(at, number)| pad(number, *at));
        let found = places(&part(pads.collect(), [6_000; 2]), &shape, Board::USUAL_THICKNESS);
        let stands = stood(&shape, &found[0]);
        let ends = [f64::min, f64::max].map(|further| {
            stands.iter().copied().reduce(|one, other| [0, 1, 2].map(|axis| further(one[axis], other[axis])))
        });
        let [Some(low), Some(high)] = ends else { panic!("no corners") };
        let middle = [0, 1].map(|axis| low[axis].midpoint(high[axis]));
        assert!(middle.iter().zip(MIDDLE).all(|(value, expected)| (value - expected).abs() < 0.01), "{middle:?}");
        assert!(low[2].abs() < 0.01, "it stands at {}", low[2]);
    }
}
