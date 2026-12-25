use std::collections::BTreeSet;

use allsmith_electronics_model::{Pad, PadBase, PadDrawing, PadKind, PadShape, Shape, Side};
use allsmith_electronics_state::BoardItem;

use allsmith_copper_geometry::testing::{NET, Scene, footprint, long, mm, pad, placed, polygon, round, size};

type Groups = Vec<Vec<BoardItem>>;
type Case = (&'static str, u8, fn(&mut Scene) -> Groups);

/// Each case draws something and says which of it belongs together.
fn check(cases: &[Case]) {
    let sorted = |groups: Groups| groups.into_iter().map(BTreeSet::from_iter).collect::<BTreeSet<_>>();
    for (name, copper_layers, draw) in cases {
        let mut scene = Scene::new(*copper_layers);
        let expected = draw(&mut scene);
        let copper = scene.copper();
        let groups = copper.groups(&NET.into());
        let found = groups.iter().map(|group| group.shapes.iter().map(|&shape| copper.shapes()[shape].item).collect());
        assert_eq!(groups.len(), expected.len(), "{name}");
        assert_eq!(sorted(found.collect()), sorted(expected), "{name}");
    }
}

fn surface(shape: PadShape) -> Pad {
    pad(PadKind::Surface, mm(0.0, 0.0), shape, &["F.Cu", "F.Paste", "F.Mask"])
}

#[test]
fn t_copper_03_tracks() {
    check(&[
        ("they meet at their ends", 2, |scene| {
            let a = scene.track("F.Cu", [0.0, 0.0], [10.0, 0.0]);
            let b = scene.track("F.Cu", [10.0, 10.0], [10.0, 0.0]);
            vec![vec![a, b]]
        }),
        ("one ends on the middle of the other", 2, |scene| {
            let a = scene.track("F.Cu", [0.0, 0.0], [10.0, 0.0]);
            let b = scene.track("F.Cu", [4.0, 0.0], [4.0, 10.0]);
            vec![vec![a, b]]
        }),
        ("they cross", 2, |scene| {
            let a = scene.track("B.Cu", [0.0, 0.0], [10.0, 10.0]);
            let b = scene.track("B.Cu", [0.0, 10.0], [10.0, 0.0]);
            vec![vec![a, b]]
        }),
        ("they cross on different layers", 2, |scene| {
            let a = scene.track("F.Cu", [0.0, 0.0], [10.0, 10.0]);
            let b = scene.track("B.Cu", [0.0, 10.0], [10.0, 0.0]);
            vec![vec![a], vec![b]]
        }),
        ("their round ends touch", 2, |scene| {
            let a = scene.track("F.Cu", [0.0, 0.0], [10.0, 0.0]);
            let b = scene.track("F.Cu", [10.2, 0.0], [20.0, 0.0]);
            vec![vec![a, b]]
        }),
        ("a micrometre lies between them", 2, |scene| {
            let a = scene.track("F.Cu", [0.0, 0.0], [10.0, 0.0]);
            let b = scene.track("F.Cu", [10.201, 0.0], [20.0, 0.0]);
            vec![vec![a], vec![b]]
        }),
        ("the first and the last meet through others", 2, |scene| {
            let a = scene.track("F.Cu", [0.0, 0.0], [1.0, 0.0]);
            let far = scene.track("F.Cu", [9.0, 9.0], [8.0, 8.0]);
            let d = scene.track("F.Cu", [3.0, 0.0], [4.0, 0.0]);
            let c = scene.track("F.Cu", [2.0, 0.0], [3.0, 0.0]);
            let b = scene.track("F.Cu", [1.0, 0.0], [2.0, 0.0]);
            vec![vec![a, b, c, d], vec![far]]
        }),
        ("another net lies across", 2, |scene| {
            let a = scene.track("F.Cu", [0.0, 0.0], [4.0, 0.0]);
            scene.track_of("GND", "F.Cu", mm(4.0, 0.0), mm(5.0, 0.0));
            let b = scene.track("F.Cu", [5.0, 0.0], [9.0, 0.0]);
            vec![vec![a], vec![b]]
        }),
    ]);
}

#[test]
fn t_copper_03_pads() {
    check(&[
        ("a track ends in one", 2, |scene| {
            let pad = scene.pad(surface(round(1.0)), [0.0, 0.0], Side::Front);
            let track = scene.track("F.Cu", [0.3, 0.3], [5.0, 5.0]);
            vec![vec![pad, track]]
        }),
        ("a track passes the corner that a round one does not have", 2, |scene| {
            let pad = scene.pad(surface(round(1.0)), [0.0, 0.0], Side::Front);
            let track = scene.track("F.Cu", [0.45, 0.45], [5.0, 5.0]);
            vec![vec![pad], vec![track]]
        }),
        ("a track ends under one on the other side", 2, |scene| {
            let pad = scene.pad(surface(round(1.0)), [0.0, 0.0], Side::Front);
            let track = scene.track("B.Cu", [0.0, 0.0], [5.0, 5.0]);
            vec![vec![pad], vec![track]]
        }),
        ("a component on the back", 2, |scene| {
            let pad = scene.pad(surface(round(1.0)), [0.0, 0.0], Side::Back);
            let front = scene.track("F.Cu", [0.0, 0.0], [5.0, 5.0]);
            let back = scene.track("B.Cu", [0.0, 0.0], [5.0, 5.0]);
            vec![vec![pad, back], vec![front]]
        }),
        ("a plated hole joins all layers", 4, |scene| {
            let hole = pad(PadKind::Through, mm(0.0, 0.0), round(1.7), &["*.Cu", "*.Mask"]);
            let pad = scene.pad(hole, [0.0, 0.0], Side::Front);
            let front = scene.track("F.Cu", [0.0, 0.0], [5.0, 0.0]);
            let inner = scene.track("In1.Cu", [0.0, 0.0], [0.0, 5.0]);
            let back = scene.track("B.Cu", [0.0, 0.0], [-5.0, 0.0]);
            vec![vec![pad, front, inner, back]]
        }),
        ("an unplated hole has no copper", 2, |scene| {
            let hole = pad(PadKind::Hole, mm(0.0, 0.0), round(1.0), &["*.Cu", "*.Mask"]);
            scene.pad(hole, [0.0, 0.0], Side::Front);
            let front = scene.track("F.Cu", [0.0, 0.0], [5.0, 0.0]);
            let back = scene.track("B.Cu", [0.0, 0.0], [-5.0, 0.0]);
            vec![vec![front], vec![back]]
        }),
        ("the rings around an unplated hole are not joined", 2, |scene| {
            let hole = pad(PadKind::Hole, mm(0.0, 0.0), round(2.0), &["F.Cu", "B.Cu"]);
            let pad = scene.pad(hole, [0.0, 0.0], Side::Front);
            let front = scene.track("F.Cu", [0.8, 0.0], [5.0, 0.0]);
            let back = scene.track("B.Cu", [0.8, 0.0], [5.0, 0.0]);
            vec![vec![pad, front], vec![pad, back]]
        }),
        ("contacts on both sides of a card are not joined", 2, |scene| {
            let shape = PadShape::Rectangle { size: size(1.0, 5.0) };
            let contact = pad(PadKind::Contact, mm(0.0, 0.0), shape, &["F.Cu", "B.Cu"]);
            let pad = scene.pad(contact, [0.0, 0.0], Side::Front);
            let front = scene.track("F.Cu", [0.0, 2.0], [0.0, 9.0]);
            let back = scene.track("B.Cu", [0.0, 2.0], [0.0, 9.0]);
            vec![vec![pad, front], vec![pad, back]]
        }),
        ("two of one component overlap", 2, |scene| {
            let shape = || PadShape::Rectangle { size: size(1.0, 1.0) };
            let right = Pad { at: mm(0.9, 0.0), ..surface(shape()) };
            let apart = Pad { at: mm(3.0, 0.0), ..surface(shape()) };
            let pads = footprint(vec![surface(shape()), right, apart]);
            let pads = scene.footprint(placed(pads, mm(0.0, 0.0), 0, Side::Front));
            vec![vec![pads[0], pads[1]], vec![pads[2]]]
        }),
    ]);
}

#[test]
fn t_copper_03_polygons() {
    const U: [[f64; 2]; 8] =
        [[0.0, 0.0], [6.0, 0.0], [6.0, 6.0], [4.0, 6.0], [4.0, 2.0], [2.0, 2.0], [2.0, 6.0], [0.0, 6.0]];
    check(&[
        ("a track enters one", 2, |scene| {
            let shape = scene.drawing("F.Cu", polygon(&U), 0.0, true);
            let track = scene.track("F.Cu", [1.0, 5.0], [1.0, 9.0]);
            vec![vec![shape, track]]
        }),
        ("a track lies within one", 2, |scene| {
            let shape = scene.drawing("F.Cu", polygon(&U), 0.0, true);
            let track = scene.track("F.Cu", [1.0, 1.0], [5.0, 1.0]);
            vec![vec![shape, track]]
        }),
        ("a track ends in its notch", 2, |scene| {
            let shape = scene.drawing("F.Cu", polygon(&U), 0.0, true);
            let track = scene.track("F.Cu", [3.0, 3.0], [3.0, 9.0]);
            vec![vec![shape], vec![track]]
        }),
        ("a track lies within a ring", 2, |scene| {
            let ring = Shape::Circle { center: mm(0.0, 0.0), radius: long(3.0) };
            let shape = scene.drawing("F.Cu", ring, 0.2, false);
            let track = scene.track("F.Cu", [-1.0, 0.0], [1.0, 0.0]);
            vec![vec![shape], vec![track]]
        }),
        ("a track ends in what a pad draws itself", 2, |scene| {
            let tongue = polygon(&[[0.0, -0.1], [4.0, -0.5], [4.0, 0.5]]);
            let drawings = vec![PadDrawing { shape: tongue, width: long(0.0), filled: true }];
            let shape = PadShape::Custom { base: PadBase::Circle, size: size(0.5, 0.5), drawings };
            let pad = scene.pad(surface(shape), [10.0, 10.0], Side::Front);
            let track = scene.track("F.Cu", [13.5, 10.0], [13.5, 20.0]);
            let beside = scene.track("F.Cu", [11.0, 10.5], [11.0, 20.0]);
            vec![vec![pad, track], vec![beside]]
        }),
        ("one lies on another layer", 4, |scene| {
            let shape = scene.drawing("In2.Cu", polygon(&U), 0.0, true);
            let track = scene.track("In1.Cu", [1.0, 1.0], [5.0, 1.0]);
            vec![vec![shape], vec![track]]
        }),
    ]);
}

#[test]
fn t_copper_03_vias() {
    /// One track on each of the four layers, all ending at the same place.
    fn star(scene: &mut Scene) -> [BoardItem; 4] {
        let mut track = |layer, x, y| scene.track(layer, [0.0, 0.0], [x, y]);
        [track("F.Cu", 5.0, 0.0), track("In1.Cu", 0.0, 5.0), track("In2.Cu", -5.0, 0.0), track("B.Cu", 0.0, -5.0)]
    }
    check(&[
        ("none", 4, |scene| star(scene).map(|track| vec![track]).into()),
        ("through the whole board", 4, |scene| {
            let [front, first, second, back] = star(scene);
            let via = scene.via([0.0, 0.0], "F.Cu", "B.Cu");
            vec![vec![front, first, second, back, via]]
        }),
        ("buried", 4, |scene| {
            let [front, first, second, back] = star(scene);
            let via = scene.via([0.0, 0.0], "In1.Cu", "In2.Cu");
            vec![vec![first, second, via], vec![front], vec![back]]
        }),
        ("from the back to the second inner layer", 4, |scene| {
            let [front, first, second, back] = star(scene);
            let via = scene.via([0.0, 0.0], "B.Cu", "In2.Cu");
            vec![vec![second, back, via], vec![front], vec![first]]
        }),
        ("two that share a layer", 4, |scene| {
            let [front, first, second, back] = star(scene);
            let outer = scene.via([0.0, 0.0], "F.Cu", "In1.Cu");
            let buried = scene.via([0.0, 5.0], "In1.Cu", "In2.Cu");
            vec![vec![front, first, outer, buried], vec![second], vec![back]]
        }),
    ]);
}

#[test]
fn a_net_without_copper_has_no_groups() {
    let mut scene = Scene::new(2);
    scene.track("F.Cu", [0.0, 0.0], [1.0, 0.0]);
    assert_eq!(scene.copper().groups(&"GND".into()), []);
}
