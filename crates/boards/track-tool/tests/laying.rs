//! T-TRACK-*: what a click would lay.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{
    NET, Scene, footprint, layers, long, mm, pad, placed, rectangle, round, surface_pad,
};
use allsmith_electronics_model::{
    AreaId, CopperLayer, LayerSet, NamedClass, NetClass, NetName, PadKind, Point, Region, Side, ViaRings,
};
use allsmith_electronics_state::{BoardItem, BoardRule, BoardState, FilledArea, PlacedFootprint};
use allsmith_track_tool::{Bend, LaidTrack, TrackRequest, lay};

const START: [f64; 2] = [10.0, 10.0];

/// 100 x 100 mm, with a pad of `NET` at `START`.
fn board() -> (Scene, BoardItem) {
    let mut scene = Scene::new(2);
    scene.edge(&rectangle([0.0, 0.0], [100.0, 100.0]), &[]);
    let start = scene.pad(surface_pad(round(1.0)), START, Side::Front);
    (scene, start)
}

/// On the front from `START`, with a grid of 0.1 mm.
fn to(x: f64, y: f64) -> TrackRequest {
    TrackRequest {
        start: Some(mm(START[0], START[1])),
        pointer: mm(x, y),
        layer: CopperLayer::FRONT,
        shown: LayerSet::default(),
        next_layer: None,
        width: None,
        bend: Bend::Straight,
        grid: long(0.1),
        reach: long(0.2),
    }
}

fn laid(scene: &Scene, request: &TrackRequest) -> LaidTrack {
    laid_with(scene, &[], request)
}

fn laid_with(scene: &Scene, areas: &[Arc<FilledArea>], request: &TrackRequest) -> LaidTrack {
    let copper = scene.copper().with_areas(areas);
    let state = BoardState {
        board: Arc::new(scene.board.clone()),
        outline: scene.outline.clone(),
        footprints: scene.footprints.clone(),
        open_connections: Vec::new(),
        areas: areas.to_vec(),
        bare_vias: copper.bare_vias().clone(),
        problems: Vec::new(),
        is_settled: true,
    };
    lay(&state, &copper, request)
}

/// Every corner of the track, from the start on.
fn corners(laid: &LaidTrack) -> Vec<Point> {
    for pair in laid.tracks.windows(2) {
        assert_eq!(pair[0].to, pair[1].from);
    }
    laid.tracks.first().map(|track| track.from).into_iter().chain(laid.tracks.iter().map(|track| track.to)).collect()
}

fn net(name: &str) -> Option<NetName> {
    Some(name.into())
}

/// In millimetres.
type Place = [f64; 2];

#[test]
fn t_track_01_at_most_two_pieces_to_the_grid_point_next_to_the_pointer() {
    let (scene, _) = board();
    let cases: [(&str, Place, &[Place]); 12] = [
        ("east", [15.04, 10.04], &[START, [15.0, 10.0]]),
        ("north east", [15.04, 14.96], &[START, [15.0, 15.0]]),
        ("north", [9.96, 15.0], &[START, [10.0, 15.0]]),
        ("north west", [5.0, 15.0], &[START, [5.0, 15.0]]),
        ("west", [5.01, 9.99], &[START, [5.0, 10.0]]),
        ("south west", [5.0, 5.0], &[START, [5.0, 5.0]]),
        ("south", [10.0, 5.0], &[START, [10.0, 5.0]]),
        ("south east", [15.0, 5.0], &[START, [15.0, 5.0]]),
        ("in between, flat", [18.0, 13.0], &[START, [15.0, 10.0], [18.0, 13.0]]),
        ("in between, steep", [8.0, 4.0], &[START, [10.0, 6.0], [8.0, 4.0]]),
        ("where it began", [10.6, 10.6], &[START, [10.6, 10.6]]),
        ("in the pad where it began", [10.3, 10.1], &[]),
    ];
    for (name, [x, y], expected) in cases {
        let laid = laid(&scene, &to(x, y));
        assert_eq!(corners(&laid), expected.iter().map(|[x, y]| mm(*x, *y)).collect::<Vec<_>>(), "{name}");
        assert_eq!((laid.net, laid.problems), (net(NET), vec![]), "{name}");
    }
}

