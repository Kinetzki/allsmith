//! T-FILL-02: how an area meets pads and vias of its own net.

use std::f64::consts::TAU;

use allsmith_copper_geometry::testing::{
    Scene, footprint, long, mm, pad, placed, polygon, rectangle, round, size, surface_pad,
};
use allsmith_electronics_model::{AreaJoin, Pad, PadBase, PadDrawing, PadKind, PadRules, PadShape, Point, Side};
use allsmith_electronics_state::FilledArea;

use crate::support::{filled, is_copper, values};

/// Where copper crosses a circle around a point, by the directions of its middles in degrees.
fn crossings(filled: &FilledArea, [x, y]: [f64; 2], radius: f64) -> Vec<i32> {
    const STEPS: i32 = 1_440;
    let at = |step: i32| {
        let (sin, cos) = (f64::from(step.rem_euclid(STEPS)) * TAU / f64::from(STEPS)).sin_cos();
        is_copper(filled, mm(x + radius * cos, y + radius * sin))
    };
    let mut middles = Vec::new();
    for start in (0..STEPS).filter(|step| at(*step) && !at(step - 1)) {
        let end = (start..).find(|step| !at(step + 1)).expect("one step is empty");
        middles.push(((start + end) as f64 / 2.0 * 360.0 / f64::from(STEPS)).round() as i32 % 360);
    }
    middles.sort_unstable();
    middles
}

/// A single pad of the area's net, with the area around it. The gap and the spokes measure 0.5 mm.
fn around(pad: Pad, angle: i32) -> FilledArea {
    let mut scene = Scene::new(2);
    scene.area(&["F.Cu"], &rectangle([-10.0, -10.0], [10.0, 10.0]));
    scene.footprint(placed(footprint(vec![pad]), Point::ORIGIN, angle, Side::Front));
    FilledArea::clone(&filled(&scene)[0])
}

#[test]
fn t_fill_02_four_spokes_lead_to_each_pad() {
    let square = PadShape::Rectangle { size: size(2.0, 2.0) };
    let oval = PadShape::Oval { size: size(3.0, 2.0) };
    let plated = |shape| pad(PadKind::Through, Point::ORIGIN, shape, &["*.Cu", "*.Mask"]);
    // KiCad turns the spokes of round pads by 45°.
    let cases = [
        ("a round pad", surface_pad(round(2.0)), 0, 1.25, [45, 135, 225, 315]),
        ("a plated round pad that is turned", plated(round(2.0)), 20, 1.25, [65, 155, 245, 335]),
        ("a square pad", surface_pad(square.clone()), 0, 1.45, [0, 90, 180, 270]),
        ("a square pad that is turned", surface_pad(square), 30, 1.45, [30, 120, 210, 300]),
        ("an oval pad", surface_pad(oval), 0, 1.75, [0, 90, 180, 270]),
    ];
    for (name, pad, angle, radius, expected) in cases {
        let found = crossings(&around(pad, angle), [0.0, 0.0], radius);
        assert_eq!(found, expected, "{name}");
    }
}

#[test]
fn t_fill_02_spokes_end_at_the_hole_of_their_pad() {
    // A slot of 1.6 by 0.8 mm, and spokes of 0.5 mm that would otherwise run through it.
    let square = PadShape::Rectangle { size: size(2.4, 2.4) };
    let plated = pad(PadKind::Through, Point::ORIGIN, square, &["*.Cu", "*.Mask"]);
    let area = around(Pad { hole: Some(size(1.6, 0.8)), ..plated }, 90);
    for (x, y) in [(0.0, 0.0), (0.0, 0.79), (0.39, 0.0)] {
        assert!(!is_copper(&area, mm(x, y)), "the hole reaches to {x}, {y}");
    }
    for (x, y) in [(0.0, 0.81), (0.41, 0.0), (0.0, -1.3)] {
        assert!(is_copper(&area, mm(x, y)), "a spoke is left at {x}, {y}");
    }
}

#[test]
fn t_fill_02_spokes_start_in_the_middle_of_the_copper() {
    let shape = PadShape::Rectangle { size: size(2.0, 2.0) };
    let moved = Pad { offset: mm(3.0, 0.0), ..pad(PadKind::Through, Point::ORIGIN, shape, &["*.Cu", "*.Mask"]) };
    assert_eq!(crossings(&around(moved, 0), [3.0, 0.0], 1.45), [0, 90, 180, 270]);
    // The box around it reaches from -1 to 3 mm, so its middle lies at 1 mm.
    let tongue = polygon(&rectangle([0.0, -0.5], [3.0, 0.5]));
    let drawings = vec![PadDrawing { shape: tongue, width: long(0.0), filled: true }];
    let custom = PadShape::Custom { base: PadBase::Rectangle, size: size(2.0, 2.0), drawings };
    let area = around(surface_pad(custom), 0);
    for (x, y) in [(1.0, 1.3), (1.0, -1.3), (3.25, 0.0), (-1.25, 0.0)] {
        assert!(is_copper(&area, mm(x, y)), "a spoke crosses the gap at {x}, {y}");
    }
    for (x, y) in [(0.0, 1.3), (0.0, -1.3), (3.25, 0.4), (-1.25, 0.8)] {
        assert!(!is_copper(&area, mm(x, y)), "no copper in the gap at {x}, {y}");
    }
}

