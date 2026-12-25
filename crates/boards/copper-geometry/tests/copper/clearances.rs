//! How far copper has to stay away from other copper and from holes, as KiCad's rules say.

use std::sync::Arc;

use allsmith_copper_geometry::{
    Clearance, Copper, CopperShape,
    testing::{NET, Scene, footprint, layers, long, mm, pad, placed, polygon, round, size, surface_pad},
};
use allsmith_electronics_model::{
    BoardDrawing, Footprint, LayerDrawing, MarkId, Pad, PadKind, PadRules, PadShape, Point, Side,
};
use allsmith_electronics_state::{BoardItem, PlacedFootprint};

fn with_own_clearance(shape: PadShape, clearance: f64) -> Pad {
    Pad { rules: PadRules { clearance: Some(long(clearance)), ..PadRules::default() }, ..surface_pad(shape) }
}

fn shape(copper: &Copper, item: BoardItem) -> &CopperShape {
    copper.shapes().iter().find(|shape| shape.item == item).expect("it has copper")
}

#[test]
fn the_largest_distance_that_applies_counts() {
    let mut scene = Scene::new(2);
    scene.class(0.3, &["USB"]);
    scene.class(0.8, &["MAINS"]);
    scene.board.rules.minimum.clearance = long(0.15);
    let front = |scene: &mut Scene, net, pad| scene.pad_of(net, pad, [0.0, 0.0], Side::Front);
    let usual = front(&mut scene, "SDA", surface_pad(round(1.0)));
    let usb = front(&mut scene, "USB", surface_pad(round(1.0)));
    let mains = front(&mut scene, "MAINS", surface_pad(round(1.0)));
    let narrow = front(&mut scene, "MAINS", with_own_clearance(round(1.0), 0.1));
    let own = front(&mut scene, "MAINS", with_own_clearance(round(1.0), 0.4));
    let wide = front(&mut scene, "SDA", with_own_clearance(round(1.0), 1.5));
    let zero = front(&mut scene, "SDA", with_own_clearance(round(1.0), 0.0));
    let copper = scene.copper();
    let cases = [
        ("the default class", usual, usual, 0.2),
        ("the wider class", usual, usb, 0.3),
        ("the wider of two classes", usb, mains, 0.8),
        ("a pad's own distance instead of the classes", mains, own, 0.4),
        ("but never less than the board allows", mains, narrow, 0.15),
        ("the larger of two pads' own distances", own, wide, 1.5),
        ("a distance of 0 counts as none", mains, zero, 0.8),
    ];
    for (name, a, b, millimetres) in cases {
        let [a, b] = [a, b].map(|item| shape(&copper, item).clearance);
        assert_eq!(copper.needed(a, b), long(millimetres).nm(), "{name}");
        assert_eq!(copper.needed(b, a), long(millimetres).nm(), "{name}, the other way round");
    }
    assert_eq!(copper.reach(), long(1.5).nm());
}

#[test]
fn texts_and_what_footprints_draw_ask_for_no_distance_of_their_own() {
    let mut scene = Scene::new(2);
    let triangle = || polygon(&[[0.0, 0.0], [1.0, 0.0], [0.0, 1.0]]);
    let drawing = LayerDrawing { layer: "F.Cu".parse().unwrap(), shape: triangle(), width: long(0.0), filled: true };
    let without_net = BoardDrawing { id: MarkId::new(), drawing: drawing.clone(), net: None };
    let item = BoardItem::Drawing(without_net.id);
    scene.board.drawings.push(Arc::new(without_net));
    let own = Footprint { drawings: vec![drawing], ..footprint(Vec::new()) };
    scene.footprint(placed(own, Point::ORIGIN, 0, Side::Front));
    let copper = scene.copper();
    let of_footprint = copper.shapes().iter().find(|shape| matches!(shape.item, BoardItem::Footprint(_))).unwrap();
    assert_eq!(of_footprint.clearance, Clearance::default());
    assert_eq!(shape(&copper, item).clearance, Clearance { own: None, usual: long(0.2).nm() }, "of the default class");
}

