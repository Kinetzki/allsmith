//! T-DRC-02: copper of different nets that touches.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{NET, Scene, footprint, long, mm, pad, placed, rectangle, round, surface_pad};
use allsmith_electronics_model::{Layer, LayerDrawing, NetName, Pad, PadKind, Point, Shape, Side};
use allsmith_electronics_state::{BoardItem, BoardRule, PlacedFootprint, Severity};

use crate::support::{at, board, last_footprint, last_track, last_via, problems, rules, sizes, state};

#[test]
fn t_drc_02_copper_of_two_nets_that_touches_is_an_error() {
    type Build = fn(&mut Scene) -> Vec<BoardItem>;
    let track_on_pad: Build = |scene| {
        let pad = scene.pad_of("VCC", surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
        vec![scene.track_of("GND", "F.Cu", at(5.0, 10.0), at(10.0, 10.0)), pad]
    };
    let crossing_tracks: Build = |scene| {
        let mut tracks = vec![
            scene.track_of("GND", "F.Cu", at(10.0, 10.0), at(20.0, 10.0)),
            scene.track_of("VCC", "F.Cu", at(12.0, 7.0), at(16.0, 15.0)),
        ];
        tracks.sort();
        tracks
    };
    let via_through_track: Build = |scene| {
        let via = scene.via_of("VCC", [15.0, 10.0], "F.Cu", "B.Cu");
        vec![scene.track_of("GND", "B.Cu", at(10.0, 10.0), at(20.0, 10.0)), via]
    };
    let cases = [
        ("a track on a foreign pad", track_on_pad, BoardRule::ShortingItems, at(10.0, 10.0), "F.Cu"),
        ("crossing tracks", crossing_tracks, BoardRule::TracksCrossing, at(13.5, 10.0), "F.Cu"),
        ("a via through a foreign track", via_through_track, BoardRule::ShortingItems, at(15.0, 10.0), "B.Cu"),
    ];
    for (name, build, rule, place, layer) in cases {
        let mut scene = board();
        let items = build(&mut scene);
        let found = problems(&scene);
        let [problem] = &found[..] else { panic!("{name}: {found:?}") };
        assert_eq!((problem.rule, problem.severity, &problem.items), (rule, Severity::Error, &items), "{name}");
        assert_eq!(problem.sizes, Some(sizes(0.0, 0.2)), "{name}");
        assert_eq!((problem.at, problem.layer), (place, Some(layer.parse::<Layer>().unwrap())), "{name}");
        assert!(problem.text.contains("GND") && problem.text.contains("VCC"), "{name}: {}", problem.text);
    }
}

#[test]
fn pads_with_the_same_number_are_one_pad() {
    let mut scene = board();
    let hole = |x: f64| Pad { at: mm(x, 0.0), ..pad(PadKind::Through, Point::ORIGIN, round(1.4), &["F.Cu", "B.Cu"]) };
    let twins = placed(footprint(vec![hole(0.0), hole(1.3)]), mm(10.0, 10.0), 0, Side::Front);
    scene.footprint(PlacedFootprint { nets: vec![None, None], ..twins });
    assert_eq!(problems(&scene), []);
    last_footprint(&mut scene).nets = vec![Some("GND".into()), Some("VCC".into())];
    assert_eq!(problems(&scene), []);

    for numbers in [["1", "2"], ["", ""]] {
        let mut own = (*last_footprint(&mut scene).footprint).clone();
        own.pads.iter_mut().zip(numbers).for_each(|(pad, number)| pad.number = number.into());
        last_footprint(&mut scene).footprint = own.into();
        assert_eq!(rules(&problems(&scene)), [BoardRule::ShortingItems], "{numbers:?}");
    }
}

#[test]
fn drawings_of_components_may_touch() {
    let mut scene = board();
    for angle in [0, 90] {
        let mut dash = footprint(Vec::new());
        dash.drawings.push(LayerDrawing {
            layer: "F.Cu".parse().unwrap(),
            shape: Shape::Lines { points: vec![mm(-1.0, 0.0), mm(1.0, 0.0)] },
            width: long(0.2),
            filled: false,
        });
        scene.footprint(placed(dash, mm(10.0, 10.0), angle, Side::Front));
    }
    assert_eq!(state(&scene).1.shapes().len(), 2);
    assert_eq!(problems(&scene), []);
}

#[test]
fn copper_without_a_net_counts_as_in_kicad() {
    type Build = fn(&mut Scene, Option<&str>);
    let pad: Build = |scene, net| {
        scene.pad(surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
        last_footprint(scene).nets = vec![net.map(NetName::new)];
    };
    let track: Build = |scene, net| {
        scene.track("F.Cu", [10.4, 10.0], [20.0, 10.0]);
        last_track(scene).net = net.map(NetName::new);
    };
    let via: Build = |scene, net| {
        scene.via([10.4, 10.0], "F.Cu", "B.Cu");
        last_via(scene).net = net.map(NetName::new);
    };
    let drawing: Build = |scene, net| {
        scene.drawing("F.Cu", Shape::Lines { points: vec![mm(10.4, 10.0), mm(20.0, 10.0)] }, 0.2, false);
        scene.board.drawings.last_mut().map(Arc::make_mut).expect("one was just added").net = net.map(NetName::new);
    };
    let (short, too_near) = (Some(BoardRule::ShortingItems), Some(BoardRule::Clearance));
    let cases = [
        ("two pads without a net are two pins", pad, None, pad, None, too_near),
        ("one of two pads has a net", pad, None, pad, Some(NET), too_near),
        ("both pads have one", pad, Some("GND"), pad, Some(NET), short),
        ("a track without a net may lead to a pad", pad, None, track, None, None),
        ("a track with one may not", pad, None, track, Some(NET), short),
        ("a drawing is no way to a pad", pad, None, drawing, None, short),
        ("a track and a drawing", track, None, drawing, None, None),
        ("two drawings", drawing, None, drawing, None, None),
        ("two drawings, one with a net", drawing, None, drawing, Some(NET), short),
        ("two vias", via, None, via, None, None),
        ("a via in a pad is a hole in it", pad, None, via, None, Some(BoardRule::HoleClearance)),
        ("the same with one net", pad, Some(NET), via, Some(NET), None),
    ];
    for (name, first, of_first, second, of_second, expected) in cases {
        let mut scene = board();
        first(&mut scene, of_first);
        second(&mut scene, of_second);
        let mut found = rules(&problems(&scene));
        found.retain(|rule| *rule != BoardRule::HolesCoLocated);
        assert_eq!(found, Vec::from_iter(expected), "{name}");
    }
}

#[test]
fn one_pair_of_items_is_one_problem_where_it_is_worst() {
    let mut scene = Scene::new(4);
    scene.edge(&rectangle([0.0, 0.0], [100.0, 100.0]), &[]);
    // It shares four layers with the via, and its hole is too near as well.
    let hole = pad(PadKind::Through, Point::ORIGIN, round(1.6), &["*.Cu"]);
    let pad = scene.pad_of("VCC", hole, [10.0, 10.0], Side::Front);
    let via = scene.via_of("GND", [10.8, 10.0], "F.Cu", "B.Cu");
    let found = problems(&scene);
    assert_eq!(rules(&found), [BoardRule::ShortingItems, BoardRule::HoleToHole]);
    assert_eq!((&found[0].items, found[0].layer), (&vec![via, pad], Some("F.Cu".parse().unwrap())));
}

#[test]
fn a_component_without_a_place_is_not_checked() {
    let mut scene = board();
    scene.pad_of("VCC", surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
    last_footprint(&mut scene).is_placed = false;
    scene.track_of("GND", "F.Cu", at(5.0, 10.0), at(10.0, 10.0));
    assert_eq!(rules(&problems(&scene)), [BoardRule::NotPlaced]);
    assert_eq!(state(&scene).1.shapes().len(), 2, "its copper is there all the same");
}