#[test]
fn t_track_01_the_bend_can_come_first() {
    let (scene, _) = board();
    let turned = TrackRequest { bend: Bend::Diagonal, ..to(18.0, 13.0) };
    assert_eq!(corners(&laid(&scene, &turned)), [mm(10.0, 10.0), mm(13.0, 13.0), mm(18.0, 13.0)]);
}

#[test]
fn t_track_01_without_a_grid_and_with_an_own_width() {
    let (scene, _) = board();
    let free = TrackRequest { grid: long(0.0), width: Some(long(0.5)), ..to(15.012345, 10.0) };
    let laid = laid(&scene, &free);
    assert_eq!((laid.end.at, laid.end.item), (mm(15.012345, 10.0), None));
    assert_eq!(laid.tracks[0].width, long(0.5));
}

#[test]
fn t_track_02_it_ends_exactly_on_what_is_under_the_pointer() {
    let (mut scene, _) = board();
    let pad = scene.pad(surface_pad(round(1.0)), [20.033, 15.071], Side::Front);
    let via = scene.via([30.017, 20.0], "F.Cu", "B.Cu");
    let track = scene.track("F.Cu", [40.013, 20.0], [50.013, 30.0]);
    let on_the_back = scene.track("B.Cu", [60.0, 20.0], [70.0, 20.0]);
    let cases = [
        ("a pad, far from its middle", [20.4, 15.3], mm(20.033, 15.071), Some(pad)),
        ("a via, just beside it", [30.45, 20.0], mm(30.017, 20.0), Some(via)),
        ("an end of a track", [40.15, 20.1], mm(40.013, 20.0), Some(track)),
        ("the middle of a track", [45.1, 25.1], mm(45.1065, 25.0935), Some(track)),
        ("a track on another layer", [65.0, 20.0], mm(65.0, 20.0), None),
        ("nothing", [20.8, 15.8], mm(20.8, 15.8), None),
    ];
    for (name, [x, y], at, item) in cases {
        let laid = laid(&scene, &to(x, y));
        assert_eq!((laid.end.at, laid.end.item), (at, item), "{name}");
        assert_eq!(corners(&laid).last(), Some(&at), "{name}");
        assert_eq!(laid.problems, [], "{name}");
    }
    assert_ne!(Some(on_the_back), Some(track));
}

#[test]
fn t_track_02_a_via_without_a_ring_is_there_with_its_hole() {
    let (mut scene, _) = board();
    let via = scene.via([20.0, 10.0], "F.Cu", "B.Cu");
    scene.with_rings(ViaRings::Joined);
    let into_hole = laid(&scene, &TrackRequest { next_layer: Some(CopperLayer::BACK), ..to(20.2, 10.2) });
    assert_eq!((into_hole.end.at, into_hole.end.item), (mm(20.0, 10.0), Some(via)));
    assert_eq!((into_hole.via, into_hole.problems), (None, vec![]), "it leads to the other layer");
    let beside = laid(&scene, &to(20.4, 10.2));
    assert_eq!((beside.end.at, beside.end.item), (mm(20.4, 10.2), None), "its ring would be here");
    let from_there = TrackRequest { start: Some(mm(20.0, 10.0)), layer: CopperLayer::BACK, ..to(25.0, 10.0) };
    let from_there = laid(&scene, &from_there);
    assert_eq!((from_there.start.item, from_there.net), (Some(via), net(NET)));
}

#[test]
fn t_track_03_pieces_are_marked_with_what_is_in_the_way() {
    let (mut scene, _) = board();
    let pad = scene.pad_of("VCC", surface_pad(round(1.0)), [20.0, 10.0], Side::Front);
    let track = scene.track_of("VCC", "F.Cu", mm(5.0, 20.0), mm(15.0, 20.0));
    let cases = [
        ("a foreign pad", to(20.0, 10.0), 0, BoardRule::ShortingItems, Some(pad)),
        ("beyond a foreign track", to(10.0, 25.0), 0, BoardRule::TracksCrossing, Some(track)),
        ("too near to a foreign track", to(10.0, 19.7), 0, BoardRule::Clearance, Some(track)),
        ("only the second piece", to(18.0, 18.8), 1, BoardRule::Clearance, None),
        ("the edge", to(0.1, 10.0), 0, BoardRule::CopperEdgeClearance, None),
        (
            "a width that is too small",
            TrackRequest { width: Some(long(0.05)), ..to(12.0, 10.0) },
            0,
            BoardRule::TrackWidth,
            None,
        ),
    ];
    scene.pad_of("CLK", surface_pad(round(1.0)), [18.0, 19.5], Side::Front);
    for (name, request, piece, rule, item) in cases {
        let laid = laid(&scene, &request);
        let [problem] = &laid.problems[..] else { panic!("{name}: {:?}", laid.problems) };
        assert_eq!((problem.rule, problem.items[0]), (rule, BoardItem::Track(laid.tracks[piece].id)), "{name}");
        if item.is_some() {
            assert_eq!(problem.items.get(1).copied(), item, "{name}");
        }
    }
}

