//! T-DRC-10: pins and screws that come out under another component.

use allsmith_copper_geometry::testing::{footprint, long, mm, pad, placed, round, size, surface_pad};
use allsmith_electronics_model::{Layer, LayerDrawing, Pad, PadKind, PadShape, Shape, Side, Size};
use allsmith_electronics_state::{BoardItem, BoardProblem, BoardRule, PlacedFootprint, Severity};

use crate::support::{at, bare_hole, bare_slot, board, last_footprint, problems, rules, texts};

fn courtyard(side: Side, [width, height]: [f64; 2]) -> LayerDrawing {
    let [x, y] = [width / 2.0, height / 2.0];
    let shape = Shape::Rectangle { from: mm(-x, -y), to: mm(x, y) };
    LayerDrawing { layer: Layer::Courtyard(side), shape, width: long(0.05), filled: false }
}

/// Needs 20 x 6 mm around (50, 50) on each of these sides.
fn cover(sides: &[Side]) -> PlacedFootprint {
    let mut own = footprint(vec![surface_pad(round(0.5))]);
    own.drawings = sides.iter().map(|side| courtyard(*side, [20.0, 6.0])).collect();
    PlacedFootprint { reference: "U1".into(), ..placed(own, mm(50.0, 50.0), 0, Side::Front) }
}

/// Plated, and 1 mm wide.
fn pin(x: f64, y: f64) -> Pad {
    pad(PadKind::Through, mm(x, y), round(1.7), &["*.Cu", "*.Mask"])
}

/// Its middle is that of the cover, and it asks for no room itself.
fn connector(pads: Vec<Pad>) -> PlacedFootprint {
    PlacedFootprint { reference: "J1".into(), ..placed(footprint(pads), mm(50.0, 50.0), 0, Side::Back) }
}

fn found_under(cover: PlacedFootprint, other: PlacedFootprint) -> Vec<BoardProblem> {
    let mut scene = board();
    scene.footprint(cover);
    scene.footprint(other);
    problems(&scene)
}

#[test]
fn t_drc_10_a_pin_needs_its_place_on_both_sides() {
    for side in [Side::Front, Side::Back] {
        let mut scene = board();
        scene.footprint(PlacedFootprint { side, ..cover(&[Side::Front]) });
        scene.footprint(PlacedFootprint { side: side.other(), ..connector(vec![pin(5.0, 0.0)]) });
        let found = problems(&scene);
        let [BoardProblem { rule, severity, items, at: place, layer, text, .. }] = &found[..] else {
            panic!("{found:?}")
        };
        assert_eq!((*rule, *severity), (BoardRule::PthInsideCourtyard, Severity::Error));
        assert_eq!(text, "the hole of pad 1 of J1 (SDA) lies under U1");
        let [cover, connector] = [0, 1].map(|index| scene.footprints[index].owner);
        assert_eq!(*items, [BoardItem::Pad { owner: connector, index: 0 }, BoardItem::Footprint(cover)]);
        assert_eq!((*place, *layer), (at(55.0, 50.0), Some(Layer::Courtyard(side))));
    }
}

#[test]
fn t_drc_10_a_hole_may_touch_the_courtyard_but_not_reach_in() {
    // The courtyard ends 10 mm beside the middle.
    let with_hole_at = |x: f64| rules(&found_under(cover(&[Side::Front]), connector(vec![pin(x, 0.0)])));
    assert_eq!(with_hole_at(10.4), [BoardRule::PthInsideCourtyard], "its middle lies outside");
    assert_eq!(with_hole_at(10.5), []);
    // As with two courtyards, 5 micrometres are allowed.
    assert_eq!(with_hole_at(10.496), []);
    assert_eq!(with_hole_at(10.49), [BoardRule::PthInsideCourtyard]);
}