#[test]
fn t_fill_02_a_pad_can_say_how_it_is_joined() {
    let with = |rules| Pad { rules, ..surface_pad(PadShape::Rectangle { size: size(2.0, 2.0) }) };
    let joined = |area| with(PadRules { area: Some(area), ..PadRules::default() });
    let is_copper_beside = |pad| is_copper(&around(pad, 0), mm(1.2, 0.9));
    assert!(is_copper_beside(joined(AreaJoin::Solid)), "solid leaves no gap");
    assert!(is_copper_beside(joined(AreaJoin::SpokesForHoles)), "neither do spokes for holes, without a hole");
    assert!(crossings(&around(joined(AreaJoin::None), 0), [0.0, 0.0], 1.45).is_empty(), "none is not joined at all");
    let plated = Pad { rules: joined(AreaJoin::SpokesForHoles).rules, ..plated_square() };
    assert_eq!(crossings(&around(plated, 0), [0.0, 0.0], 1.45), [0, 90, 180, 270]);

    let wide_gap = with(PadRules { spoke_gap: Some(long(1.0)), ..PadRules::default() });
    assert!(!is_copper(&around(wide_gap, 0), mm(1.9, 0.9)), "a gap of its own");
    let thin = with(PadRules { spoke_width: Some(long(0.3)), ..PadRules::default() });
    let thin = around(thin, 0);
    assert!(is_copper(&thin, mm(1.25, 0.14)) && !is_copper(&thin, mm(1.25, 0.16)), "spokes of its own width");
    let thinner = with(PadRules { spoke_width: Some(long(0.1)), ..PadRules::default() });
    let thinner = around(thinner, 0);
    assert!(is_copper(&thinner, mm(1.25, 0.12)), "raised to the smallest width of the area, 0.25 mm");
    let small = Pad { shape: PadShape::Rectangle { size: size(2.0, 0.2) }, ..with(PadRules::default()) };
    let small = around(small, 0);
    let in_the_gap = [(1.25, 0.0), (-1.25, 0.0), (0.0, 0.35), (0.0, -0.35)];
    let has_spoke = in_the_gap.iter().any(|(x, y)| is_copper(&small, mm(*x, *y)));
    assert!(!has_spoke, "a pad thinner than that gets no spokes");
}

fn plated_square() -> Pad {
    let shape = PadShape::Rectangle { size: size(2.0, 2.0) };
    pad(PadKind::Through, Point::ORIGIN, shape, &["*.Cu", "*.Mask"])
}

#[test]
fn t_fill_02_only_spokes_that_reach_copper_are_left() {
    let mut scene = Scene::new(2);
    scene.area(&["F.Cu"], &rectangle([0.0, 0.0], [20.0, 20.0]));
    let square = || surface_pad(PadShape::Rectangle { size: size(2.0, 2.0) });
    scene.pad(square(), [0.0, 10.0], Side::Front);
    scene.pad(square(), [0.0, 0.0], Side::Front);
    scene.pad(square(), [10.0, 10.0], Side::Front);
    scene.track_of("GND", "F.Cu", mm(11.6, 5.0), mm(11.6, 15.0));
    let area = &filled(&scene)[0];
    // Upwards and downwards they lead along the rim, where only their inner half has copper to meet.
    assert_eq!(crossings(area, [0.0, 10.0], 1.4), [0, 85, 275], "at the rim");
    assert_eq!(crossings(area, [0.0, 0.0], 1.4), [5, 85], "at a corner");
    assert_eq!(crossings(area, [10.0, 10.0], 1.4), [90, 180, 270], "beside a foreign track");
}

#[test]
fn t_fill_02_spokes_of_neighbours_can_meet() {
    // Between the pads is no room for copper, but their spokes lead into each other.
    let mut scene = Scene::new(2);
    scene.area(&["F.Cu"], &rectangle([-10.0, -10.0], [10.0, 10.0]));
    for x in [-1.3, 1.3] {
        scene.pad(surface_pad(PadShape::Rectangle { size: size(2.0, 2.0) }), [x, 0.0], Side::Front);
    }
    let area = &filled(&scene)[0];
    assert!(is_copper(area, mm(0.0, 0.0)) && !is_copper(area, mm(0.0, 0.5)));
}

#[test]
fn t_fill_02_vias_and_tracks_are_joined_fully() {
    let mut scene = Scene::new(2);
    values(scene.area(&["F.Cu", "B.Cu"], &rectangle([-10.0, -10.0], [10.0, 10.0]))).spoke_gap = long(1.0);
    scene.via([0.0, 0.0], "F.Cu", "B.Cu");
    scene.track("F.Cu", [0.0, 0.0], [5.0, 0.0]);
    for area in filled(&scene) {
        for at in [mm(0.35, 0.1), mm(0.0, 0.31), mm(3.0, 0.11), mm(-5.0, 0.0)] {
            assert!(is_copper(&area, at), "{at:?} on {}", area.layer);
        }
    }
}
