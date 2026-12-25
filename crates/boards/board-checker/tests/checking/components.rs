//! T-DRC-03: places, courtyards and connections of components.

use allsmith_copper_geometry::testing::{
    Scene, footprint, long, mm, pad, placed, points, rectangle, round, size, surface_pad,
};
use allsmith_electronics_model::{Layer, LayerDrawing, PadKind, PadShape, Point, Shape, Side};
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardRule, Outline, PlacedFootprint, Severity};

use crate::support::{at, board, of_rule, problems, rules, texts};

fn drawn(shape: Shape) -> LayerDrawing {
    LayerDrawing { layer: Layer::Courtyard(Side::Front), shape, width: long(0.05), filled: false }
}

/// Needs 4 x 2 mm around its middle.
fn component(reference: &str, at: [f64; 2], angle: i32, side: Side) -> PlacedFootprint {
    let mut own = footprint(vec![surface_pad(round(0.5))]);
    own.drawings.push(drawn(Shape::Rectangle { from: mm(-2.0, -1.0), to: mm(2.0, 1.0) }));
    PlacedFootprint { reference: reference.into(), ..placed(own, mm(at[0], at[1]), angle, side) }
}

fn with_courtyard(shapes: Vec<Shape>) -> Scene {
    let mut scene = board();
    scene.footprint(component_with("R1", shapes));
    scene
}

fn component_with(reference: &str, courtyard: Vec<Shape>) -> PlacedFootprint {
    let mut own = component(reference, [10.0, 10.0], 0, Side::Front);
    let mut footprint = (*own.footprint).clone();
    footprint.drawings = courtyard.into_iter().map(drawn).collect();
    own.footprint = footprint.into();
    own
}

/// The teeth are 5 mm long and lie above each other.
fn comb(teeth: i32) -> Vec<[f64; 2]> {
    let tooth = |index: i32| {
        let [below, above] = [0.0, 0.0002].map(|height| f64::from(index) * 0.0004 + height);
        [[0.0, below], [5.0, below], [5.0, above], [0.0, above]]
    };
    std::iter::once([-1.0, -1.0]).chain((0..teeth).flat_map(tooth)).collect()
}

#[test]
fn t_drc_03_open_connections_are_errors_that_name_both_ends() {
    let mut scene = board();
    scene.footprint(component("R1", [10.0, 10.0], 0, Side::Front));
    scene.footprint(component("C1", [30.0, 10.0], 0, Side::Front));
    let found = of_rule(&scene, BoardRule::UnconnectedItems);
    let [problem] = &found[..] else { panic!("{found:?}") };
    assert_eq!((problem.severity, problem.at), (Severity::Error, at(10.0, 10.0)));
    assert_eq!(problem.text, "pad 1 of R1 (SDA) still has to be connected to pad 1 of C1 (SDA)");
    let owners: Vec<_> = scene.footprints.iter().map(|footprint| footprint.owner).collect();
    assert_eq!(problem.items, [0, 1].map(|index| BoardItem::Pad { owner: owners[index], index: 0 }));
}

#[test]
fn t_drc_03_components_on_the_same_side_must_not_overlap() {
    let overlaps = |second: PlacedFootprint| {
        let mut scene = board();
        scene.footprint(component("R1", [10.0, 10.0], 0, Side::Front));
        scene.footprint(second);
        problems(&scene)
    };
    let found = overlaps(component("C1", [13.0, 10.5], 0, Side::Front));
    let [BoardProblem { rule, severity, items, at: place, layer, text, .. }] = &found[..] else { panic!("{found:?}") };
    assert_eq!((*rule, *severity, &**text), (BoardRule::CourtyardsOverlap, Severity::Error, "R1 and C1 overlap"));
    // They share the rectangle from 11 to 12 mm and from 9.5 to 11 mm.
    assert_eq!((*place, *layer, items.len()), (at(11.5, 10.25), Some(Layer::Courtyard(Side::Front)), 2));

    let turned = overlaps(component("C1", [12.9, 10.0], 90, Side::Front));
    assert_eq!(rules(&turned), [BoardRule::CourtyardsOverlap], "one that is turned");
    assert_eq!(overlaps(component("C1", [13.0, 10.5], 0, Side::Back)), [], "on opposite sides");
    assert_eq!(overlaps(component("C1", [14.0, 10.0], 0, Side::Front)), [], "side by side");
    // Each of them may take 5 micrometres of the other one's room.
    assert_eq!(overlaps(component("C1", [13.992, 10.0], 0, Side::Front)), []);
    let deeper = overlaps(component("C1", [13.988, 10.0], 0, Side::Front));
    assert_eq!(rules(&deeper), [BoardRule::CourtyardsOverlap]);
    assert_eq!(overlaps(component("C1", [13.01, 10.0], 90, Side::Front)), [], "one that is turned further away");
}

