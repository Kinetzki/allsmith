//! T-FILL-01: an area keeps every distance, and the largest that applies counts.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{
    NET, Scene, footprint, layers, long, mm, pad, placed, points, polygon, rectangle, round, size, surface_pad,
};
use allsmith_electronics_model::{
    Angle, Area, AreaId, AreaKind, BoardText, Footprint, Forbidden, Islands, Keepout, LayerDrawing, LayerText, MarkId,
    Pad, PadKind, PadRules, PadShape, Patch, Point, Side, TextPlace, TextStyle, ViaRings,
};
use allsmith_electronics_state::{BoardItem, Outline, PlacedFootprint};

use crate::support::{TOLERANCE, check_gap, filled, gap, is_copper, surface, values};

/// An area of `NET` over a whole board of 40 by 30 mm, with its own distance of 0.3 mm.
fn board() -> Scene {
    let mut scene = Scene::new(2);
    scene.edge(&rectangle([0.0, 0.0], [40.0, 30.0]), &[]);
    let fill = values(scene.area(&["F.Cu", "B.Cu"], &rectangle([-5.0, -5.0], [45.0, 35.0])));
    fill.clearance = long(0.3);
    // Nothing connects the area here.
    fill.islands = Islands::Keep;
    scene
}

fn copper_of(scene: &Scene, item: BoardItem) -> Vec<Patch> {
    scene.copper().shapes().iter().filter(|shape| shape.item == item).flat_map(|shape| shape.patches.clone()).collect()
}

#[test]
fn t_fill_01_foreign_copper() {
    type Draw = fn(&mut Scene) -> BoardItem;
    let cases: &[(&str, Draw, f64)] = &[
        ("the area's own distance is the largest", |scene| via(scene, "GND"), 0.3),
        (
            "the net class is wider than the area",
            |scene| {
                scene.class(0.8, &["MAINS"]);
                via(scene, "MAINS")
            },
            0.8,
        ),
        (
            "the class of the area's net is the widest",
            |scene| {
                scene.class(0.9, &[NET]);
                via(scene, "GND")
            },
            0.9,
        ),
        (
            "the board's minimum is the largest",
            |scene| {
                scene.board.rules.minimum.clearance = long(1.1);
                via(scene, "GND")
            },
            1.1,
        ),
        ("a pad with its own distance", |scene| plated(scene, Some(1.25)), 1.25),
        ("a pad that allows less than the area does", |scene| plated(scene, Some(0.2)), 0.2),
        ("a plated pad", |scene| plated(scene, None), 0.3),
    ];
    for (name, draw, millimetres) in cases {
        let mut scene = board();
        let item = draw(&mut scene);
        for patch in copper_of(&scene, item) {
            check_gap(name, &scene, &patch, *millimetres);
        }
    }
}

fn via(scene: &mut Scene, net: &str) -> BoardItem {
    scene.via_of(net, [10.0, 10.0], "F.Cu", "B.Cu")
}

fn plated(scene: &mut Scene, clearance: Option<f64>) -> BoardItem {
    let rules = PadRules { clearance: clearance.map(long), ..PadRules::default() };
    let shape = PadShape::Rounded { size: size(2.0, 3.0), radius: long(0.5) };
    let own = Pad { rules, ..pad(PadKind::Through, Point::ORIGIN, shape, &["*.Cu", "*.Mask"]) };
    let turned = placed(footprint(vec![own]), mm(12.0, 14.0), 30, Side::Back);
    scene.footprint(PlacedFootprint { nets: vec![Some("GND".into())], ..turned })[0]
}

#[test]
fn t_drc_09_an_area_comes_nearer_to_a_via_where_it_has_no_ring() {
    let mut scene = board();
    via(&mut scene, "GND");
    scene.with_rings(ViaRings::Joined);
    let [ring, hole] = [0.3, 0.15].map(|radius| Patch::disc(mm(10.0, 10.0), long(radius).nm()));
    check_gap("no ring at all", &scene, &hole, 0.3);
    scene.track_of("GND", "F.Cu", mm(10.0, 10.0), mm(5.0, 10.0));
    let [front, back] = <[_; 2]>::try_from(filled(&scene)).unwrap();
    for (area, patch) in [(front, ring), (back, hole)] {
        let found = gap(&area, &patch);
        assert!((3e5..=3e5 + TOLERANCE).contains(&found), "{found} nm on {}", area.layer);
    }
}

