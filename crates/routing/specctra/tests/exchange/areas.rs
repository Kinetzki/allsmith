//! T-DSN-01: a net with a copper area is a plane on its layers (A175).

use std::{collections::BTreeSet, sync::Arc};

use allsmith_copper_geometry::testing::{Scene, points, rectangle, round, surface_pad};
use allsmith_electronics_model::{Area, AreaKind, Forbidden, Point, Side};

use crate::support::{List, board, file};

const WHOLE: [[f64; 2]; 4] = [[-10.0, -10.0], [10.0, -10.0], [10.0, 10.0], [-10.0, 10.0]];

/// The net, the layer, the corners and those of the holes.
type Plane = (String, String, BTreeSet<Point>, Vec<BTreeSet<Point>>);

fn planes(file: &List) -> Vec<Plane> {
    let planes = file.all("structure plane").into_iter();
    planes
        .map(|plane| {
            let holes = plane.all("window").iter().map(|window| window.corners().into_iter().collect()).collect();
            let layer = plane.one("polygon").word(1).to_owned();
            (plane.word(1).to_owned(), layer, plane.corners().into_iter().collect(), holes)
        })
        .collect()
}

fn plane(net: &str, layer: &str, corners: &[[f64; 2]], holes: &[&[[f64; 2]]]) -> Plane {
    let set = |corners: &[[f64; 2]]| points(corners).into_iter().collect();
    (net.into(), layer.into(), set(corners), holes.iter().map(|hole| set(hole)).collect())
}

/// With a pad for each net, because one that has nothing to join is not routed.
fn scene() -> Scene {
    let mut scene = board(4);
    for (net, x) in [("GND", 0.0), ("VCC", 1.0)] {
        scene.pad_of(net, surface_pad(round(0.5)), [x, 0.0], Side::Front);
    }
    scene
}

fn priority(area: &mut Area, value: u32) {
    let AreaKind::Copper { priority, .. } = &mut area.kind else { panic!("it is copper") };
    *priority = value;
}

#[test]
fn t_dsn_01_a_net_with_an_area_is_a_plane_on_its_layers() {
    let mut scene = scene();
    let cutout = rectangle([-2.0, -2.0], [2.0, 2.0]);
    scene.area_of("GND", &["In1.Cu", "B.Cu"], &WHOLE).cutouts = vec![points(&cutout)];
    let expected = ["L2", "L4"].map(|layer| plane("N1", layer, &WHOLE, &[&cutout]));
    assert_eq!(planes(&file(&scene, &["GND", "VCC"])), expected);
    assert_eq!(planes(&file(&scene, &["VCC"])), [], "GND is not to be routed");
}

#[test]
fn t_dsn_01_there_is_no_plane_where_an_outline_that_crosses_itself_covers_nothing() {
    let mut scene = scene();
    // With a loop at a corner, which runs the other way round.
    let outline = [[-8.0, -8.0], [9.0, -8.0], [9.0, -9.0], [8.0, -9.0], [8.0, 8.0], [-8.0, 8.0]];
    scene.area_of("GND", &["B.Cu"], &outline);
    let square = rectangle([-8.0, -8.0], [8.0, 8.0]);
    assert_eq!(planes(&file(&scene, &["GND"])), [plane("N1", "L4", &square, &[])]);
}

#[test]
fn t_dsn_01_there_is_no_plane_where_another_area_comes_first() {
    let inside = rectangle([-2.0, -2.0], [2.0, 2.0]);
    let beside = rectangle([5.0, -10.0], [15.0, 10.0]);
    let forbids = Forbidden { areas: true, ..Default::default() };
    for (name, layers, corners, change, expected) in [
        ("a higher priority", ["In1.Cu"], &inside, Some(1), plane("N1", "L2", &WHOLE, &[&inside])),
        ("a lower one", ["In1.Cu"], &inside, Some(0), plane("N1", "L2", &WHOLE, &[])),
        ("another layer", ["In2.Cu"], &inside, Some(1), plane("N1", "L2", &WHOLE, &[])),
        ("no copper allowed", ["In1.Cu"], &inside, None, plane("N1", "L2", &WHOLE, &[&inside])),
        (
            "one at the side",
            ["In1.Cu"],
            &beside,
            Some(1),
            plane("N1", "L2", &[[-10.0, -10.0], [5.0, -10.0], [5.0, 10.0], [-10.0, 10.0]], &[]),
        ),
    ] {
        let mut scene = scene();
        priority(scene.area_of("GND", &["In1.Cu"], &WHOLE), u32::from(name == "a lower one"));
        let other = scene.area_of("VCC", &layers, corners);
        match change {
            Some(value) => priority(other, value),
            None => other.kind = AreaKind::Keepout { forbids },
        }
        let found = planes(&file(&scene, &["GND"]));
        assert_eq!(found, [expected], "{name}");
    }
}

/// Of two areas with the same priority the one with the larger id comes first, as when they are filled.
#[test]
fn t_dsn_01_equal_areas_give_way_as_when_they_are_filled() {
    let whole = [rectangle([0.0, 0.0], [10.0, 10.0]), rectangle([5.0, 0.0], [15.0, 10.0])];
    let cut = [rectangle([0.0, 0.0], [5.0, 10.0]), rectangle([10.0, 0.0], [15.0, 10.0])];
    let mut scene = scene();
    scene.area_of("GND", &["B.Cu"], &whole[0]);
    scene.area_of("VCC", &["B.Cu"], &whole[1]);
    let mut ids = [scene.board.areas[0].id, scene.board.areas[1].id];
    ids.sort();
    for (ids, gnd, vcc) in [(ids, &cut[0], &whole[1]), ([ids[1], ids[0]], &whole[0], &cut[1])] {
        for (area, id) in scene.board.areas.iter_mut().zip(ids) {
            Arc::make_mut(area).id = id;
        }
        let expected = [plane("N1", "L4", gnd, &[]), plane("N2", "L4", vcc, &[])];
        assert_eq!(planes(&file(&scene, &["GND", "VCC"])), expected);
    }
}
