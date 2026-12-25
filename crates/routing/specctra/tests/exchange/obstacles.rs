//! T-DSN-01: everything without a net that the router must not run into.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{
    NET, Scene, footprint, layers, long, mm, pad, placed, points, polygon, rectangle, round, size, surface_pad,
};
use allsmith_electronics_model::{
    Angle, AreaId, AreaKind, BoardText, Bounds, CopperLayer, Forbidden, Keepout, LayerDrawing, LayerText, MarkId, Pad,
    PadKind, Patch, Point, Region, Side, TextPlace, TextStyle,
};
use allsmith_electronics_state::{FilledArea, PlacedFootprint};

use crate::support::{List, board, file, input_with};

const NOTHING: Forbidden = Forbidden { tracks: false, vias: false, pads: false, areas: false, components: false };

/// Its area is 3 mm².
const DENTED: [[f64; 2]; 6] = [[2.0, 2.0], [4.0, 2.0], [4.0, 3.0], [3.0, 3.0], [3.0, 4.0], [2.0, 4.0]];

/// The kind, the layer and the corners of all of them.
fn keepouts(file: &List) -> Vec<(&str, &str, Vec<Point>)> {
    let kinds = ["keepout", "wire_keepout", "via_keepout"];
    let found = kinds.into_iter().flat_map(|kind| file.all(&format!("structure {kind}")));
    found.map(|list| (list.word(0), list.one("polygon").word(1), list.corners())).collect()
}

/// In square millimetres. Clockwise corners count less than nothing.
fn covered(keepouts: &[(&str, &str, Vec<Point>)]) -> f64 {
    let twice = |corners: &Vec<Point>| -> i64 {
        let next = corners.iter().cycle().skip(1);
        corners.iter().zip(next).map(|(a, b)| a.x * b.y - a.y * b.x).sum()
    };
    keepouts.iter().map(|(_, _, corners)| twice(corners) as f64 / 2e12).sum()
}

fn has_dent(corners: &[Point]) -> bool {
    let next = |by: usize| corners.iter().cycle().skip(by);
    let mut turns = corners.iter().zip(next(1)).zip(next(2));
    turns.any(|((a, b), c)| (b.x - a.x) * (c.y - b.y) < (b.y - a.y) * (c.x - b.x))
}

#[test]
fn t_dsn_01_copper_texts_are_keep_outs() {
    let mut scene = board(2);
    let place = TextPlace { at: mm(5.0, 5.0), angle: Angle::ZERO, style: TextStyle::BOARD, hidden: false };
    let text = LayerText { layer: "B.Cu".parse().unwrap(), text: "V1".into(), place };
    scene.board.texts.push(Arc::new(BoardText { id: MarkId::new(), text }));
    let strokes: Vec<Bounds> = scene.copper().shapes()[0].patches.iter().filter_map(Patch::bounds).collect();
    assert!(strokes.len() >= 2);
    let file = file(&scene, &[]);
    let found = keepouts(&file);
    assert_eq!(found.len(), strokes.len());
    for ((kind, layer, corners), stroke) in found.into_iter().zip(strokes) {
        assert_eq!((kind, layer), ("keepout", "L2"));
        assert!(!has_dent(&corners));
        // A round end reaches too far by 5 µm at most.
        let covered = Bounds::of(corners).unwrap();
        assert!([covered.min, covered.max].iter().all(|corner| stroke.grown(5_100).contains(*corner)));
        assert!([stroke.min, stroke.max].iter().all(|corner| covered.grown(100).contains(*corner)));
    }
}

#[test]
fn t_dsn_01_logos_are_keep_outs_that_the_router_can_read() {
    let mut on_board = board(2);
    on_board.drawing("F.Cu", polygon(&DENTED), 0.0, true);
    Arc::make_mut(&mut on_board.board.drawings[0]).net = None;

    let mut on_component = board(2);
    let mut logo = footprint(vec![]);
    let drawing =
        LayerDrawing { layer: "F.Cu".parse().unwrap(), shape: polygon(&DENTED), width: long(0.0), filled: true };
    logo.drawings.push(drawing);
    on_component.footprint(placed(logo, mm(1.0, 0.0), 0, Side::Front));

    for (name, mut scene) in [("on the board", on_board), ("in a footprint", on_component)] {
        scene.class(0.4, &["VCC"]);
        scene.pad(surface_pad(round(0.5)), [0.0, 0.0], Side::Front);
        scene.pad_of("VCC", surface_pad(round(0.5)), [0.0, 5.0], Side::Front);
        let file = file(&scene, &[NET, "VCC"]);
        let found = keepouts(&file);
        assert_eq!(covered(&found), 3.0, "{name}");
        assert!(found.iter().all(|(kind, layer, corners)| (*kind, *layer) == ("keepout", "L1") && !has_dent(corners)));
        let logo = file.all("structure keepout")[0].distance();
        let distances = ["N1", "N2"].map(|net| file.apart(logo, file.class_of(net).distance()));
        assert_eq!(distances, [long(0.2), long(0.4)], "{name}");
    }
}

