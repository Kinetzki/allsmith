//! T-ELBUILD-01: only what a change concerns is worked out again.

use std::sync::{
    Arc,
    atomic::{AtomicUsize, Ordering},
};

use allsmith_copper_filler::{Ground, fill};
use allsmith_copper_geometry::testing::{Scene, mm, rectangle, round, surface_pad};
use allsmith_electronics_model::Side;
use allsmith_electronics_state::FilledArea;

use crate::support::{filled, filled_again, is_copper};

fn is_same(before: &[Arc<FilledArea>], after: &[Arc<FilledArea>]) -> Vec<bool> {
    before.iter().zip(after).map(|(before, after)| Arc::ptr_eq(before, after)).collect()
}

/// Areas on both sides at the left, and one on the front at the right.
fn three() -> Scene {
    let mut scene = Scene::new(2);
    scene.area(&["F.Cu", "B.Cu"], &rectangle([0.0, 0.0], [10.0, 10.0]));
    scene.area(&["F.Cu"], &rectangle([20.0, 0.0], [30.0, 10.0]));
    for x in [5.0, 25.0] {
        scene.pad(surface_pad(round(1.0)), [x, 5.0], Side::Front);
    }
    scene.pad(surface_pad(round(1.0)), [5.0, 5.0], Side::Back);
    scene
}

#[test]
fn t_elbuild_01_areas_away_from_a_change_stay_the_same() {
    let mut scene = three();
    let before = filled(&scene);
    assert_eq!(is_same(&before, &filled_again(&scene, &before)), [true; 3], "nothing has changed");

    scene.track_of("GND", "F.Cu", mm(8.0, -2.0), mm(8.0, 12.0));
    let after = filled_again(&scene, &before);
    assert_eq!(is_same(&before, &after), [false, true, true], "a foreign track on the front at the left");
    assert_eq!(after, filled(&scene), "the same as from nothing");

    scene.track("F.Cu", [22.0, 2.0], [28.0, 2.0]);
    let last = filled_again(&scene, &after);
    assert_eq!(is_same(&after, &last), [true; 3], "a track of their own net changes no copper");
}

#[test]
fn t_elbuild_01_a_new_way_brings_an_island_back() {
    let mut scene = three();
    scene.track_of("GND", "F.Cu", mm(8.0, -2.0), mm(8.0, 12.0));
    let before = filled(&scene);
    let right_of_the_track = mm(9.0, 5.0);
    assert!(!is_copper(&before[0], right_of_the_track));
    scene.via([9.0, 2.0], "F.Cu", "B.Cu");
    let after = filled_again(&scene, &before);
    assert!(is_copper(&after[0], right_of_the_track));
    assert_eq!(after[0].mark, before[0].mark, "without cutting anything again");
}

#[test]
fn t_elbuild_01_a_net_with_another_name_keeps_the_copper() {
    let mut scene = three();
    let before = filled(&scene);
    for footprint in &mut scene.footprints {
        Arc::make_mut(footprint).nets = vec![Some("SCL".into())];
    }
    for area in &mut scene.board.areas {
        let allsmith_electronics_model::AreaKind::Copper { net, .. } = &mut Arc::make_mut(area).kind else { panic!() };
        *net = Some("SCL".into());
    }
    let after = filled_again(&scene, &before);
    for (before, after) in before.iter().zip(&after) {
        assert_eq!((&before.pieces, before.mark), (&after.pieces, after.mark));
        assert_eq!(after.net, Some("SCL".into()));
    }
}

#[test]
fn t_elbuild_06_work_that_is_no_longer_wanted_ends() {
    let scene = three();
    let copper = &scene.copper();
    let ground = Ground { board: &scene.board, outline: &scene.outline, footprints: &scene.footprints, copper };
    let asked = AtomicUsize::new(0);
    let until = |last: usize| fill(&ground, &[], &|| asked.fetch_add(1, Ordering::Relaxed) < last);
    assert_eq!(until(0), None);
    asked.store(0, Ordering::Relaxed);
    assert_eq!(until(2), None, "in the middle of it");
    asked.store(0, Ordering::Relaxed);
    assert!(until(100).is_some());
}
