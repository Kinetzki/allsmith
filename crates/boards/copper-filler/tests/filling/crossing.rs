//! T-FILL-07: what an area covers when its outline crosses itself.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{Scene, long, mm, points, rectangle, round, surface_pad};
use allsmith_electronics_model::{Islands, Patch, Side};

use crate::support::{check_gap, filled, is_copper, surface, values};

/// Runs around the same place twice.
const SPIRAL: &[[f64; 2]] =
    &[[5.0, 5.0], [15.0, 5.0], [15.0, 15.0], [6.0, 15.0], [6.0, 6.0], [14.0, 6.0], [14.0, 14.0], [5.0, 14.0]];

fn scene(outline: &[[f64; 2]]) -> Scene {
    let mut scene = Scene::new(2);
    let fill = values(scene.area(&["F.Cu"], outline));
    fill.clearance = long(0.3);
    // Nothing connects the area.
    fill.islands = Islands::Keep;
    scene
}

#[test]
fn t_fill_07_the_part_that_runs_the_other_way_round_stays_empty() {
    // The second one is a square with a small one at its corner.
    let bow_tie = [[3.0, 3.0], [15.0, 15.0], [15.0, 5.0], [3.0, 17.0]];
    let corner = [[5.0, 5.0], [17.0, 5.0], [17.0, 3.0], [15.0, 3.0], [15.0, 15.0], [5.0, 15.0]];
    let cases = [
        ("a bow tie", &bow_tie[..], 49.0, &[[5.0, 10.0]][..], [13.5, 10.0]),
        ("a loop at a corner", &corner, 100.0, &[[10.0, 10.0]], [16.0, 4.0]),
        ("twice around one place", SPIRAL, 99.0, &[[10.0, 10.0], [5.5, 10.0], [14.5, 10.0]], [5.5, 14.5]),
    ];
    for (name, outline, size, covered, bare) in cases {
        let backwards: Vec<_> = outline.iter().rev().copied().collect();
        for outline in [outline, &backwards] {
            let area = &filled(&scene(outline))[0];
            covered.iter().for_each(|[x, y]| assert!(is_copper(area, mm(*x, *y)), "{name}: {x}, {y} is covered"));
            assert!(!is_copper(area, mm(bare[0], bare[1])), "{name}: {bare:?} is bare");
            // The corners get round.
            let found = surface(area);
            assert!((size - 0.1..=size).contains(&found), "{name}: {found} mm² instead of {size}");
        }
        for [x, y] in covered {
            let mut scene = scene(outline);
            scene.via_of("GND", [*x, *y], "F.Cu", "B.Cu");
            check_gap(name, &scene, &Patch::disc(mm(*x, *y), long(0.3).nm()), 0.3);
        }
    }
}

#[test]
fn t_fill_07_a_pad_has_spokes_where_the_outline_runs_around_twice() {
    let mut scene = scene(SPIRAL);
    scene.pad(surface_pad(round(1.0)), [8.0, 8.0], Side::Front);
    let area = &filled(&scene)[0];
    // Those of a round pad are at 45°.
    assert!(!is_copper(area, mm(8.75, 8.0)) && is_copper(area, mm(8.55, 8.55)));
}

#[test]
fn t_fill_07_a_cut_out_takes_away_one_of_the_times_that_the_outline_runs_around() {
    let cutout = points(&rectangle([11.0, 11.0], [13.0, 13.0]));
    let is_covered = |cutouts: usize| {
        let mut scene = scene(SPIRAL);
        Arc::make_mut(&mut scene.board.areas[0]).cutouts = vec![cutout.clone(); cutouts];
        is_copper(&filled(&scene)[0], mm(12.0, 12.0))
    };
    assert_eq!([0, 1, 2].map(is_covered), [true, true, false]);
}

#[test]
fn t_fill_07_a_crossing_outline_keeps_away_from_the_edge_of_the_board() {
    let mut scene = scene(&[[-7.0, 3.0], [15.0, 25.0], [15.0, 15.0], [-7.0, 17.0]]);
    scene.edge(&rectangle([0.0, 0.0], [40.0, 30.0]), &[]);
    let area = &filled(&scene)[0];
    let [away, near] = [0.05, -0.05].map(|by| mm(scene.board.rules.minimum.copper_to_edge.mm() + by, 13.0));
    assert!(is_copper(area, away) && !is_copper(area, near));
}

#[test]
fn t_fill_07_a_slit_in_an_outline_takes_nothing_away() {
    // It leads to a square hole, as older programs draw holes.
    let keyhole = [
        [5.0, 5.0],
        [15.0, 5.0],
        [15.0, 15.0],
        [5.0, 15.0],
        [5.0, 10.0],
        [8.0, 10.0],
        [8.0, 12.0],
        [12.0, 12.0],
        [12.0, 8.0],
        [8.0, 8.0],
        [8.0, 10.0],
        [5.0, 10.0],
    ];
    let area = &filled(&scene(&keyhole))[0];
    assert!(is_copper(area, mm(14.0, 14.0)) && is_copper(area, mm(6.0, 10.0)) && !is_copper(area, mm(10.0, 10.0)));
}
