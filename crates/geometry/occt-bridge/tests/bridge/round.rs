//! Curves of letters, grooves along a spiral, and the sides of shafts and holes.

use std::f64::consts::PI;

use allsmith_occt_bridge::{
    BooleanKind, Built, FaceData, Frame, Loop, Region, Relation, RoundFace, Segment, SegmentKind, Shape, Spiral,
    SurfaceType, boolean, coil, extrude, profile, revolve,
};

use crate::shapes::{GROUND, assert_volume, block, line, polygon};

/// Contains the Z axis and the X axis, so what is drawn on it is a radius and a height.
const UPRIGHT: Frame = Frame { origin: [0.0; 3], x_direction: [1.0, 0.0, 0.0], normal: [0.0, -1.0, 0.0] };

fn spiral(turns: f64, left_handed: bool) -> Spiral {
    Spiral { axis: GROUND, radius: 10.0, pitch: 3.0, turns, left_handed }
}

/// A square of 1 mm around a point 10 mm beside the axis, along a spiral.
fn coiled(turns: f64, left_handed: bool) -> Built {
    let square = polygon(&[[9.5, -0.5], [10.5, -0.5], [10.5, 0.5], [9.5, 0.5]]);
    coil(&profile(&UPRIGHT, &[square]).unwrap().shape, &spiral(turns, left_handed)).unwrap()
}

/// Turned around the Z axis, from corners given as radius and height.
fn turned(corners: &[[f64; 2]], degrees: f64) -> Shape {
    let half = profile(&UPRIGHT, &[polygon(corners)]).unwrap().shape;
    revolve(&half, [0.0; 3], [0.0, 0.0, 1.0], degrees).unwrap().shape
}

fn shaft() -> Shape {
    turned(&[[0.0, 2.0], [5.0, 2.0], [5.0, 12.0], [0.0, 12.0]], 360.0)
}

fn is_near<const N: usize>(is: [f64; N], should: [f64; N]) -> bool {
    is.iter().zip(should).all(|(is, should)| (is - should).abs() < 1e-9)
}

fn round_side(shape: &Shape, radius: f64) -> RoundFace {
    let faces = shape.faces().unwrap();
    let is_it = |face: &FaceData| face.surface == SurfaceType::Cylinder && is_near([face.radius], [radius]);
    shape.round_face(faces.iter().position(is_it).unwrap()).unwrap()
}

#[test]
fn a_parabola_encloses_two_thirds_of_the_triangle_around_it() {
    let bow = Segment {
        kind: SegmentKind::Parabola,
        start: [2.0, 0.0],
        end: [0.0, 0.0],
        center: [1.0, 2.0],
        radius: 0.0,
        clockwise: false,
    };
    let region = Region { loops: vec![Loop { segments: vec![line([0.0, 0.0], [2.0, 0.0]), bow] }] };
    let made = extrude(&profile(&GROUND, &[region]).unwrap().shape, [0.0, 0.0, 3.0]).unwrap();
    assert_volume(&made.shape, 2.0 / 3.0 * 2.0 * 3.0);
}

#[test]
fn a_coil_is_as_large_as_its_way_is_long_and_tells_each_turn() {
    let made = coiled(2.5, false);
    assert_volume(&made.shape, 2.0 * PI * 10.0 * 2.5);
    assert_eq!(made.shape.face_count(), 4 * 3 + 2);
    let mut sides: Vec<(u32, u32)> = made
        .origins
        .iter()
        .filter(|origin| origin.relation == Relation::FromEdge)
        .map(|origin| (origin.source, origin.around[0]))
        .collect();
    sides.sort_unstable();
    assert_eq!(sides, (0..4).flat_map(|edge| (0..3).map(move |turn| (edge, turn))).collect::<Vec<_>>());
}

