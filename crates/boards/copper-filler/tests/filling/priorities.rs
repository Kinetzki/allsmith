//! T-FILL-04: where two areas overlap, the one with the higher priority gets the space.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{NET, Scene, long, mm, points, rectangle, round, surface_pad};
use allsmith_electronics_model::{Patch, Side};
use allsmith_electronics_state::FilledArea;

use crate::support::{TOLERANCE, filled, gap, is_copper, rank, values};

/// The left one belongs to `NET`. They share the space from 10 to 20 mm.
fn two_areas(other_net: &str, ranks: [u32; 2]) -> Scene {
    let mut scene = Scene::new(2);
    let left = scene.area(&["F.Cu"], &rectangle([0.0, 0.0], [20.0, 10.0]));
    rank(left, ranks[0]);
    let right = scene.area_of(other_net, &["F.Cu"], &rectangle([10.0, 0.0], [30.0, 10.0]));
    rank(right, ranks[1]);
    scene.pad(surface_pad(round(1.0)), [2.0, 2.0], Side::Front);
    scene.pad_of(other_net, surface_pad(round(1.0)), [28.0, 2.0], Side::Front);
    scene
}

fn edge(x: f64) -> Patch {
    Patch::line(mm(x, 1.0), mm(x, 9.0), 0)
}

fn pair(scene: &Scene) -> [Arc<FilledArea>; 2] {
    filled(scene).try_into().unwrap()
}

#[test]
fn t_fill_04_foreign_areas_keep_their_distance() {
    for ranks in [[1, 0], [0, 1], [7, 3]] {
        let mut scene = two_areas("GND", ranks);
        scene.class(0.8, &["GND"]);
        let [left, right] = pair(&scene);
        let shared = mm(15.0, 5.0);
        let is_left = ranks[0] > ranks[1];
        assert_eq!((is_copper(&left, shared), is_copper(&right, shared)), (is_left, !is_left), "{ranks:?}");
        let (lower, border) = if is_left { (right, 20.0) } else { (left, 10.0) };
        let found = gap(&lower, &edge(border));
        assert!((8e5..=8e5 + TOLERANCE).contains(&found), "{ranks:?}: {found} nm");
    }
}

#[test]
fn t_fill_04_of_equal_ones_the_same_comes_first_each_time() {
    let scene = two_areas("GND", [2, 2]);
    let first = scene.board.areas.iter().max_by_key(|area| area.id).unwrap().id;
    for area in filled(&scene) {
        assert_eq!(is_copper(&area, mm(15.0, 5.0)), area.area == first);
    }
}

#[test]
fn t_fill_04_the_lower_one_uses_what_the_higher_one_leaves() {
    // A foreign track takes a strip of the higher area away, so the lower one comes nearer to the track.
    let mut scene = two_areas("GND", [0, 1]);
    scene.track_of("VCC", "F.Cu", mm(12.0, -1.0), mm(12.0, 11.0));
    let [left, right] = pair(&scene);
    // Between 10 and 11.4 mm the right area has no way to its pad, and the left one gets the room.
    assert_eq!((is_copper(&left, mm(11.0, 5.0)), is_copper(&right, mm(11.0, 5.0))), (true, false));
    assert!(is_copper(&right, mm(15.0, 5.0)));
    let found = gap(&left, &edge(12.0));
    assert!((6e5..=6e5 + TOLERANCE).contains(&found), "{found} nm from the middle of the track");
}

#[test]
fn t_fill_04_areas_of_one_net_share_a_border() {
    let mut scene = two_areas(NET, [0, 1]);
    let [left, right] = pair(&scene);
    assert!(!is_copper(&left, mm(10.01, 5.0)) && is_copper(&right, mm(10.01, 5.0)), "no copper lies twice");
    assert!(gap(&left, &edge(10.0)) < TOLERANCE);
    let copper = scene.copper().with_areas(&[left, right]);
    assert_eq!(copper.groups(&NET.into()).len(), 1, "they touch, so one net it is");
    assert_eq!(copper.open_connections(), []);

    // The lower one fills the cut-out of the higher one.
    Arc::make_mut(&mut scene.board.areas[1]).cutouts = vec![points(&rectangle([12.0, 3.0], [16.0, 7.0]))];
    let [left, right] = pair(&scene);
    assert_eq!((is_copper(&left, mm(14.0, 5.0)), is_copper(&right, mm(14.0, 5.0))), (true, false));
}

