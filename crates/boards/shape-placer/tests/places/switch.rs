//! T-SEAT-01: a switch that other programs hold turned and moved.

use allsmith_electronics_model::{Angle, Footprint, Length, ShapePlace};
use allsmith_mesh_data::Mesh;
use allsmith_shape_placer::places;

use crate::support::{Block, bare, blocks, corners, part, plated, stood, turned_and_moved};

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

fn switch() -> Mesh {
    blocks(&pieces())
}

fn footprint() -> Footprint {
    let pads = ["1", "2", "3"].iter().zip(PINS).map(|(number, pin)| plated(number, pin));
    part(pads.collect(), 14_000)
}

/// Every quarter turn about each axis, which is every way to stand more than once.
fn rotations() -> impl Iterator<Item = [Angle; 3]> {
    (0..64).map(|number| [number / 16, number / 4 % 4, number % 4].map(|quarters| Angle::from_degrees(90 * quarters)))
}

#[test]
fn t_seat_01_the_pins_of_a_switch_stand_in_their_holes_however_it_was_turned() {
    let (switch, footprint) = (switch(), footprint());
    for (number, rotation) in rotations().enumerate() {
        let offset = [37 * number as i64 - 900, 500 - 11 * number as i64, 13 * number as i64];
        let elsewhere = ShapePlace { rotation, offset: offset.map(Length::from_um), ..ShapePlace::default() };
        let found = places(&footprint, &turned_and_moved(&switch, &elsewhere));
        assert!((1..=6).contains(&found.len()), "{} places", found.len());
        let stands = stood(&turned_and_moved(&switch, &elsewhere), &found[0]);
        for (corner, expected) in stands.iter().zip(corners(&switch)) {
            let is_near = corner.iter().zip(expected).all(|(value, expected)| (value - expected).abs() < 0.01);
            assert!(is_near, "{corner:?} instead of {expected:?} with {:?} after {elsewhere:?}", found[0]);
        }
    }
}

#[test]
fn t_seat_01_a_peg_that_is_wider_than_its_hole_does_not_lift_the_switch() {
    let switch = blocks(&[&pieces()[..], &[PEG]].concat());
    let mut footprint = footprint();
    footprint.pads.push(bare([0, 0]));
    assert_eq!(places(&footprint, &switch)[0], ShapePlace::default());
}

#[test]
fn t_seat_01_each_place_has_the_switch_standing_another_way() {
    let found = places(&footprint(), &switch());
    assert_eq!(found.len(), 6);
    assert_eq!(found[0], ShapePlace::default());
    for (number, place) in found.iter().enumerate() {
        assert!(found[..number].iter().all(|other| other.rotation != place.rotation), "{place:?}");
    }
}