#[test]
fn a_left_handed_coil_climbs_the_other_way_around() {
    for (left_handed, side) in [(false, 1.0), (true, -1.0)] {
        let made = coiled(0.25, left_handed);
        let end = made.origins.iter().find(|origin| origin.relation == Relation::End).unwrap();
        let at = made.shape.faces().unwrap()[end.face as usize].origin;
        let expected = [0.0, 10.0 * side, 0.75];
        assert!(at.iter().zip(expected).all(|(is, should)| (is - should).abs() < 1e-3), "{at:?}");
    }
}

/// The reason for one curve per turn: OCCT cuts wrongly with a single one, and says nothing.
#[test]
fn a_groove_of_many_turns_takes_away_what_it_should() {
    // It reaches from 1 mm below the shaft's surface to outside of it.
    let square = polygon(&[[4.0, -0.5], [6.0, -0.5], [6.0, 0.5], [4.0, 0.5]]);
    let axis = Frame { origin: [0.0, 0.0, 4.0], ..GROUND };
    let along = Spiral { axis, radius: 5.0, pitch: 1.5, turns: 4.0, left_handed: false };
    let groove = coil(&profile(&Frame { origin: axis.origin, ..UPRIGHT }, &[square]).unwrap().shape, &along).unwrap();
    let cut = boolean(&shaft(), &[groove.shape], BooleanKind::Cut).unwrap().unwrap();
    assert_volume(&cut.shape, PI * 25.0 * 10.0 - 2.0 * PI * 4.5 * 4.0);
}

#[test]
fn impossible_spirals_are_refused_before_anything_is_drawn() {
    let square = profile(&UPRIGHT, &[polygon(&[[9.5, 0.0], [10.5, 0.0], [10.5, 1.0]])]).unwrap().shape;
    for turns in [0.0, -1.0, 200.1, 1e9, f64::NAN, f64::INFINITY] {
        let refused = coil(&square, &spiral(turns, false)).err().expect("turns that cannot be");
        assert_eq!(refused.to_string(), "a spiral needs more than 0 and at most 200 turns");
    }
    for (radius, pitch) in [(0.0, 3.0), (10.0, 0.0), (10.0, -3.0), (f64::NAN, 3.0)] {
        assert!(coil(&square, &Spiral { radius, pitch, ..spiral(1.0, false) }).is_err());
    }
}

#[test]
fn round_faces_tell_where_they_begin_and_which_way_they_look() {
    let shaft = shaft();
    let side = round_side(&shaft, 5.0);
    assert!(is_near(side.begin.origin, [0.0, 0.0, 2.0]) && is_near(side.begin.normal, [0.0, 0.0, 1.0]));
    assert!(is_near([side.length], [10.0]) && side.is_whole && !side.is_hole);

    let tube = turned(&[[3.0, 0.0], [5.0, 0.0], [5.0, 4.0], [3.0, 4.0]], 360.0);
    let hole = round_side(&tube, 3.0);
    assert!(is_near([hole.length], [4.0]) && hole.is_whole && hole.is_hole);
    assert!(!round_side(&tube, 5.0).is_hole);

    let half = turned(&[[0.0, 0.0], [5.0, 0.0], [5.0, 4.0], [0.0, 4.0]], 180.0);
    assert!(!round_side(&half, 5.0).is_whole);

    let block = block(1.0, 1.0, 1.0).shape;
    assert_eq!(block.round_face(0).err().unwrap().to_string(), "the face is no cylinder");
    assert!(block.round_face(99).is_err());
}

#[test]
fn material_is_found_around_a_circle() {
    let shaft = shaft();
    let at = |height: f64, radius: f64| {
        shaft.is_solid_around(&Frame { origin: [0.0, 0.0, height], ..GROUND }, radius).unwrap()
    };
    assert!(at(7.0, 4.9) && !at(7.0, 5.1) && !at(1.9, 1.0) && !at(12.1, 1.0));
    // One place on the circle is enough.
    let beside = Frame { origin: [8.0, 0.0, 7.0], ..GROUND };
    assert!(shaft.is_solid_around(&beside, 4.0).unwrap());
}
