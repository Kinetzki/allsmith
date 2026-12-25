//! Holes: how near they may lie to each other, and the copper around them.

use allsmith_copper_geometry::testing::{Scene, footprint, mm, pad, placed, rectangle, round, size, surface_pad};
use allsmith_electronics_model::{Pad, PadKind, PadShape, Point, Side};
use allsmith_electronics_state::BoardRule;

use crate::support::{at, bare_hole, bare_slot, board, of_rule, problems, rules, sizes, swap_owners};

#[test]
fn holes_of_vias_meet_only_where_they_share_a_layer() {
    let beside = |from: &str, to: &str| {
        let mut scene = Scene::new(4);
        scene.edge(&rectangle([0.0, 0.0], [50.0, 50.0]), &[]);
        scene.via([20.0, 20.0], "F.Cu", "In1.Cu");
        scene.via([20.5, 20.0], from, to);
        rules(&problems(&scene))
    };
    assert_eq!(beside("In1.Cu", "B.Cu"), [BoardRule::HoleToHole]);
    assert_eq!(beside("In2.Cu", "B.Cu"), []);
}

#[test]
fn holes_that_are_a_micrometre_apart_lie_in_the_same_place() {
    let beside = |apart: f64| {
        let mut scene = board();
        scene.via([30.0, 30.0], "F.Cu", "B.Cu");
        scene.via([30.0 + apart, 30.0], "F.Cu", "B.Cu");
        rules(&problems(&scene))
    };
    assert_eq!([0.0, 0.001].map(beside), [[BoardRule::HolesCoLocated]; 2]);
    assert_eq!(beside(0.002), [BoardRule::HoleToHole]);
}

#[test]
fn a_milled_slot_may_lie_near_to_a_hole() {
    let mut scene = board();
    bare_slot(&mut scene);
    bare_hole(&mut scene, [21.1, 20.0]);
    assert_eq!(problems(&scene), []);
    swap_owners(&mut scene);
    assert_eq!(problems(&scene), []);
}

#[test]
fn pads_with_one_number_share_the_copper_around_a_hole() {
    let thin_rings = |[of_hole, of_other]: [&str; 2]| {
        let mut thin = pad(PadKind::Through, Point::ORIGIN, round(1.1), &["F.Cu", "B.Cu"]);
        thin.number = of_hole.into();
        let wide = Pad { number: of_other.into(), ..surface_pad(round(2.0)) };
        let mut scene = board();
        scene.footprint(placed(footprint(vec![thin, wide]), mm(10.0, 10.0), 0, Side::Front));
        of_rule(&scene, BoardRule::AnnularWidth).len()
    };
    assert_eq!([["1", "1"], ["1", "2"], ["", ""]].map(thin_rings), [0, 1, 1]);
}

#[test]
fn the_narrow_side_of_a_slot_has_to_be_wide_enough() {
    let shape = PadShape::Oval { size: size(0.6, 1.4) };
    let slot = Pad { hole: Some(size(0.2, 1.0)), ..pad(PadKind::Through, Point::ORIGIN, shape, &["F.Cu", "B.Cu"]) };
    let mut scene = board();
    scene.pad(slot, [10.0, 10.0], Side::Front);
    let found = problems(&scene);
    assert_eq!((rules(&found), found[0].sizes), (vec![BoardRule::DrillOutOfRange], Some(sizes(0.2, 0.3))));
}

#[test]
fn a_plated_slot_asks_for_the_distance_of_its_net() {
    let mut scene = board();
    scene.class(0.5, &["HIGH"]);
    // It has copper only on the front.
    let shape = PadShape::Oval { size: size(1.4, 3.4) };
    let slot = Pad { hole: Some(size(1.0, 3.0)), ..pad(PadKind::Through, Point::ORIGIN, shape, &["F.Cu"]) };
    scene.pad_of("HIGH", slot, [20.0, 20.0], Side::Front);
    scene.track_of("GND", "B.Cu", at(15.0, 20.0), at(19.1, 20.0));
    let found = problems(&scene);
    assert_eq!((rules(&found), found[0].sizes), (vec![BoardRule::HoleClearance], Some(sizes(0.3, 0.5))));
}
