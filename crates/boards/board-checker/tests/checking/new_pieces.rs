//! T-DRC-08: tracks and vias that are about to be added.

use std::sync::Arc;

use allsmith_board_checker::check_new;
use allsmith_copper_geometry::testing::{NET, Scene, long, mm, rectangle, round, surface_pad};
use allsmith_electronics_model::{AreaKind, CopperLayer, Forbidden, Point, Side, Track, TrackId, Via, ViaId, ViaRings};
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardRule, Severity, Sizes};

use crate::support::{at, bare_hole, board, rules, sizes, state};

fn track(net: &str, from: [f64; 2], to: [f64; 2]) -> Track {
    let [from, to] = [from, to].map(|[x, y]| mm(x, y));
    Track { id: TrackId::new(), net: Some(net.into()), layer: CopperLayer::FRONT, width: long(0.2), from, to }
}

fn via(net: &str, at: [f64; 2]) -> Via {
    let (from, to) = (CopperLayer::FRONT, CopperLayer::BACK);
    let (diameter, hole) = (long(0.6), long(0.3));
    Via {
        id: ViaId::new(),
        net: Some(net.into()),
        at: mm(at[0], at[1]),
        diameter,
        hole,
        from,
        to,
        rings: ViaRings::All,
    }
}

fn first_problems(scene: &Scene, tracks: &[Track], vias: &[Via]) -> Vec<BoardProblem> {
    let (state, copper) = state(scene);
    let tracks: Vec<_> = tracks.iter().cloned().map(Arc::new).collect();
    let vias: Vec<_> = vias.iter().cloned().map(Arc::new).collect();
    check_new(&state, &copper, &tracks, &vias)
}