#[test]
fn t_track_04_another_layer_begins_with_a_via() {
    let (mut scene, _) = board();
    scene.board.rules.classes.push(NamedClass {
        name: "Power".into(),
        class: NetClass { track_width: long(0.4), via_diameter: long(0.9), via_hole: long(0.4), ..Default::default() },
        nets: vec![NET.into()],
    });
    let down = TrackRequest { next_layer: Some(CopperLayer::BACK), ..to(15.0, 10.0) };
    let first = laid(&scene, &down);
    let via = first.via.clone().expect("the layers have to be joined");
    assert_eq!((via.at, via.diameter, via.hole, &via.net), (mm(15.0, 10.0), long(0.9), long(0.4), &net(NET)));
    assert_eq!((via.from, via.to), (CopperLayer::FRONT, CopperLayer::BACK));
    assert_eq!((first.tracks[0].width, &first.problems[..]), (long(0.4), &[][..]));

    scene.board.tracks.extend(first.tracks);
    scene.board.vias.push(via);
    let next = TrackRequest { start: Some(first.end.at), layer: CopperLayer::BACK, ..to(15.0, 20.0) };
    let next = laid(&scene, &next);
    assert_eq!((next.tracks[0].layer, &next.net, &next.problems[..]), (CopperLayer::BACK, &net(NET), &[][..]));
}

#[test]
fn t_track_04_no_via_where_it_has_no_room_or_is_not_needed() {
    let (mut scene, _) = board();
    let down = |x: f64, y: f64| TrackRequest { next_layer: Some(CopperLayer::BACK), ..to(x, y) };
    let foreign = scene.track_of("VCC", "B.Cu", mm(20.0, 5.0), mm(20.0, 15.0));
    let refused = laid(&scene, &down(20.0, 10.0));
    let [problem] = &refused.problems[..] else { panic!("{:?}", refused.problems) };
    assert_eq!(problem.items, [BoardItem::Via(refused.via.unwrap().id), foreign], "the track itself may lie there");

    let through = pad(PadKind::Through, Point::ORIGIN, round(1.8), &["*.Cu", "*.Mask"]);
    let through = scene.pad(through, [10.0, 20.0], Side::Front);
    let joined = laid(&scene, &down(10.2, 20.2));
    assert_eq!((joined.end.item, joined.via), (Some(through), None), "the pad reaches both layers");

    let same = laid(&scene, &TrackRequest { next_layer: Some(CopperLayer::FRONT), ..to(15.0, 10.0) });
    assert_eq!(same.via, None);
}

#[test]
fn the_net_is_that_of_the_start_or_else_of_the_end() {
    let (mut scene, start) = board();
    let from = |x: f64, y: f64, request: TrackRequest| TrackRequest { start: Some(mm(x, y)), ..request };
    let to_pad = laid(&scene, &from(30.0, 10.0, to(10.0, 10.0)));
    assert_eq!((to_pad.start.item, to_pad.end.item, to_pad.net), (None, Some(start), net(NET)));
    assert!(to_pad.tracks.iter().all(|track| track.net == net(NET)));
    let to_nothing = laid(&scene, &from(30.0, 10.0, to(30.0, 20.0)));
    assert_eq!((to_nothing.net, to_nothing.problems), (None, vec![]));

    let area = Region { outline: rectangle([40.0, 0.0], [60.0, 20.0]).map(|[x, y]| mm(x, y)).into(), holes: vec![] };
    let layer = CopperLayer::FRONT;
    let ground =
        FilledArea { area: AreaId::new(), layer, net: net("GND"), pieces: vec![area], islands: vec![], mark: 0 };
    let ground = [Arc::new(ground)];
    let within = laid_with(&scene, &ground, &from(50.0, 10.0, to(55.0, 10.0)));
    assert_eq!((within.start.item, within.net), (None, net("GND")), "for a via in the middle of an area");
    let on_the_back = TrackRequest { layer: CopperLayer::BACK, ..from(50.0, 10.0, to(55.0, 10.0)) };
    assert_eq!(laid_with(&scene, &ground, &on_the_back).net, None);

    scene.drawing(
        "F.Cu",
        allsmith_electronics_model::Shape::Lines { points: vec![mm(70.0, 10.0), mm(80.0, 10.0)] },
        1.0,
        false,
    );
    assert_eq!(laid(&scene, &from(75.0, 10.0, to(75.0, 20.0))).net, net(NET), "from a drawing in copper");
}

