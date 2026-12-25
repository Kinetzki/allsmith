//! T-DRC-09: what comes near to vias that have no ring of copper on every layer.

use allsmith_board_checker::check_new;
use allsmith_copper_geometry::testing::{Scene, long, rectangle};
use allsmith_electronics_model::{AreaKind, Forbidden, ViaRings};
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardRule, Sizes};

use crate::support::{at, last_via, problems, sizes, state, texts};

/// Four copper layers, and a via at 20, 20 with rings of 0.3 mm on the front and back and a hole of 0.15 mm.
fn board() -> (Scene, BoardItem) {
    let mut scene = Scene::new(4);
    scene.edge(&rectangle([0.0, 0.0], [50.0, 50.0]), &[]);
    let via = scene.via([20.0, 20.0], "F.Cu", "B.Cu");
    scene.with_rings(ViaRings::JoinedAndEnds);
    (scene, via)
}

/// Of another net, and so far away from the hole.
fn foreign(scene: &mut Scene, layer: &str, from_hole: f64) -> BoardItem {
    let x = 20.0 + 0.15 + from_hole + 0.1;
    scene.track_of("GND", layer, at(x, 10.0), at(x, 30.0))
}

fn summary(problems: &[BoardProblem]) -> Vec<(BoardRule, Option<Sizes>)> {
    problems.iter().map(|problem| (problem.rule, problem.sizes)).collect()
}

#[test]
fn t_drc_09_foreign_copper_keeps_away_from_the_hole_where_there_is_no_ring() {
    let cases = [
        (0.25, None, Some((BoardRule::Clearance, 0.1, 0.2))),
        (0.22, Some((BoardRule::HoleClearance, 0.22, 0.25)), Some((BoardRule::Clearance, 0.07, 0.2))),
        (0.15, Some((BoardRule::Clearance, 0.15, 0.2)), Some((BoardRule::ShortingItems, 0.0, 0.2))),
        (0.0, Some((BoardRule::ShortingItems, 0.0, 0.2)), Some((BoardRule::ShortingItems, 0.0, 0.2))),
    ];
    for (from_hole, without_ring, with_ring) in cases {
        for (layer, expected) in [("In1.Cu", without_ring), ("F.Cu", with_ring)] {
            let (mut scene, via) = board();
            let track = foreign(&mut scene, layer, from_hole);
            let found = problems(&scene);
            let expected = expected.map(|(rule, measured, needed)| (rule, Some(sizes(measured, needed))));
            assert_eq!(summary(&found), Vec::from_iter(expected), "{from_hole} mm on {layer}");
            assert!(found.iter().all(|problem| problem.items == [track, via]), "{from_hole} mm on {layer}: {found:?}");
        }
    }
}

#[test]
fn t_drc_09_the_text_names_the_hole() {
    let text = |from_hole: f64| {
        let (mut scene, _) = board();
        foreign(&mut scene, "In1.Cu", from_hole);
        texts(&problems(&scene)).join("; ")
    };
    assert_eq!(text(0.15), "the track of GND is 0.15 mm away from the hole of the via of SDA, but 0.2 mm are needed");
    assert_eq!(text(0.0), "the track of GND runs into the hole of the via of SDA");
}

#[test]
fn t_drc_09_what_is_joined_later_brings_the_ring_back() {
    let (mut scene, via) = board();
    let track = foreign(&mut scene, "In1.Cu", 0.25);
    assert_eq!(problems(&scene), []);
    scene.track("In1.Cu", [10.0, 20.0], [20.0, 20.0]);
    let found = problems(&scene);
    assert_eq!(summary(&found), [(BoardRule::Clearance, Some(sizes(0.1, 0.2)))]);
    assert_eq!(found[0].items, [track, via]);
}