#[test]
fn t_dsn_01_the_copper_of_areas_without_a_net_is_a_keep_out() {
    let piece = Region {
        outline: points(&rectangle([0.0, 0.0], [6.0, 5.0])),
        holes: vec![points(&rectangle([1.0, 1.0], [3.0, 2.0])).into_iter().rev().collect()],
    };
    let (area, layer) = (AreaId::new(), CopperLayer::BACK);
    let filled = FilledArea { area, layer, net: None, pieces: vec![piece], islands: Vec::new(), mark: 0 };
    let file = List::read(&input_with(&board(2), vec![Arc::new(filled)], None).file);
    let found = keepouts(&file);
    assert_eq!(covered(&found), 28.0);
    assert!(found.iter().all(|(kind, layer, corners)| (*kind, *layer) == ("keepout", "L2") && !has_dent(corners)));
}

#[test]
fn t_dsn_01_a_keep_out_area_forbids_only_what_it_says() {
    let corners = rectangle([2.0, 3.0], [6.0, 5.0]);
    let cases = [
        (Forbidden { tracks: true, vias: true, ..NOTHING }, Some("keepout")),
        (Forbidden { tracks: true, pads: true, ..NOTHING }, Some("wire_keepout")),
        (Forbidden { vias: true, areas: true, ..NOTHING }, Some("via_keepout")),
        (Forbidden { pads: true, areas: true, components: true, ..NOTHING }, None),
    ];
    for (forbids, kind) in cases {
        let mut scene = board(4);
        scene.pad(surface_pad(round(0.5)), [0.0, 0.0], Side::Front);
        scene.area(&["F.Cu", "In2.Cu"], &corners).kind = AreaKind::Keepout { forbids };
        let file = file(&scene, &[NET]);
        let expected: Vec<_> =
            kind.iter().flat_map(|kind| ["L1", "L3"].map(|layer| (*kind, layer, points(&corners)))).collect();
        assert_eq!(keepouts(&file), expected, "{forbids:?}");
        for area in kind.iter().flat_map(|kind| file.all(&format!("structure {kind}"))) {
            let beside = [file.class_of("N1").distance(), file.via_of("N1").1];
            assert_eq!(
                beside.map(|class| file.apart(area.distance(), class)),
                [long(0.0); 2],
                "beside it, all is allowed"
            );
        }
    }
}

#[test]
fn t_dsn_01_a_component_brings_its_keep_out_areas_along() {
    let forbids = Forbidden { vias: true, ..NOTHING };
    let keepout = Keepout { layers: layers(&["F.Cu"]), outline: points(&rectangle([0.0, 0.0], [2.0, 1.0])), forbids };
    let mut own = footprint(vec![]);
    own.keepouts.push(keepout);
    for (side, layer) in [(Side::Front, "L1"), (Side::Back, "L2")] {
        let mut scene = board(2);
        scene.footprint(placed(own.clone(), mm(5.0, 3.0), 90, side));
        let file = file(&scene, &[]);
        let found = keepouts(&file);
        let [(kind, on, corners)] = &found[..] else { panic!("there is one: {found:?}") };
        assert_eq!((*kind, *on), ("via_keepout", layer));
        if side == Side::Front {
            assert_eq!(*corners, points(&rectangle([4.0, 3.0], [5.0, 5.0])));
        }
    }
    let mut scene = board(2);
    let beside = PlacedFootprint { is_placed: false, ..placed(own, mm(5.0, 3.0), 90, Side::Front) };
    scene.footprint(beside);
    assert_eq!(keepouts(&file(&scene, &[])), [], "it has no place yet");
}

#[test]
fn t_dsn_01_holes_without_copper_keep_everything_away() {
    let drilled = pad(PadKind::Hole, Point::ORIGIN, round(1.0), &[]);
    let slot = Pad { hole: Some(size(1.0, 3.0)), ..drilled.clone() };
    let mut scene = board(4);
    scene.board.rules.minimum.hole_to_hole = long(0.6);
    scene.pad(surface_pad(round(0.5)), [0.0, 0.0], Side::Front);
    scene.pad(drilled, [-5.0, 3.0], Side::Front);
    scene.pad(slot, [5.0, 3.0], Side::Front);
    let file = file(&scene, &[NET]);
    let [drilled, slot] = file.all("structure keepout")[..] else { panic!("one for each hole") };
    assert_eq!(drilled.one("circle").to_string(), "circle signal 1000 -5000 3000");
    let around = Bounds::of(slot.corners()).unwrap();
    assert!([mm(4.5, 1.5), mm(5.5, 4.5)].iter().all(|corner| around.grown(100).contains(*corner)));
    assert_eq!(slot.one("polygon").word(1), "signal");

    let (track, new_via) = (file.class_of("N1").distance(), file.via_of("N1").1);
    assert_eq!(file.apart(drilled.distance(), track), long(0.25), "between copper and holes");
    // Its hole is 0.6 mm away when 0.15 mm of that are its own copper.
    assert_eq!(file.apart(drilled.distance(), new_via), long(0.45));
    // A milled slot counts as a part of the edge.
    assert_eq!([track, new_via].map(|class| file.apart(slot.distance(), class)), [long(0.5); 2]);
}

#[test]
fn t_dsn_01_a_pad_without_a_net_belongs_to_none() {
    let mut scene: Scene = board(2);
    let free = placed(footprint(vec![surface_pad(round(0.5))]), mm(1.0, 2.0), 0, Side::Front);
    scene.footprint(PlacedFootprint { nets: vec![None], ..free });
    let file = file(&scene, &[]);
    assert_eq!(file.pin("C1-P1").at, "1000 2000");
    assert_eq!((file.all("network net").len(), keepouts(&file)), (0, vec![]));
}
