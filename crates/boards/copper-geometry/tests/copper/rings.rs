//! T-COPPER-05: on which layers a via has a ring of copper, as KiCad counts it.

use std::sync::Arc;

use allsmith_copper_geometry::testing::{NET, Scene, layers, mm, pad, points, polygon, rectangle, round, surface_pad};
use allsmith_electronics_model::{
    Area, AreaKind, CopperLayer, Forbidden, Layer, LayerSet, PadKind, Point, Side, Via, ViaRings,
};
use allsmith_electronics_state::BoardItem;

use ViaRings::{All, Joined, JoinedAndEnds};

/// What lies around a via at the origin, and for each setting the layers with a ring, from the front to the back.
type Case = (&'static str, fn(&mut Scene) -> BoardItem, [&'static str; 2]);

/// Its ring reaches 0.3 mm from the middle, and its hole 0.15 mm.
fn ringed(rings: ViaRings, draw: fn(&mut Scene) -> BoardItem) -> String {
    let mut scene = Scene::new(4);
    let via = scene.via([0.0, 0.0], "F.Cu", "B.Cu");
    scene.with_rings(rings);
    draw(&mut scene);
    let copper = scene.copper();
    let shape = copper.shapes().iter().find(|shape| shape.item == via).unwrap();
    assert_eq!(shape.layers.without(copper.bare_layers(via)), shape.layers);
    assert_eq!(shape.layers.and(copper.bare_layers(via)), layers(&["F.Cu", "In1.Cu", "In2.Cu", "B.Cu"]));
    assert_eq!(copper.holes().iter().find(|hole| hole.item == via).unwrap().layers.iter().count(), 4);
    CopperLayer::stack(4).map(|layer| if shape.layers.contains(Layer::Copper(layer)) { 'x' } else { '.' }).collect()
}

fn check(cases: &[Case]) {
    for (name, draw, [joined, and_ends]) in cases {
        assert_eq!(ringed(Joined, *draw), *joined, "{name}");
        assert_eq!(ringed(JoinedAndEnds, *draw), *and_ends, "{name}, with the ends");
        assert_eq!(ringed(All, *draw), "xxxx", "{name}, with all rings");
    }
}

/// From `left` on, on the first inner layer.
fn plane(scene: &mut Scene, net: &str, left: f64) -> BoardItem {
    plane_with(scene, net, left, 0)
}

fn plane_with(scene: &mut Scene, net: &str, left: f64, rank: u32) -> BoardItem {
    let area = scene.area_of(net, &["In1.Cu"], &rectangle([left, -5.0], [10.0, 5.0]));
    let AreaKind::Copper { priority, .. } = &mut area.kind else { panic!("it is no copper") };
    *priority = rank;
    BoardItem::Area(area.id)
}

#[test]
fn t_copper_05_a_track_or_drawing() {
    check(&[
        ("a track to its middle", |scene| scene.track("In1.Cu", [5.0, 0.0], [0.0, 0.0]), [".x..", "xx.x"]),
        ("one that ends at its hole", |scene| scene.track("In1.Cu", [5.0, 0.0], [0.2, 0.0]), [".x..", "xx.x"]),
        ("one that only meets the ring", |scene| scene.track("In1.Cu", [5.0, 0.0], [0.3, 0.0]), ["....", "x..x"]),
        ("one that passes over the hole", |scene| scene.track("In2.Cu", [5.0, 0.2], [-5.0, 0.2]), ["..x.", "x.xx"]),
        ("one of another net", |scene| scene.track_of("SCL", "In1.Cu", mm(5.0, 0.0), mm(0.0, 0.0)), ["....", "x..x"]),
        (
            "a drawing of its net",
            |scene| scene.drawing("In1.Cu", polygon(&rectangle([-1.0, -1.0], [1.0, 1.0])), 0.1, true),
            ["....", "x..x"],
        ),
    ]);
}

#[test]
fn t_copper_05_another_via_or_a_pad() {
    check(&[
        ("a via whose ring covers the hole", |scene| scene.via([0.4, 0.0], "F.Cu", "B.Cu"), ["xxxx", "xxxx"]),
        ("one whose ring only meets the ring", |scene| scene.via([0.5, 0.0], "F.Cu", "B.Cu"), ["....", "xxxx"]),
        ("one whose ring just meets the ring", |scene| scene.via([0.6, 0.0], "F.Cu", "B.Cu"), ["....", "x..x"]),
        ("the same at an angle", |scene| scene.via([0.36, 0.48], "F.Cu", "B.Cu"), ["....", "x..x"]),
        ("one a micrometre nearer", |scene| scene.via([0.599, 0.0], "F.Cu", "B.Cu"), ["....", "xxxx"]),
        ("one between the inner layers", |scene| scene.via([0.4, 0.0], "In1.Cu", "In2.Cu"), [".xx.", "xxxx"]),
        ("one of another net", |scene| scene.via_of("SCL", [0.4, 0.0], "F.Cu", "B.Cu"), ["....", "x..x"]),
        (
            "two that both leave rings out",
            |scene| {
                let other = scene.via([0.2, 0.0], "F.Cu", "B.Cu");
                scene.with_rings(Joined);
                other
            },
            ["xxxx", "xxxx"],
        ),
        (
            "the same with holes apart",
            |scene| {
                let other = scene.via([0.4, 0.0], "F.Cu", "B.Cu");
                scene.with_rings(Joined);
                other
            },
            ["....", "xxxx"],
        ),
        (
            "a drilled pad",
            |scene| scene.pad(pad(PadKind::Through, Point::ORIGIN, round(2.0), &["*.Cu"]), [1.0, 0.0], Side::Front),
            ["xxxx", "xxxx"],
        ),
        ("a pad on the back", |scene| scene.pad(surface_pad(round(2.0)), [1.0, 0.0], Side::Back), ["...x", "x..x"]),
    ]);
}

