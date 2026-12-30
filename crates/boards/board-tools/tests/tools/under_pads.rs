//! T-BTOOL-06: vias that lead the heat of a pad to the other layers.

use std::sync::Arc;

use allsmith_board_tools::BoardTool;
use allsmith_copper_geometry::testing::{footprint, long, mm, placed, rectangle, round, size, surface_pad};
use allsmith_electronics_model::{Angle, Pad, PadShape, Side};
use allsmith_electronics_state::PlacedFootprint;

use crate::bench::{Bench, Settled, dumbbell, sentences};

/// 60 x 60 mm with ground on the back, and a chip in the middle with this pad as number 9 and a small one beside it.
fn chip(heat: PadShape) -> Bench {
    let mut bench = Bench::new();
    bench.scene.edge(&rectangle([0.0, 0.0], [60.0, 60.0]), &[]);
    bench.scene.area_of("GND", &["B.Cu"], &rectangle([1.0, 1.0], [59.0, 59.0]));
    let heat = Pad { number: "9".into(), ..surface_pad(heat) };
    let small = Pad { number: "1".into(), at: mm(-4.0, 0.0), ..surface_pad(round(0.4)) };
    let body = placed(footprint(vec![heat, small]), mm(30.0, 30.0), 0, Side::Front);
    bench.scene.footprint(PlacedFootprint { reference: "U1".into(), nets: vec![Some("GND".into()), None], ..body });
    bench
}

fn under(pad: &str, spacing: Option<f64>) -> BoardTool {
    BoardTool::HeatVias { pad: pad.into(), spacing: spacing.map(long) }
}

/// Seen from the middle of the chip.
fn places(board: &Settled) -> Vec<[f64; 2]> {
    let places = board.vias().iter().map(|via| (via.at - mm(30.0, 30.0)).mm());
    places.collect()
}

fn square(side: f64) -> PadShape {
    PadShape::Rectangle { size: size(side, side) }
}

#[test]
fn t_btool_06_vias_under_a_square_pad() {
    let (after, outcome) = chip(square(3.0)).settled().used(&under("U1.9", None));
    let rows = [1.0, 0.0, -1.0].map(|y| [-1.0, 0.0, 1.0].map(|x| [x, y]));
    assert_eq!(places(&after), rows.concat());
    let via = &after.vias()[0];
    assert_eq!((via.diameter, via.hole, via.net.as_ref()), (long(0.5), long(0.3), Some(&"GND".into())));
    assert_eq!(after.broken_rules(), []);
    assert_eq!(outcome.summary, ["9 vias of GND were added"]);
    let solder = "vias in a pad draw solder away from U1.9, unless the manufacturer fills them";
    assert_eq!(sentences(&outcome.to_check), [solder]);
}

#[test]
fn t_btool_06_vias_under_other_pads() {
    let (after, _) = chip(square(2.6)).settled().used(&under("U1.9", None));
    assert_eq!(places(&after).len(), 9, "rows that fill the pad");
    let (after, _) = chip(square(2.4)).settled().used(&under("U1.9", None));
    let rows = [0.5, -0.5].map(|y| [[-0.5, y], [0.5, y]]);
    assert_eq!(places(&after), rows.concat(), "two rows around its middle fit better than one in it");
    let (after, _) = chip(round(2.0)).settled().used(&under("U1.9", None));
    assert_eq!(places(&after), rows.concat(), "a round one");
    let (after, _) = chip(square(2.6)).settled().used(&under("u1.9", Some(2.1)));
    assert_eq!(places(&after).len(), 4, "further apart");
    let (after, _) = chip(square(0.5)).settled().used(&under("U1.9", None));
    assert_eq!(places(&after), [[0.0, 0.0]], "exactly as large as a via");
}

#[test]
fn t_btool_06_vias_turn_with_their_pad() {
    let mut bench = chip(PadShape::Rectangle { size: size(3.0, 0.6) });
    Arc::make_mut(&mut bench.scene.footprints[0]).angle = Angle::from_degrees(90);
    let (after, _) = bench.settled().used(&under("U1.9", None));
    assert_eq!(places(&after), [[0.0, -1.0], [0.0, 0.0], [0.0, 1.0]]);
}

#[test]
fn t_btool_06_holes_that_are_there_stay_free() {
    let mut bench = chip(square(3.0));
    bench.scene.via_of("GND", [30.0, 30.0], "F.Cu", "B.Cu");
    let (after, outcome) = bench.settled().used(&under("U1.9", None));
    assert_eq!(after.vias().len(), 9);
    assert_eq!(sentences(&outcome.left_out), ["1 place is too close to a hole"]);
    assert_eq!(after.broken_rules(), []);
}

#[test]
fn t_btool_06_the_way_of_another_area_under_the_pad_stays_open() {
    let mut bench = chip(square(3.0));
    let plane = dumbbell([[2.0, 2.0], [28.0, 58.0]], [29.4, 30.6], [[32.0, 2.0], [58.0, 58.0]]);
    bench.power_plane(&plane, [[10.0, 10.0], [50.0, 10.0]]);
    let (after, outcome) = bench.settled().used(&under("U1.9", None));
    let rows = [1.0, -1.0].map(|y| [-1.0, 0.0, 1.0].map(|x| [x, y]));
    assert_eq!(places(&after), rows.concat());
    assert_eq!(after.broken_rules(), []);
    let free = "3 places are left free, because a via there would cut something off from a copper area";
    assert_eq!(sentences(&outcome.left_out), [free]);
}

#[test]
fn t_btool_06_the_largest_pad_with_the_number() {
    let mut bench = chip(square(3.0));
    let chip = Arc::make_mut(&mut bench.scene.footprints[0]);
    let own = Arc::make_mut(&mut chip.footprint);
    own.pads.insert(0, Pad { number: "9".into(), at: mm(6.0, 0.0), ..surface_pad(square(1.0)) });
    chip.nets.insert(0, Some("GND".into()));
    let (after, _) = bench.settled().used(&under("U1.9", None));
    assert_eq!(places(&after).len(), 9);
}

#[test]
fn t_btool_06_a_pad_whose_heat_has_nowhere_to_go() {
    let mut bench = chip(square(3.0));
    bench.scene.board.areas.clear();
    let (after, outcome) = bench.settled().used(&under("U1.9", None));
    assert_eq!(after.vias().len(), 9);
    let nowhere = "U1.9 has no copper area of GND on another layer, so the vias lead its heat nowhere";
    assert_eq!(sentences(&outcome.to_check)[1..], [nowhere]);
}

#[test]
fn t_btool_06_pads_that_take_no_vias() {
    let refused = |bench: &Bench, pad: &str| bench.settled().work_out(&under(pad, None)).unwrap_err().to_string();
    let bench = chip(square(0.4));
    assert_eq!(refused(&bench, "U1.9"), "pad is too small for a via of 0.5 mm");
    assert_eq!(refused(&bench, "U1.1"), "pad has no net");
    assert_eq!(refused(&bench, "U1.7"), "U1.7 is not on this board");
    assert_eq!(refused(&bench, "U2.9"), "U2 is not on this board");
    assert_eq!(refused(&bench, "U1"), "pad has to be named by its component and number, such as U1.9");
    let mut beside = chip(square(3.0));
    Arc::make_mut(&mut beside.scene.footprints[0]).is_placed = false;
    assert_eq!(refused(&beside, "U1.9"), "pad belongs to a component without a place");
    let close = chip(square(3.0)).settled().work_out(&under("U1.9", Some(0.4))).unwrap_err();
    assert_eq!(close.to_string(), "spacing has to be 0.55 mm or more for vias of 0.5 mm");
}