#[test]
fn a_track_begins_at_what_is_under_the_pointer() {
    let (mut scene, front) = board();
    let back = scene.pad_of("VCC", surface_pad(round(1.0)), [10.0, 10.3], Side::Back);
    let look = |x: f64, y: f64, layer: CopperLayer, shown: &[&str]| TrackRequest {
        start: None,
        layer,
        shown: layers(shown),
        ..to(x, y)
    };
    let cases = [
        (
            "the chosen layer first",
            look(10.1, 10.1, CopperLayer::BACK, &["F.Cu", "B.Cu"]),
            CopperLayer::BACK,
            Some(back),
        ),
        ("then another", look(10.0, 9.55, CopperLayer::BACK, &["F.Cu", "B.Cu"]), CopperLayer::FRONT, Some(front)),
        ("but none that is hidden", look(10.0, 9.55, CopperLayer::BACK, &["B.Cu"]), CopperLayer::BACK, None),
        ("or anywhere on the grid", look(30.04, 30.0, CopperLayer::FRONT, &["F.Cu"]), CopperLayer::FRONT, None),
    ];
    for (name, request, layer, item) in cases {
        let found = laid(&scene, &request);
        assert_eq!((found.layer, found.start.item, found.start), (layer, item, found.end), "{name}");
        assert_eq!((found.tracks.len(), found.via, found.problems.len()), (0, None, 0), "{name}");
    }
    let found = laid(&scene, &look(30.04, 30.0, CopperLayer::FRONT, &["F.Cu"]));
    assert_eq!(found.start.at, mm(30.0, 30.0));
}

#[test]
fn a_start_stays_where_it_is_however_far_the_pointer_reaches() {
    let (mut scene, _) = board();
    let track = scene.track("F.Cu", [30.0, 30.0], [40.0, 33.0]);
    scene.pad_of("VCC", surface_pad(round(0.2)), [40.0, 33.5], Side::Front);
    let wide = TrackRequest { start: Some(mm(40.0, 33.0)), reach: long(2.0), ..to(50.0, 33.0) };
    let laid = laid(&scene, &wide);
    assert_eq!((laid.start.item, laid.start.at, laid.net), (Some(track), mm(40.0, 33.0), net(NET)));
}

#[test]
fn components_beside_the_board_are_nothing_to_begin_at() {
    let mut scene = Scene::new(2);
    let beside = placed(footprint(vec![surface_pad(round(1.0))]), mm(5.0, 5.0), 0, Side::Front);
    scene.footprint(PlacedFootprint { is_placed: false, ..beside });
    let found = laid(&scene, &TrackRequest { start: None, ..to(5.0, 5.0) });
    assert_eq!(found.start.item, None);
}

#[test]
fn a_request_from_the_window() {
    let request: TrackRequest = serde_json::from_str(
        r#"{ "start": [10, 10], "pointer": [15.04, 10], "layer": "F.Cu", "shown": ["F.Cu"], "bend": "diagonal", "grid": 0.1, "reach": 0.2 }"#,
    )
    .unwrap();
    let expected = TrackRequest { shown: layers(&["F.Cu"]), bend: Bend::Diagonal, ..to(15.04, 10.0) };
    assert_eq!(request, expected);
    assert!(
        serde_json::from_str::<TrackRequest>(
            r#"{ "pointer": [0, 0], "layer": "F.Cu", "grid": 0, "reach": 0, "x": 1 }"#
        )
        .is_err()
    );
}