#[test]
fn t_fill_01_tracks_and_drawings_on_one_layer() {
    let mut scene = board();
    let track = scene.track_of("GND", "F.Cu", mm(5.0, 5.0), mm(20.0, 12.0));
    let drawing = scene.drawing("F.Cu", polygon(&[[25.0, 5.0], [35.0, 5.0], [30.0, 7.0], [35.0, 15.0]]), 0.2, true);
    Arc::make_mut(&mut scene.board.drawings[0]).net = None;
    let [front, back] = <[_; 2]>::try_from(filled(&scene)).unwrap();
    for item in [track, drawing] {
        for patch in copper_of(&scene, item) {
            let found = gap(&front, &patch);
            assert!((3e5..=3e5 + TOLERANCE).contains(&found), "{item}: {found} nm");
            assert_eq!(gap(&back, &patch), 0.0, "{item} is not on the back");
        }
    }
    assert!((surface(&back) - 39.0 * 29.0).abs() < 1.0, "the back is full: {} mm²", surface(&back));
}

#[test]
fn t_fill_01_holes() {
    let hole = |hole| Pad { hole: Some(hole), ..pad(PadKind::Hole, Point::ORIGIN, round(0.5), &["*.Mask"]) };
    let draw = |scene: &mut Scene, own: Pad| {
        scene.board.rules.minimum.copper_to_hole = long(0.4);
        scene.board.rules.minimum.copper_to_edge = long(0.75);
        scene.pad_of("GND", own, [10.0, 10.0], Side::Front);
        scene.copper().holes()[0].patch.clone()
    };
    let mut scene = board();
    let drilled = draw(&mut scene, hole(size(3.0, 3.0)));
    check_gap("a drilled hole", &scene, &drilled, 0.4);
    let mut scene = board();
    let milled = draw(&mut scene, hole(size(4.0, 2.0)));
    check_gap("a milled slot counts as an edge", &scene, &milled, 0.75);
    let mut scene = board();
    let small_ring = Pad { hole: Some(size(1.9, 1.9)), ..pad(PadKind::Through, Point::ORIGIN, round(2.0), &["*.Cu"]) };
    let plated = draw(&mut scene, small_ring);
    check_gap("a hole with hardly any copper around it", &scene, &plated, 0.4);
}

#[test]
fn t_fill_01_the_edge_of_the_board() {
    let mut scene = board();
    scene.edge(&rectangle([0.0, 0.0], [40.0, 30.0]), &[&rectangle([10.0, 10.0], [20.0, 15.0])]);
    scene.board.rules.minimum.copper_to_edge = long(0.6);
    let Outline::Closed { edge, cutouts } = &scene.outline else { panic!("it was just drawn") };
    let rings = [edge, &cutouts[0]].into_iter();
    let edges: Vec<_> = rings.flat_map(|ring| ring.iter().zip(ring.iter().cycle().skip(1))).collect();
    for (from, to) in edges {
        check_gap("the edge", &scene, &Patch::line(*from, *to, 0), 0.6);
    }
    let front = &filled(&scene)[0];
    assert!(!is_copper(front, mm(15.0, 12.0)), "a cut-out has no copper");
    assert!(!is_copper(front, mm(-1.0, 5.0)) && !is_copper(front, mm(41.0, 5.0)), "nothing lies outside");
}

#[test]
fn t_fill_01_without_an_edge_the_whole_outline_is_filled() {
    let mut scene = Scene::new(2);
    scene.area(&["F.Cu"], &rectangle([0.0, 0.0], [40.0, 30.0]));
    let area = &filled(&scene)[0];
    // Only the corners are rounded, by half of the smallest width.
    assert!((surface(area) - 1_200.0).abs() < 0.1, "{} mm²", surface(area));
}

#[test]
fn t_fill_01_two_pads_close_together() {
    // Between them lie 0.8 mm. After 0.3 mm on both sides 0.2 mm would be left, less than the smallest width.
    let mut scene = board();
    for x in [10.0, 12.8] {
        let square = PadShape::Rectangle { size: size(2.0, 6.0) };
        scene.pad_of("GND", surface_pad(square), [x, 10.0], Side::Front);
    }
    let front = &filled(&scene)[0];
    assert!(!is_copper(front, mm(11.4, 10.0)), "no thin strip between them");
    assert!(is_copper(front, mm(11.4, 14.0)) && is_copper(front, mm(8.0, 10.0)), "copper around them");
    let mut scene = board();
    for x in [10.0, 12.9] {
        let square = PadShape::Rectangle { size: size(2.0, 6.0) };
        scene.pad_of("GND", surface_pad(square), [x, 10.0], Side::Front);
    }
    assert!(is_copper(&filled(&scene)[0], mm(11.45, 10.0)), "0.3 mm are wide enough");
}