#[test]
fn t_drc_10_holes_for_screws_and_slots_count_as_well() {
    let mut scene = board();
    bare_hole(&mut scene, [55.0, 50.0]);
    scene.footprint(cover(&[Side::Front]));
    let found = problems(&scene);
    assert_eq!(texts(&found), ["a hole of X1 lies under U1"]);
    assert_eq!((found[0].rule, found[0].severity), (BoardRule::NpthInsideCourtyard, Severity::Error));

    // The slot ends at 21.5 mm.
    let under_cover_from = |y: f64| {
        let mut scene = board();
        bare_slot(&mut scene);
        scene.footprint(PlacedFootprint { at: mm(20.0, y + 3.0), ..cover(&[Side::Front]) });
        rules(&problems(&scene))
    };
    assert_eq!(under_cover_from(21.4), [BoardRule::NpthInsideCourtyard]);
    assert_eq!(under_cover_from(21.5), []);
}

#[test]
fn t_drc_10_all_holes_of_one_component_are_one_mistake() {
    let peg = pad(PadKind::Hole, mm(0.0, -2.0), round(1.0), &["*.Cu"]);
    let pins = [-8.0, -4.0, 4.0, 8.0, 12.0].map(|x| pin(x, 0.0));
    let connector = connector(pins.into_iter().chain([peg]).collect());
    let found = found_under(cover(&[Side::Front, Side::Back]), connector);
    assert_eq!(rules(&found), [BoardRule::PthInsideCourtyard, BoardRule::NpthInsideCourtyard]);
    // The fifth pin stands beside it, and each hole counts once although both sides are covered.
    let expected = ["the hole of pad 1 of J1 (SDA) and 3 more of its holes lie under U1", "a hole of J1 lies under U1"];
    assert_eq!(texts(&found), expected);
    assert_eq!(found[0].layer, Some(Layer::Courtyard(Side::Front)));
}

#[test]
fn t_drc_10_components_that_overlap_anyway_are_only_listed_for_that() {
    let mut other = footprint(vec![pin(0.0, 2.0)]);
    other.drawings = vec![courtyard(Side::Back, [4.0, 6.0])];
    let connector = PlacedFootprint { footprint: other.into(), ..connector(vec![pin(0.0, 2.0)]) };
    assert_eq!(rules(&found_under(cover(&[Side::Front]), connector)), [BoardRule::CourtyardsOverlap]);
}

#[test]
fn t_drc_10_only_what_sticks_out_under_another_component_counts() {
    let mut scene = board();
    let mut with_own_pin = (*cover(&[Side::Front]).footprint).clone();
    with_own_pin.pads.push(pin(5.0, 0.0));
    scene.footprint(cover(&[Side::Front]));
    last_footprint(&mut scene).footprint = with_own_pin.into();
    last_footprint(&mut scene).nets = vec![None; 2];
    scene.via([45.0, 50.0], "F.Cu", "B.Cu");
    assert_eq!(problems(&scene), [], "its own pin, and a via");

    let waiting = |component: PlacedFootprint| PlacedFootprint { is_placed: false, ..component };
    let connector = || connector(vec![pin(0.0, 2.0)]);
    let found = [
        found_under(waiting(cover(&[Side::Front])), connector()),
        found_under(cover(&[Side::Front]), waiting(connector())),
    ];
    assert_eq!(found.map(|found| rules(&found)), [[BoardRule::NotPlaced]; 2], "one that has no place yet");
}

#[test]
fn t_drc_10_narrow_holes_in_footprints_are_vias() {
    let with_hole = |kind: PadKind, hole: Size| {
        let copper = Size::new(hole.width + long(0.4), hole.height + long(0.4));
        let shape = PadShape::Oval { size: if kind == PadKind::Hole { hole } else { copper } };
        let pad = Pad { hole: Some(hole), ..pad(kind, mm(5.0, 0.0), shape, &["*.Cu"]) };
        rules(&found_under(cover(&[Side::Front]), connector(vec![pad])))
    };
    assert_eq!(with_hole(PadKind::Through, size(0.39, 0.39)), []);
    assert_eq!(with_hole(PadKind::Through, size(0.4, 0.4)), [BoardRule::PthInsideCourtyard]);
    assert_eq!(with_hole(PadKind::Through, size(0.3, 1.0)), [BoardRule::PthInsideCourtyard], "a slot");
    assert_eq!(with_hole(PadKind::Hole, size(0.3, 0.3)), [BoardRule::NpthInsideCourtyard], "a peg");
}
