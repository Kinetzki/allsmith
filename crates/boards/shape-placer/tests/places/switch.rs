//! T-SEAT-01: a switch that other programs hold turned and moved.

use allsmith_electronics_model::{Board, Footprint, ShapePlace};
use allsmith_mesh_data::Mesh;
use allsmith_shape_placer::places;

use crate::support::{Block, assert_it_finds_back, bare, blocks, flat, part, plated};

/// The third pin tells the sides apart.
const PINS: [[i64; 2]; 3] = [[-5_000, -5_000], [5_000, -5_000], [-3_000, 5_000]];

/// In the middle. Its corners are 0.06 mm beyond the edge of a hole of 1.5 mm.
const PEG: Block = [[-0.57, -0.57, -2.0], [0.57, 0.57, 0.0]];

/// A block that lies on the board, with pins that reach 3 mm below it.
fn pieces() -> [Block; 4] {
    let pin = |[x, y]: [i64; 2]| {
        let [x, y] = [x, y].map(|place| place as f32 / 1e3);
        [[x - 0.5, y - 0.5, -3.0], [x + 0.5, y + 0.5, 0.0]]
    };
    let [one, two, three] = PINS.map(pin);
    [[[-7.0, -7.0, 0.0], [7.0, 7.0, 11.6]], one, two, three]
}

pub fn switch() -> Mesh {
    blocks(&pieces())
}

pub fn footprint() -> Footprint {
    let pads = ["1", "2", "3"].iter().zip(PINS).map(|(number, pin)| plated(number, pin));
    part(pads.collect(), [14_000; 2])
}

#[test]
fn t_seat_01_the_pins_of_a_switch_stand_in_their_holes_however_it_was_turned() {
    assert_it_finds_back(&switch(), &footprint());
}

#[test]
fn t_seat_01_pegs_that_are_shorter_than_half_a_millimetre_count_as_well() {
    let pegs = [[-3.0, 0.0], [4.0, 1.0]].map(|[x, y]: [f32; 2]| [[x - 0.7, y - 0.7, -0.4], [x + 0.7, y + 0.7, 0.0]]);
    let shape = blocks(&[&[[[-6.0, -2.0, 0.0], [6.0, 2.0, 3.0]]], &pegs[..]].concat());
    let mut footprint = part(vec![bare([-3_000, 0]), bare([4_000, 1_000])], [12_000, 4_000]);
    footprint.pads.extend([-5_000, 5_000].map(|x| flat("1", [x, 0])));
    assert_it_finds_back(&shape, &footprint);
}

#[test]
fn t_seat_01_a_peg_that_is_wider_than_its_hole_does_not_lift_the_switch() {
    let switch = blocks(&[&pieces()[..], &[PEG]].concat());
    let mut footprint = footprint();
    footprint.pads.push(bare([0, 0]));
    assert_eq!(places(&footprint, &switch, Board::USUAL_THICKNESS)[0], ShapePlace::default());
}

#[test]
fn t_seat_01_each_place_has_the_switch_standing_another_way() {
    let found = places(&footprint(), &switch(), Board::USUAL_THICKNESS);
    assert_eq!(found.len(), 6);
    assert_eq!(found[0], ShapePlace::default());
    for (number, place) in found.iter().enumerate() {
        assert!(found[..number].iter().all(|other| other.rotation != place.rotation), "{place:?}");
    }
}