#[test]
fn holes_ask_for_their_own_distance() {
    let mut scene = Scene::new(4);
    scene.class(0.6, &["MAINS"]);
    let minimum = &mut scene.board.rules.minimum;
    (minimum.copper_to_hole, minimum.copper_to_edge) = (long(0.25), long(0.5));
    let hole = |shape, hole| Pad { hole: Some(hole), ..pad(PadKind::Hole, Point::ORIGIN, shape, &["*.Mask"]) };
    let plated = |number: f64| pad(PadKind::Through, Point::ORIGIN, round(number), &["*.Cu", "*.Mask"]);
    let drilled = scene.pad(hole(round(3.0), size(3.0, 3.0)), [0.0, 0.0], Side::Front);
    let milled = scene.pad(hole(round(3.0), size(3.0, 1.0)), [10.0, 0.0], Side::Front);
    let through = scene.pad_of("MAINS", plated(2.0), [20.0, 0.0], Side::Front);
    let buried = scene.via([30.0, 0.0], "In1.Cu", "In2.Cu");
    let surface = scene.pad(surface_pad(round(1.0)), [40.0, 0.0], Side::Front);
    let copper = scene.copper();
    let usual = Clearance { own: None, usual: long(0.2).nm() };
    let own = Clearance { own: Some(long(0.7).nm()), usual: 0 };
    let find = |item| copper.holes().iter().find(|hole| hole.item == item);
    for (name, item, plated, usual_distance, with_own) in [
        ("a drilled hole", drilled, false, 0.25, 0.7),
        ("a slot, which is milled like the edge", milled, false, 0.5, 0.7),
        ("a plated hole, whose wall is copper of its net", through, true, 0.6, 0.7),
        ("a via", buried, true, 0.25, 0.7),
    ] {
        let hole = find(item).unwrap_or_else(|| panic!("{name} is missing"));
        assert_eq!(hole.is_plated, plated, "{name}");
        assert_eq!(copper.needed_to_hole(usual, hole), long(usual_distance).nm(), "{name}");
        assert_eq!(copper.needed_to_hole(own, hole), long(with_own).nm(), "{name}, from a pad with an own distance");
    }
    assert_eq!(find(surface), None);
    let layers_of = |item| find(item).unwrap().layers;
    assert_eq!(layers_of(drilled), layers(&["F.Cu", "In1.Cu", "In2.Cu", "B.Cu"]), "holes go through every layer");
    assert_eq!(layers_of(buried), layers(&["In1.Cu", "In2.Cu"]));
    let near: Vec<_> = copper.holes_near(copper.holes()[1].patch.bounds().unwrap()).map(|hole| hole.item).collect();
    assert_eq!(near, [milled]);
}

#[test]
fn a_footprint_can_join_nets_on_purpose() {
    let square = |number: &str, x: f64| {
        let shape = PadShape::Rectangle { size: size(1.0, 1.0) };
        Pad { number: number.into(), at: mm(x, 0.0), ..surface_pad(shape) }
    };
    let bridge = |from: f64, to: f64, y: f64| {
        let shape = polygon(&[[from, y], [to, y], [to, y + 0.5], [from, y + 0.5]]);
        LayerDrawing { layer: "F.Cu".parse().unwrap(), shape, width: long(0.0), filled: true }
    };
    let own = Footprint {
        drawings: vec![bridge(0.0, 3.0, 0.0), bridge(6.0, 9.0, 0.0), bridge(0.0, 9.0, 4.0)],
        net_ties: vec![vec!["1".into(), "2".into()]],
        ..footprint(vec![square("1", 0.0), square("2", 3.0), square("3", 6.0)])
    };
    let mut scene = Scene::new(2);
    let nets = ["GND", "PE", "SDA"].map(|net| Some(net.into())).into();
    scene.footprint(PlacedFootprint { nets, ..placed(own, Point::ORIGIN, 0, Side::Front) });
    let copper = scene.copper();
    let tied: Vec<Vec<&str>> =
        copper.shapes().iter().map(|shape| shape.tied.iter().map(|net| net.as_str()).collect()).collect();
    let joined = vec!["GND", "PE"];
    // Three pads, then the bridge between the first two, that at the third one and one that touches no pad.
    assert_eq!(tied, [joined.clone(), joined.clone(), vec![], joined, vec![], vec![]]);
    assert_eq!(copper.nets().filter(|net| net.as_str() == NET).count(), 1);
}
