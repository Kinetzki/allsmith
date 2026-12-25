//! T-FILL-03: pieces that nothing connects, or that are too thin, are left out.

use allsmith_copper_geometry::testing::{Scene, long, mm, rectangle, round, surface_pad};
use allsmith_electronics_model::{Islands, Side};

use crate::support::{filled, is_copper, values};

const LEFT: [f64; 2] = [5.0, 5.0];
const RIGHT: [f64; 2] = [15.0, 5.0];

/// A foreign track cuts the area in two. In the left half lies a pad of its net.
fn halves() -> Scene {
    let mut scene = Scene::new(2);
    scene.area(&["F.Cu"], &rectangle([0.0, 0.0], [20.0, 10.0]));
    scene.track_of("GND", "F.Cu", mm(10.0, -5.0), mm(10.0, 15.0));
    scene.pad(surface_pad(round(1.0)), [2.0, 2.0], Side::Front);
    scene
}

/// Whether there is copper in the left and in the right half.
fn sides(scene: &Scene) -> [bool; 2] {
    let area = &filled(scene)[0];
    [LEFT, RIGHT].map(|[x, y]| is_copper(area, mm(x, y)))
}

#[test]
fn t_fill_03_a_piece_that_nothing_connects_is_left_out() {
    let scene = halves();
    assert_eq!(sides(&scene), [true, false]);
    let area = &filled(&scene)[0];
    assert_eq!((area.pieces.len(), area.islands.len()), (1, 1), "but it is remembered");
}

#[test]
fn t_fill_03_only_a_way_to_a_pad_connects_a_piece() {
    let mut scene = halves();
    scene.via([15.0, 2.0], "F.Cu", "B.Cu");
    assert_eq!(sides(&scene), [true, false], "a via that leads nowhere");
    scene.track("B.Cu", [15.0, 2.0], [2.0, 8.0]);
    scene.via([2.0, 8.0], "F.Cu", "B.Cu");
    assert_eq!(sides(&scene), [true, true], "a way around on the other side");

    let mut scene = halves();
    scene.pad(surface_pad(round(1.0)), [15.0, 2.0], Side::Front);
    assert_eq!(sides(&scene), [true, true], "a pad of its own");

    let mut scene = halves();
    scene.via([15.0, 2.0], "F.Cu", "B.Cu");
    scene.via([5.0, 2.0], "F.Cu", "B.Cu");
    scene.area(&["B.Cu"], &rectangle([0.0, 0.0], [20.0, 10.0]));
    assert_eq!(sides(&scene), [true, true], "another area of the net");
}

#[test]
fn t_fill_03_islands_can_be_kept() {
    let mut scene = halves();
    let area = std::sync::Arc::make_mut(&mut scene.board.areas[0]);
    values(area).islands = Islands::Keep;
    assert_eq!(sides(&scene), [true, true]);
}

#[test]
fn t_fill_03_an_area_without_any_connection_stays() {
    // A196: as in KiCad, one that is made of nothing but islands is not emptied.
    let mut scene = halves();
    scene.footprints.clear();
    assert_eq!(sides(&scene), [true, true]);
    // Its other layer counts too.
    std::sync::Arc::make_mut(&mut scene.board.areas[0]).layers = allsmith_copper_geometry::testing::layers(&["*.Cu"]);
    assert_eq!(sides(&scene), [true, true]);
    scene.pad(surface_pad(round(1.0)), [2.0, 2.0], Side::Back);
    assert_eq!(sides(&scene), [false, false], "now only the back is connected");
}

#[test]
fn t_fill_03_what_is_thinner_than_the_smallest_width_is_left_out() {
    // Two squares with a bridge between them.
    let shape = |width: f64| {
        let (low, high) = (5.0 - width / 2.0, 5.0 + width / 2.0);
        [
            [0.0, 0.0],
            [8.0, 0.0],
            [8.0, low],
            [12.0, low],
            [12.0, 0.0],
            [20.0, 0.0],
            [20.0, 10.0],
            [12.0, 10.0],
            [12.0, high],
            [8.0, high],
            [8.0, 10.0],
            [0.0, 10.0],
        ]
    };
    // KiCad lets 2 µm pass.
    for (width, is_left) in [(0.247, false), (0.25, true), (0.5, true)] {
        let mut scene = Scene::new(2);
        scene.area(&["F.Cu"], &shape(width));
        for x in [2.0, 18.0] {
            scene.pad(surface_pad(round(1.0)), [x, 2.0], Side::Front);
        }
        let area = &filled(&scene)[0];
        assert_eq!(is_copper(area, mm(10.0, 5.0)), is_left, "a bridge of {width} mm");
        assert_eq!(area.pieces.len(), if is_left { 1 } else { 2 }, "a bridge of {width} mm");
    }
}

#[test]
fn t_fill_03_a_speck_is_left_out() {
    // Wide enough, but not longer than wide.
    for (side, pieces) in [(0.24, 0), (0.2499, 0), (0.6, 1)] {
        let mut scene = Scene::new(2);
        scene.area(&["F.Cu"], &rectangle([0.0, 0.0], [side, side]));
        assert_eq!(filled(&scene)[0].pieces.len(), pieces, "{side} mm");
    }
    let mut scene = Scene::new(2);
    values(scene.area(&["F.Cu"], &rectangle([0.0, 0.0], [5.0, 0.02]))).min_width = long(0.0);
    assert_eq!(filled(&scene)[0].pieces.len(), 0, "thinner than 0.025 mm is never filled");
}