#[test]
fn t_drc_03_a_component_that_sticks_out_is_one_error() {
    let mut scene = board();
    let mut wide = component("J1", [94.0, 50.0], 0, Side::Front);
    let mut own = footprint(vec![surface_pad(round(1.0)), surface_pad(round(1.0)), surface_pad(round(1.0))]);
    own.pads[1].at = mm(1.0, 2.0);
    own.pads[2].at = mm(5.0, 3.0);
    wide.footprint = own.into();
    wide.nets = vec![None; 3];
    scene.footprint(wide);
    assert_eq!(problems(&scene), []);

    // Now the second pad reaches over the edge, the third lies outside, and the first is only too near to it.
    scene.edge(&rectangle([0.0, 0.0], [94.8, 100.0]), &[]);
    let found = problems(&scene);
    assert_eq!(rules(&found), [BoardRule::CopperEdgeClearance, BoardRule::OutsideBoard]);
    assert_eq!(texts(&found)[1], "J1 sticks out of the board");
    let owner = scene.footprints[0].owner;
    assert_eq!(found[0].items, [BoardItem::Pad { owner, index: 0 }]);
    assert_eq!((&found[1].items, found[1].severity), (&vec![BoardItem::Footprint(owner)], Severity::Error));
}

#[test]
fn t_drc_03_a_hole_over_the_edge_sticks_out_but_a_courtyard_does_not() {
    let mut scene = board();
    let hole = pad(PadKind::Hole, Point::ORIGIN, round(1.0), &["F.Cu", "B.Cu"]);
    scene.pad(hole, [0.4, 50.0], Side::Front);
    assert_eq!(texts(&problems(&scene)), ["X1 sticks out of the board"]);

    let mut scene = board();
    scene.footprint(component("J1", [1.0, 50.0], 0, Side::Front));
    assert_eq!(problems(&scene), []);
}

#[test]
fn t_drc_03_contacts_belong_at_the_edge() {
    let contact = |x: f64| {
        let mut scene = board();
        let shape = PadShape::Rectangle { size: size(4.0, 1.0) };
        scene.pad(pad(PadKind::Contact, Point::ORIGIN, shape, &["F.Cu", "F.Mask"]), [x, 50.0], Side::Front);
        rules(&problems(&scene))
    };
    assert_eq!(contact(2.0), [], "up to the edge");
    assert_eq!(contact(1.0), [], "over the edge");
    assert_eq!(contact(-3.0), [BoardRule::OutsideBoard], "not on the board at all");
}

#[test]
fn t_drc_03_a_component_without_a_place_is_an_error_and_nothing_else() {
    let mut scene = board();
    scene.footprint(component("R1", [10.0, 10.0], 0, Side::Front));
    scene.footprint(PlacedFootprint { is_placed: false, ..component("R7", [120.0, 10.0], 0, Side::Front) });
    let found = problems(&scene);
    let [problem] = &found[..] else { panic!("{found:?}") };
    assert_eq!((problem.rule, problem.severity, problem.at), (BoardRule::NotPlaced, Severity::Error, at(120.0, 10.0)));
    assert_eq!(problem.items, [BoardItem::Footprint(scene.footprints[1].owner)]);
    assert_eq!(problem.text, "R7 has no place on the board");
}