/// A pad of VCC, a hole for a screw and a keep-out area.
fn crowded() -> (Scene, [BoardItem; 3]) {
    let mut scene = board();
    let pad = scene.pad_of("VCC", surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
    let hole = bare_hole(&mut scene, [10.0, 20.0]);
    let area = scene.area(&["F.Cu"], &rectangle([30.0, 0.0], [40.0, 40.0]));
    area.kind = AreaKind::Keepout { forbids: Forbidden { tracks: true, vias: true, ..Default::default() } };
    let area = BoardItem::Area(area.id);
    (scene, [pad, hole, area])
}

#[test]
fn t_drc_08_the_first_rule_that_a_new_track_or_via_breaks() {
    let (scene, [pad, hole, area]) = crowded();
    let narrow = Track { width: long(0.08), ..track("GND", [15.0, 10.0], [50.0, 10.0]) };
    type Expected = (BoardRule, Option<BoardItem>, Point, Option<Sizes>);
    let of_tracks: [(&str, Track, Option<Expected>); 9] = [
        (
            "touches a foreign pad",
            track("GND", [5.0, 10.0], [9.5, 10.0]),
            Some((BoardRule::ShortingItems, Some(pad), at(9.55, 10.0), Some(sizes(0.0, 0.2)))),
        ),
        (
            "too near to a foreign pad",
            track("GND", [5.0, 10.0], [9.3, 10.0]),
            Some((BoardRule::Clearance, Some(pad), at(9.45, 10.0), Some(sizes(0.1, 0.2)))),
        ),
        (
            "too near to a hole",
            track("GND", [5.0, 20.0], [9.2, 20.0]),
            Some((BoardRule::HoleClearance, Some(hole), at(9.4, 20.0), Some(sizes(0.2, 0.25)))),
        ),
        (
            "too near to the edge",
            track("GND", [5.0, 5.0], [5.0, 0.5]),
            Some((BoardRule::CopperEdgeClearance, None, at(5.0, 0.2), Some(sizes(0.4, 0.5)))),
        ),
        (
            "in a keep-out area",
            track("GND", [35.0, 10.0], [38.0, 10.0]),
            Some((BoardRule::ItemsNotAllowed, Some(area), at(35.0, 10.0), None)),
        ),
        ("below a keep-out area", Track { layer: CopperLayer::BACK, ..track("GND", [35.0, 10.0], [38.0, 10.0]) }, None),
        // It also crosses the keep-out area.
        ("too narrow", narrow, Some((BoardRule::TrackWidth, None, at(32.5, 10.0), Some(sizes(0.08, 0.1))))),
        ("to a pad of its own net", track("VCC", [5.0, 10.0], [10.0, 10.0]), None),
        ("just far enough away", track("GND", [5.0, 10.0], [9.2, 10.0]), None),
    ];
    for (name, new, expected) in of_tracks {
        let found = first_problems(&scene, std::slice::from_ref(&new), &[]);
        let found: Vec<_> =
            found.iter().map(|problem| (problem.rule, &*problem.items, problem.at, problem.sizes)).collect();
        let items = |other: Option<BoardItem>| [Some(BoardItem::Track(new.id)), other].into_iter().flatten().collect();
        let items: Vec<BoardItem> = items(expected.and_then(|(_, other, ..)| other));
        let expected: Vec<_> = expected.iter().map(|(rule, _, at, sizes)| (*rule, &*items, *at, *sizes)).collect();
        assert_eq!(found, expected, "a track {name}");
    }
}

#[test]
fn t_drc_08_the_same_for_vias() {
    let (scene, [pad, hole, area]) = crowded();
    type Expected = (BoardRule, Option<BoardItem>);
    let of_vias: [(&str, Via, Option<Expected>); 8] = [
        ("on a foreign pad", via("GND", [10.0, 10.0]), Some((BoardRule::ShortingItems, Some(pad)))),
        ("too near to a hole", via("GND", [11.0, 20.0]), Some((BoardRule::HoleClearance, Some(hole)))),
        ("over the edge", via("GND", [0.2, 50.0]), Some((BoardRule::CopperEdgeClearance, None))),
        ("in a keep-out area", via("GND", [35.0, 10.0]), Some((BoardRule::ItemsNotAllowed, Some(area)))),
        ("too small", Via { diameter: long(0.4), ..via("GND", [20.0, 20.0]) }, Some((BoardRule::ViaDiameter, None))),
        (
            "with a thin ring",
            Via { hole: long(0.5), ..via("GND", [20.0, 20.0]) },
            Some((BoardRule::AnnularWidth, None)),
        ),
        (
            "with a small hole",
            Via { hole: long(0.2), ..via("GND", [20.0, 20.0]) },
            Some((BoardRule::DrillOutOfRange, None)),
        ),
        ("on a pad of its own net", via("VCC", [10.0, 10.0]), None),
    ];
    for (name, new, expected) in of_vias {
        let found = first_problems(&scene, &[], std::slice::from_ref(&new));
        let found: Vec<_> = found.into_iter().map(|problem| (problem.rule, problem.items)).collect();
        let own = BoardItem::Via(new.id);
        let expected = expected.map(|(rule, other)| (rule, [Some(own), other].into_iter().flatten().collect()));
        assert_eq!(found, Vec::from_iter(expected), "a via {name}");
    }
}

#[test]
fn t_drc_08_the_hole_of_a_new_via_is_too_near_to_copper() {
    let mut scene = board();
    scene.board.rules.minimum.copper_to_hole = long(0.4);
    let old = scene.track("F.Cu", [10.0, 10.0], [20.0, 10.0]);
    // 0.2 mm between the copper of both, and 0.35 mm from the track to the hole.
    let new = via("GND", [15.0, 10.6]);
    let found = first_problems(&scene, &[], std::slice::from_ref(&new));
    let [problem] = &found[..] else { panic!("{found:?}") };
    assert_eq!((problem.rule, problem.sizes), (BoardRule::HoleClearance, Some(sizes(0.35, 0.4))));
    assert_eq!(problem.items, [BoardItem::Via(new.id), old], "the new one comes first");
}

#[test]
fn t_drc_08_what_touches_comes_before_holes_and_distances() {
    let (mut scene, [pad, hole, _]) = crowded();
    scene.track_of("CLK", "F.Cu", at(5.0, 11.0), at(9.0, 11.0));
    let near_both = track("GND", [5.0, 10.75], [9.75, 10.35]);
    let found = first_problems(&scene, &[near_both], &[]);
    assert_eq!((rules(&found), found[0].items[1]), (vec![BoardRule::ShortingItems], pad));

    // 0.05 mm away from the pad and 0.1 mm from the hole.
    let beside_both = track("GND", [9.35, 10.0], [9.3, 20.0]);
    let found = first_problems(&scene, &[beside_both], &[]);
    assert_eq!((rules(&found), found[0].items[1]), (vec![BoardRule::HoleClearance], hole));
}

#[test]
fn t_drc_08_the_hole_of_a_new_via_asks_for_the_distance_of_its_net() {
    let mut scene = board();
    scene.class(0.5, &["HIGH"]);
    scene.track_of("GND", "F.Cu", at(10.0, 10.0), at(20.0, 10.0));
    // 0.3 mm between the copper of both, and 0.45 mm from the track to the hole.
    let found = first_problems(&scene, &[], &[via("HIGH", [15.0, 10.7])]);
    assert_eq!((rules(&found), found[0].sizes), (vec![BoardRule::HoleClearance], Some(sizes(0.45, 0.5))));
}

#[test]
fn t_drc_08_new_pieces_are_compared_with_each_other() {
    let (first, second) = (track("GND", [50.0, 50.0], [60.0, 50.0]), track("VCC", [55.0, 45.0], [55.0, 55.0]));
    let next = track("VCC", [55.0, 55.0], [60.0, 55.0]);
    let foreign = via("GND", [60.0, 55.2]);
    let items = [first.id, second.id, next.id].map(BoardItem::Track);
    let found = first_problems(&board(), &[first, second, next], std::slice::from_ref(&foreign));
    let expected = [
        (BoardRule::TracksCrossing, vec![items[0], items[1]]),
        (BoardRule::TracksCrossing, vec![items[1], items[0]]),
        (BoardRule::ShortingItems, vec![items[2], BoardItem::Via(foreign.id)]),
        (BoardRule::ShortingItems, vec![BoardItem::Via(foreign.id), items[2]]),
    ];
    assert_eq!(found.into_iter().map(|problem| (problem.rule, problem.items)).collect::<Vec<_>>(), expected);
}

#[test]
fn t_drc_08_new_pieces_keep_away_from_the_holes_of_each_other() {
    let mut scene = board();
    scene.board.rules.minimum.copper_to_hole = long(0.4);
    // 0.2 mm between the copper of both, and 0.35 mm from the track to the hole.
    let (beside, between) = (track("VCC", [10.0, 10.0], [20.0, 10.0]), via("GND", [15.0, 10.6]));
    let items = [BoardItem::Track(beside.id), BoardItem::Via(between.id)];
    let found = first_problems(&scene, &[beside], &[between]);
    assert_eq!(rules(&found), [BoardRule::HoleClearance; 2]);
    assert_eq!((&*found[0].items, &*found[1].items), (&items[..], &[items[1], items[0]][..]));

    let beside_each_other = [20.0, 20.5].map(|x| via("GND", [x, 20.0]));
    assert_eq!(rules(&first_problems(&board(), &[], &beside_each_other)), [BoardRule::HoleToHole; 2]);
}

#[test]
fn t_drc_08_pieces_may_change_places() {
    let mut scene = board();
    for (net, y) in [("GND", 10.0), ("VCC", 20.0)] {
        scene.track_of(net, "F.Cu", at(10.0, y), at(20.0, y));
        scene.via_of(net, [30.0, y], "F.Cu", "B.Cu");
    }
    let mut tracks = [0, 1].map(|index| (*scene.board.tracks[index]).clone());
    let mut vias = [0, 1].map(|index| (*scene.board.vias[index]).clone());
    for (piece, y) in [(0, 20.0), (1, 10.0)] {
        (tracks[piece].from, tracks[piece].to, vias[piece].at) = (at(10.0, y), at(20.0, y), at(30.0, y));
    }
    assert_eq!(first_problems(&scene, &tracks, &vias), []);
}

#[test]
fn t_drc_08_a_piece_may_lie_on_the_board_already_or_be_moved() {
    let mut scene = board();
    scene.pad_of("VCC", surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
    scene.track_of("GND", "F.Cu", at(5.0, 10.0), at(9.5, 10.0));
    let on_board = (*scene.board.tracks[0]).clone();
    assert_eq!(rules(&first_problems(&scene, std::slice::from_ref(&on_board), &[])), [BoardRule::ShortingItems]);

    // The board still has both at their old places.
    scene.track_of("CLK", "F.Cu", at(5.0, 20.0), at(9.5, 20.0));
    let away = Track { to: at(8.0, 10.0), ..on_board };
    let other = Track { from: at(5.0, 10.4), to: at(8.0, 10.4), ..(*scene.board.tracks[1]).clone() };
    assert_eq!(first_problems(&scene, &[away, other], &[]), []);
}

#[test]
fn t_drc_08_warnings_come_last() {
    let mut scene = board();
    let old = scene.via_of("GND", [20.0, 20.0], "F.Cu", "B.Cu");
    let near = via("GND", [20.5, 20.0]);
    let found = first_problems(&scene, &[], std::slice::from_ref(&near));
    let [problem] = &found[..] else { panic!("{found:?}") };
    assert_eq!((problem.rule, problem.severity), (BoardRule::HoleToHole, Severity::Warning));
    assert_eq!(problem.items, [BoardItem::Via(near.id), old]);

    let too_near = scene.pad_of("VCC", surface_pad(round(1.0)), [21.4, 20.0], Side::Front);
    let found = first_problems(&scene, &[], std::slice::from_ref(&near));
    assert_eq!((rules(&found), found[0].items[1]), (vec![BoardRule::Clearance], too_near));
}

#[test]
fn t_drc_08_nothing_new_and_nothing_wrong() {
    let (scene, _) = crowded();
    assert_eq!(first_problems(&scene, &[], &[]), []);
    let free = Track { net: None, ..track(NET, [50.0, 50.0], [60.0, 50.0]) };
    assert_eq!(first_problems(&scene, &[free], &[via(NET, [60.0, 60.0])]), []);
}