#[test]
fn t_fill_04_together_areas_of_one_net_leave_no_gap() {
    // Next to the higher area there is a strip of 0.1 mm, less than the smallest width.
    let mut scene = Scene::new(2);
    let lower = scene.area(&["F.Cu"], &rectangle([0.0, 0.0], [20.0, 10.0]));
    values(lower).clearance = long(0.3);
    let higher = scene.area(&["F.Cu"], &rectangle([0.1, 0.0], [20.0, 10.0]));
    rank(higher, 1);
    values(higher).clearance = long(1.0);
    scene.pad(surface_pad(round(1.0)), [2.0, 2.0], Side::Front);
    scene.pad(surface_pad(round(1.0)), [18.0, 2.0], Side::Front);
    scene.track_of("VCC", "F.Cu", mm(10.0, -1.0), mm(10.0, 11.0));
    let [lower, higher] = pair(&scene);
    assert_eq!((is_copper(&lower, mm(0.05, 5.0)), is_copper(&higher, mm(0.05, 5.0))), (true, false));
    // The higher one keeps 1 mm away from the track, and the lower one 0.3 mm.
    assert_eq!((is_copper(&lower, mm(9.2, 5.0)), is_copper(&higher, mm(9.2, 5.0))), (true, false));
    let copper = scene.copper().with_areas(&[lower, higher]);
    assert_eq!(copper.groups(&NET.into()).len(), 2, "one on each side of the track");
}

#[test]
fn t_fill_04_the_same_area_twice_leaves_nothing_to_the_lower_one() {
    let mut scene = two_areas(NET, [0, 1]);
    let outline = points(&[[0.0, 0.0], [30.0, 0.3], [29.7, 10.0], [0.4, 9.1]]);
    scene.board.areas.iter_mut().for_each(|area| Arc::make_mut(area).outline = outline.clone());
    scene.track_of("VCC", "F.Cu", mm(3.0, 7.0), mm(26.1, 6.3));
    let [lower, higher] = pair(&scene);
    assert_eq!((lower.pieces.len(), higher.pieces.len()), (0, 1), "{:?}", lower.pieces);
}

#[test]
fn t_fill_04_equal_areas_of_one_net_lie_on_top_of_each_other() {
    let [left, right] = pair(&two_areas(NET, [3, 3]));
    assert!(is_copper(&left, mm(15.0, 5.0)) && is_copper(&right, mm(15.0, 5.0)));
}

#[test]
fn t_fill_04_a_higher_area_can_lie_within_a_lower_one() {
    let mut scene = Scene::new(2);
    scene.area(&["F.Cu"], &rectangle([0.0, 0.0], [30.0, 30.0]));
    let inner = scene.area_of("GND", &["F.Cu"], &rectangle([10.0, 10.0], [20.0, 20.0]));
    rank(inner, 1);
    values(inner).clearance = long(0.3);
    scene.pad(surface_pad(round(1.0)), [2.0, 2.0], Side::Front);
    scene.pad_of("GND", surface_pad(round(1.0)), [15.0, 15.0], Side::Front);
    let [outer, inner] = pair(&scene);
    // One for the inner area, and four between the spokes of the pad.
    assert_eq!((outer.pieces.len(), outer.pieces[0].holes.len()), (1, 5));
    assert!(is_copper(&inner, mm(12.0, 12.0)) && !is_copper(&outer, mm(12.0, 12.0)));
    let ring = &inner.pieces[0].outline;
    let nearest = ring.iter().zip(ring.iter().cycle().skip(1)).map(|(a, b)| gap(&outer, &Patch::line(*a, *b, 0)));
    let nearest = nearest.fold(f64::INFINITY, f64::min);
    assert!((5e5..=5e5 + TOLERANCE).contains(&nearest), "the outer one asks for 0.5 mm: {nearest} nm");
}
