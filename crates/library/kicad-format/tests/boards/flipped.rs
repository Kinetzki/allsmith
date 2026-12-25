//! Footprints on the back. In KiCad's files they lie as they are seen through the board.
//!
//! The numbers come from KiCad 10.0.8: a board with a footprint that has one part of each kind, turned over there with
//! `FOOTPRINT::Flip` from top to bottom, and what `measure.py` finds on the board before and after.

use allsmith_electronics_model::{Angle, Footprint, PadShape, Point, Shape, Side};

use super::{
    compare::differences,
    measured::MeasuredBoard,
    ours::measured,
    support::{Read, mm, read_file},
};

const FRONT: &str = include_str!("files/everything-on-the-front.kicad_pcb");
const BACK: &str = include_str!("files/everything-on-the-back.kicad_pcb");

/// An outline can begin at any of its corners and go around either way. Here it begins at the lowest of those furthest
/// left.
fn sort(outline: &mut [Point]) {
    let place = |point: &Point| (point.x, point.y);
    let first = (0..outline.len()).min_by_key(|index| place(&outline[*index])).unwrap();
    outline.rotate_left(first);
    if place(&outline[1]) > place(outline.last().unwrap()) {
        outline[1..].reverse();
    }
}

fn with_sorted_outlines(mut footprint: Footprint) -> Footprint {
    let of_pads = footprint.pads.iter_mut().filter_map(|pad| match &mut pad.shape {
        PadShape::Custom { drawings, .. } => Some(drawings),
        _ => None,
    });
    let of_pads = of_pads.flatten().map(|drawing| &mut drawing.shape);
    for shape in of_pads.chain(footprint.drawings.iter_mut().map(|drawing| &mut drawing.shape)) {
        if let Shape::Polygon { points } = shape {
            sort(points);
        }
    }
    footprint.keepouts.iter_mut().for_each(|keepout| sort(&mut keepout.outline));
    footprint
}

#[test]
fn a_footprint_that_kicad_turned_over_is_still_the_same() {
    let (front, back) = (read_file(FRONT).unwrap(), read_file(BACK).unwrap());
    let [of_front, of_back] = [&front, &back].map(|read| {
        assert_eq!(read.footprints.len(), 1);
        with_sorted_outlines(read.footprints[0].clone())
    });
    assert_eq!(of_back, Footprint { id: of_back.id, ..of_front });
    let place = |read: &Read| {
        let loose = read.loose("U1");
        assert_eq!((loose.reference_text, loose.value_text), (None, None));
        (loose.at, loose.angle, loose.side)
    };
    assert_eq!(place(&front), (mm(10.0, -10.0), Angle::from_degrees(90), Side::Front));
    assert_eq!(place(&back), (mm(10.0, -10.0), Angle::from_degrees(270), Side::Back));
    assert_eq!((front.left_out, back.left_out), (vec![], vec![]));
}

#[test]
fn a_footprint_covers_the_same_copper_on_both_sides_as_in_kicad() {
    let boards = [
        (FRONT, include_str!("files/everything-on-the-front.json")),
        (BACK, include_str!("files/everything-on-the-back.json")),
    ];
    for (board, kicad) in boards {
        let kicad: MeasuredBoard = serde_json::from_str(kicad).unwrap();
        let state = read_file(board).unwrap().state();
        assert_eq!(differences(&kicad, &measured(&state, &kicad)), Vec::<String>::new());
    }
}