#[test]
fn t_copper_05_an_area() {
    check(&[
        ("one of its net", |scene| plane(scene, NET, -5.0), [".x..", "xx.x"]),
        ("one that reaches its hole", |scene| plane(scene, NET, 0.1), [".x..", "xx.x"]),
        ("one that only reaches the ring", |scene| plane(scene, NET, 0.2), ["....", "x..x"]),
        ("one of another net", |scene| plane(scene, "GND", -5.0), ["....", "x..x"]),
        (
            "one below a higher one of another net",
            |scene| {
                plane(scene, NET, -5.0);
                plane_with(scene, "GND", -4.0, 1)
            },
            ["....", "x..x"],
        ),
        (
            "one above a lower one of another net",
            |scene| {
                plane_with(scene, NET, -4.0, 2);
                plane_with(scene, "GND", -5.0, 1)
            },
            [".x..", "xx.x"],
        ),
        (
            "one beside a higher one of another net",
            |scene| {
                plane(scene, NET, -5.0);
                plane_with(scene, "GND", 0.2, 1)
            },
            [".x..", "xx.x"],
        ),
        (
            "one level with one of another net",
            |scene| {
                plane(scene, NET, -5.0);
                plane(scene, "GND", -4.0)
            },
            [".x..", "xx.x"],
        ),
        (
            "one with a cut-out around the hole",
            |scene| {
                let area = plane(scene, NET, -5.0);
                last_area(scene).cutouts = vec![points(&rectangle([-1.0, -1.0], [1.0, 1.0]))];
                area
            },
            ["....", "x..x"],
        ),
        (
            "one that nothing may lie in",
            |scene| {
                let area = plane(scene, NET, -5.0);
                last_area(scene).kind = AreaKind::Keepout { forbids: Forbidden::default() };
                area
            },
            ["....", "x..x"],
        ),
    ]);
}

fn last_area(scene: &mut Scene) -> &mut Area {
    Arc::make_mut(scene.board.areas.last_mut().unwrap())
}

#[test]
fn t_copper_05_the_ends_of_a_via_that_does_not_go_through() {
    let mut scene = Scene::new(4);
    let via = scene.via([0.0, 0.0], "In2.Cu", "F.Cu");
    scene.with_rings(JoinedAndEnds);
    assert_eq!(scene.copper().bare_layers(via), layers(&["In1.Cu"]));
}

#[test]
fn t_copper_05_nothing_is_near_where_a_via_has_no_ring() {
    let mut scene = Scene::new(4);
    let via = scene.via([0.0, 0.0], "F.Cu", "B.Cu");
    scene.with_rings(JoinedAndEnds);
    let other = scene.via([5.0, 0.0], "F.Cu", "B.Cu");
    let copper = scene.copper();
    let near = |layer: &str| {
        let bounds = copper.shapes().iter().map(|shape| shape.bounds).reduce(allsmith_electronics_model::Bounds::and);
        copper.near(layer.parse().unwrap(), bounds.unwrap()).map(|shape| shape.item).collect::<Vec<_>>()
    };
    assert_eq!((near("F.Cu"), near("In1.Cu"), near("B.Cu")), (vec![via, other], vec![other], vec![via, other]));
    assert_eq!(copper.bare_layers(other), LayerSet::default());
    assert_eq!(copper.bare_vias().len(), 1);
}

#[test]
fn t_copper_05_without_a_net() {
    let mut scene = Scene::new(4);
    let via = scene.via([0.0, 0.0], "F.Cu", "B.Cu");
    scene.with_rings(Joined);
    let without_net = |via: &mut Arc<Via>| Arc::make_mut(via).net = None;
    scene.board.vias.iter_mut().for_each(without_net);
    let alone = scene.copper();
    scene.track("In1.Cu", [5.0, 0.0], [0.0, 0.0]);
    let beside_a_net = scene.copper();
    assert_eq!(alone.bare_layers(via), beside_a_net.bare_layers(via));
    scene.board.tracks.iter_mut().for_each(|track| Arc::make_mut(track).net = None);
    assert_eq!(scene.copper().bare_layers(via), layers(&["F.Cu", "In2.Cu", "B.Cu"]));
    plane(&mut scene, NET, -5.0);
    let AreaKind::Copper { net, .. } = &mut last_area(&mut scene).kind else { panic!("it is no copper") };
    *net = None;
    scene.board.tracks.clear();
    assert_eq!(scene.copper().bare_layers(via), alone.bare_layers(via));
}
