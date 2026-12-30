//! T-SEAT-07: a shape that somebody turns by a quarter is set down again.

use allsmith_electronics_model::{Angle, Axis, Board, ShapePlace};
use allsmith_shape_placer::{place_turned, places};

use crate::{
    support::{distance, rotations, stood},
    switch::{footprint, switch},
};

fn turned(from: &ShapePlace, about: Axis) -> ShapePlace {
    place_turned(&footprint(), &switch(), Board::USUAL_THICKNESS, from.rotation, about)
}

#[test]
fn t_seat_07_four_quarters_lead_back_to_the_first_place() {
    let first = places(&footprint(), &switch(), Board::USUAL_THICKNESS)[0];
    for about in [Axis::X, Axis::Y, Axis::Z] {
        let mut now = first;
        for quarter in 1..=4 {
            now = turned(&now, about);
            assert_eq!(now == first, quarter == 4, "after {quarter} quarters about {about:?}");
        }
    }
}

#[test]
fn t_seat_07_it_lies_on_the_board_whichever_side_is_up() {
    for about in [Axis::X, Axis::Y] {
        let on_its_side = turned(&ShapePlace::default(), about);
        let upside_down = turned(&on_its_side, about);
        for place in [on_its_side, upside_down] {
            let low = stood(&switch(), &place).iter().map(|corner| corner[2]).fold(f64::INFINITY, f64::min);
            assert!(low.abs() < 0.01, "it stands at {low} with {place:?}");
        }
    }
}

/// Whatever it was turned by before. Angles as KiCad counts them could not simply be added.
#[test]
fn t_seat_07_it_turns_against_the_clock_about_the_axis_of_the_footprint() {
    let odd = [0, 0, 30].map(Angle::from_degrees);
    for rotation in rotations().chain([odd]) {
        let before = from_the_first(stood(&switch(), &ShapePlace { rotation, ..ShapePlace::default() }));
        for about in [Axis::X, Axis::Y, Axis::Z] {
            let place = turned(&ShapePlace { rotation, ..ShapePlace::default() }, about);
            let after = from_the_first(stood(&switch(), &place));
            let mut pairs = after.iter().zip(before.iter().map(|corner| a_quarter(about, *corner)));
            assert!(pairs.all(|(corner, other)| distance(corner, &other) < 0.01), "{place:?} after {rotation:?}");
        }
    }
}

fn a_quarter(about: Axis, [x, y, z]: [f64; 3]) -> [f64; 3] {
    match about {
        Axis::X => [x, -z, y],
        Axis::Y => [z, y, -x],
        Axis::Z => [-y, x, z],
    }
}

fn from_the_first(corners: Vec<[f64; 3]>) -> Vec<[f64; 3]> {
    let first = corners[0];
    corners.into_iter().map(|corner| [0, 1, 2].map(|axis| corner[axis] - first[axis])).collect()
}