#[test]
fn t_fill_01_keepouts() {
    let forbids = Forbidden { areas: true, ..Forbidden::default() };
    let own = |names: &[&str], forbids| Area {
        id: AreaId::new(),
        name: String::new(),
        layers: layers(names),
        outline: points(&rectangle([5.0, 5.0], [15.0, 15.0])),
        cutouts: vec![points(&rectangle([8.0, 8.0], [12.0, 12.0]))],
        kind: AreaKind::Keepout { forbids },
    };
    let mut scene = board();
    scene.board.areas.push(Arc::new(own(&["F.Cu"], forbids)));
    scene.board.areas.push(Arc::new(own(&["B.Cu"], Forbidden { tracks: true, ..Forbidden::default() })));
    // On the front it lies on the back, and with y mirrored.
    let triangle = points(&[[0.0, 0.0], [6.0, 0.0], [0.0, 6.0]]);
    let keepout = Keepout { layers: layers(&["B.Cu"]), outline: triangle, forbids };
    let part = Footprint { keepouts: vec![keepout], ..footprint(Vec::new()) };
    scene.footprint(placed(part, mm(25.0, 15.0), 0, Side::Back));
    let [front, back] = <[_; 2]>::try_from(filled(&scene)).unwrap();
    assert!(!is_copper(&front, mm(6.5, 10.0)), "the keep-out");
    assert!(is_copper(&front, mm(10.0, 10.0)), "its hole");
    let border = Patch::line(mm(5.0, 5.0), mm(5.0, 15.0), 0);
    assert!(gap(&front, &border) < TOLERANCE, "no distance to it: {} nm", gap(&front, &border));
    assert!(is_copper(&back, mm(6.5, 10.0)), "one for tracks alone does not matter");
    assert!(!is_copper(&front, mm(26.0, 14.0)), "that of a footprint on the back");
    assert!(is_copper(&front, mm(26.0, 16.0)) && is_copper(&back, mm(26.0, 14.0)));
}

#[test]
fn t_fill_01_a_text_is_left_free_as_a_whole() {
    let mut scene = board();
    let place =
        TextPlace { at: mm(20.0, 15.0), angle: Angle::from_degrees(90), style: TextStyle::BOARD, hidden: false };
    let text = LayerText { layer: "F.Cu".parse().unwrap(), text: "I     I".into(), place };
    let [first, .., last] = &*text.patches("", "") else { panic!("two strokes") };
    let (low, high) = (first.core[0].y.min(last.core[0].y), first.core[0].y.max(last.core[0].y));
    assert!(high - low > 3_000_000, "there is room between the letters");
    scene.board.texts.push(Arc::new(BoardText { id: MarkId::new(), text }));
    let [front, back] = <[_; 2]>::try_from(filled(&scene)).unwrap();
    assert!(!is_copper(&front, mm(20.0, 15.0)) && is_copper(&back, mm(20.0, 15.0)));
    let line = Patch::line(Point::nm(20_000_000, low), Point::nm(20_000_000, high), TextStyle::BOARD.pen.nm());
    let found = gap(&front, &line);
    assert!((300_000.0..300_000.0 + TOLERANCE).contains(&found), "{found} nm above and below, as from other copper");
}

#[test]
fn t_fill_01_a_net_tie_is_not_cut_out() {
    let square = |number: &str, x: f64| Pad {
        number: number.into(),
        at: mm(x, 0.0),
        ..surface_pad(PadShape::Rectangle { size: size(1.0, 1.0) })
    };
    let bridge = polygon(&[[0.0, -0.3], [4.0, -0.3], [4.0, 0.3], [0.0, 0.3]]);
    let drawing = LayerDrawing { layer: "F.Cu".parse().unwrap(), shape: bridge, width: long(0.0), filled: true };
    let part = |net_ties| Footprint {
        drawings: vec![drawing.clone()],
        net_ties,
        ..footprint(vec![square("1", 0.0), square("2", 4.0)])
    };
    let nets = || ["GND", NET].map(|net| Some(net.into())).into();
    for (net_ties, is_joined) in [(vec![vec!["1".into(), "2".into()]], true), (vec![], false)] {
        let mut scene = board();
        let part = placed(part(net_ties), mm(10.0, 10.0), 0, Side::Front);
        scene.footprint(PlacedFootprint { nets: nets(), ..part });
        // Beside the bridge, where neither of the pads keeps the area away.
        assert_eq!(is_copper(&filled(&scene)[0], mm(12.0, 10.4)), is_joined);
    }
}