#[test]
fn components_without_a_place_may_lie_on_each_other_and_be_wrong() {
    let mut scene = board();
    for reference in ["R7", "R8"] {
        let mut waiting = component(reference, [120.0, 10.0], 0, Side::Front);
        let mut own = (*waiting.footprint).clone();
        own.pads = vec![pad(PadKind::Through, Point::ORIGIN, round(1.1), &["F.Cu", "B.Cu"])];
        (waiting.footprint, waiting.is_placed) = (own.into(), false);
        scene.footprint(waiting);
    }
    assert_eq!(rules(&problems(&scene)), [BoardRule::NotPlaced; 2]);
}

#[test]
fn a_board_without_an_outline_is_an_error() {
    let mut scene = board();
    scene.outline = Outline::Missing { reason: "it has a gap at 3, 4 mm".into() };
    scene.pad(surface_pad(round(1.0)), [-50.0, 0.0], Side::Front);
    let found = problems(&scene);
    let [problem] = &found[..] else { panic!("{found:?}") };
    assert_eq!((problem.rule, problem.severity, &problem.items), (BoardRule::InvalidOutline, Severity::Error, &vec![]));
    assert_eq!(problem.layer, Some(Layer::Edge));
    assert_eq!(problem.text, "the board has no valid outline: it has a gap at 3, 4 mm");
}

#[test]
fn a_courtyard_may_be_drawn_in_pieces_and_have_holes() {
    let line = |from: [f64; 2], to: [f64; 2]| Shape::Lines { points: points(&[from, to]) };
    // A frame around a 6 x 6 mm hole, with corners that miss each other by up to 0.02 mm.
    let outside = Shape::Rectangle { from: mm(-5.0, -5.0), to: mm(5.0, 5.0) };
    let inside = vec![
        line([-3.0, -3.0], [3.0, -3.0]),
        line([3.02, 3.0], [3.0, -2.98]),
        line([3.0, 3.0], [-3.0, 3.0]),
        line([-3.0, -3.0], [-3.0, 3.01]),
    ];
    let mut scene = with_courtyard([vec![outside.clone()], inside.clone()].concat());
    scene.footprint(component("C1", [10.0, 10.0], 0, Side::Front));
    assert_eq!(problems(&scene), [], "the other one stands in the hole");
    scene.footprint(component("C2", [12.0, 13.5], 0, Side::Front));
    assert_eq!(texts(&problems(&scene)), ["R1 and C2 overlap"]);

    let without_side = with_courtyard([vec![outside], inside[..3].to_vec()].concat());
    let found = problems(&without_side);
    assert_eq!(texts(&found), ["the courtyard of R1 is not closed"]);
    assert_eq!((found[0].rule, found[0].severity), (BoardRule::MalformedCourtyard, Severity::Error));
}

#[test]
fn a_courtyard_with_very_many_sides_beside_each_other_is_an_error() {
    let with_teeth = |count| problems(&with_courtyard(vec![Shape::Polygon { points: points(&comb(count)) }]));
    assert_eq!(with_teeth(100), []);
    assert_eq!(texts(&with_teeth(10_000)), ["the courtyard of R1 is too complicated to check"]);
}

#[test]
fn courtyards_that_cross_each_other_very_often_overlap() {
    let lying = comb(1_000);
    let upright: Vec<_> = lying.iter().map(|[x, y]| [*y, *x]).collect();
    let mut scene = board();
    scene.footprint(component_with("R1", vec![Shape::Polygon { points: points(&lying) }]));
    scene.footprint(component_with("C1", vec![Shape::Polygon { points: points(&upright) }]));
    assert_eq!(texts(&problems(&scene)), ["R1 and C1 overlap"]);
}

#[test]
fn a_courtyard_that_crosses_itself_is_an_error() {
    let bow_tie = Shape::Polygon { points: points(&[[-2.0, -1.0], [2.0, 1.0], [2.0, -1.0], [-2.0, 1.0]]) };
    let twice = Shape::Rectangle { from: mm(-2.0, -1.0), to: mm(2.0, 1.0) };
    for (shapes, place) in [(vec![bow_tie], at(10.0, 10.0)), (vec![twice.clone(), twice], at(8.0, 9.0))] {
        let found = problems(&with_courtyard(shapes));
        assert_eq!(texts(&found), ["the courtyard of R1 crosses itself"]);
        assert_eq!(found[0].at, place);
    }
}