#[test]
fn t_drc_09_two_vias_of_different_nets() {
    let beside = |rings: ViaRings, apart: f64| {
        let (mut scene, _) = board();
        scene.via_of("GND", [20.0 + apart, 20.0], "F.Cu", "B.Cu");
        scene.with_rings(rings);
        summary(&problems(&scene))
    };
    // From ring to ring on the outer layers, whatever the inner ones have.
    let too_near = [(BoardRule::Clearance, Some(sizes(0.1, 0.2)))];
    assert_eq!([ViaRings::All, ViaRings::JoinedAndEnds].map(|rings| beside(rings, 0.7)), [too_near, too_near]);
    // From the ring of the first to the hole of the second.
    assert_eq!(beside(ViaRings::Joined, 0.7), []);
    assert_eq!(beside(ViaRings::Joined, 0.6), [(BoardRule::Clearance, Some(sizes(0.15, 0.2)))]);
}

#[test]
fn t_drc_09_a_via_that_is_laid_again_keeps_its_missing_rings() {
    let (mut scene, via) = board();
    let track = foreign(&mut scene, "In1.Cu", 0.25);
    let laid_again = |scene: &Scene| {
        let (state, copper) = state(scene);
        check_new(&state, &copper, &[], &scene.board.vias)
    };
    assert_eq!(laid_again(&scene), []);
    last_via(&mut scene).rings = ViaRings::All;
    let found = laid_again(&scene);
    assert_eq!(summary(&found), [(BoardRule::Clearance, Some(sizes(0.1, 0.2)))]);
    assert_eq!(found[0].items, [via, track]);
}

#[test]
fn t_drc_09_a_new_track_beside_the_hole() {
    let new_at = |from_hole: f64, layer: &str| {
        let (mut scene, via) = board();
        let track = foreign(&mut scene, layer, from_hole);
        let new = scene.board.tracks.split_off(0);
        let (state, copper) = state(&scene);
        let found = check_new(&state, &copper, &new, &[]);
        assert!(found.iter().all(|problem| problem.items == [track, via]), "{found:?}");
        summary(&found)
    };
    assert_eq!(new_at(0.25, "In1.Cu"), []);
    assert_eq!(new_at(0.25, "F.Cu"), [(BoardRule::Clearance, Some(sizes(0.1, 0.2)))]);
    assert_eq!(new_at(0.15, "In1.Cu"), [(BoardRule::Clearance, Some(sizes(0.15, 0.2)))]);
}

#[test]
fn t_drc_09_a_keep_out_area_counts_the_hole_where_there_is_no_ring() {
    let found = |layers: &[&str], left: f64| {
        let (mut scene, via) = board();
        let area = scene.area(layers, &rectangle([left, 10.0], [30.0, 30.0]));
        area.kind = AreaKind::Keepout { forbids: Forbidden { vias: true, ..Forbidden::default() } };
        let area = BoardItem::Area(area.id);
        let found = problems(&scene);
        assert!(found.iter().all(|problem| problem.items == [via, area]), "{found:?}");
        let (state, copper) = state(&scene);
        assert_eq!(check_new(&state, &copper, &[], &scene.board.vias).len(), found.len());
        found.iter().map(|problem| problem.rule).collect::<Vec<_>>()
    };
    let (in_hole, in_ring) = (20.1, 20.2);
    assert_eq!(found(&["In1.Cu"], in_hole), [BoardRule::ItemsNotAllowed]);
    assert_eq!(found(&["In1.Cu"], in_ring), []);
    assert_eq!(found(&["F.Cu", "In1.Cu"], in_ring), [BoardRule::ItemsNotAllowed]);
    assert_eq!(found(&["F.Cu", "In1.Cu"], in_hole), [BoardRule::ItemsNotAllowed]);
}

#[test]
fn t_drc_09_the_smallest_ring_is_asked_for_wherever_there_may_be_one() {
    let (mut scene, _) = board();
    let via = last_via(&mut scene);
    (via.diameter, via.rings) = (long(0.5), ViaRings::Joined);
    via.hole = long(0.4);
    let found: Vec<_> = problems(&scene).iter().map(|problem| problem.rule).collect();
    assert_eq!(found, [BoardRule::AnnularWidth]);
}
