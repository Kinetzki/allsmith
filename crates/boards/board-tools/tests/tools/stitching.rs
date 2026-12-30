//! T-BTOOL-05: rows of vias between the areas of a net.

use std::sync::Arc;

use allsmith_board_tools::BoardTool;
use allsmith_copper_geometry::testing::{long, rectangle, round, surface_pad};
use allsmith_electronics_model::{AreaJoin, AreaKind, Forbidden, Side};
use allsmith_electronics_state::BoardItem;

use crate::bench::{Bench, Settled, dumbbell, pin, sentences};

const BOTH: [&str; 2] = ["F.Cu", "B.Cu"];

/// 30 x 30 mm with ground on these layers up to 1 mm from the edge, and a pin of it at 5, 5.
fn grounded(layers: &[&str]) -> Bench {
    let mut bench = Bench::new();
    bench.scene.edge(&rectangle([0.0, 0.0], [30.0, 30.0]), &[]);
    bench.scene.area_of("GND", layers, &rectangle([1.0, 1.0], [29.0, 29.0]));
    bench.scene.pad_of("GND", pin(1.6), [5.0, 5.0], Side::Front);
    bench
}

fn stitch(spacing: Option<f64>) -> BoardTool {
    BoardTool::Stitch { net: "GND".into(), area: None, spacing: spacing.map(long) }
}

/// Around the middle of the board, from the top left. The places around the pin stay free.
fn lattice(steps: i32, spacing: f64) -> Vec<[f64; 2]> {
    let place = |step: i32| ((15.0 + f64::from(step) * spacing) * 1e6).round() / 1e6;
    let all = (-steps..=steps).rev().flat_map(|y| (-steps..=steps).map(move |x| [place(x), place(y)]));
    all.filter(|[x, y]| (x - 5.0).hypot(y - 5.0) >= spacing).collect()
}

#[test]
fn t_btool_05_vias_stand_in_equal_rows_and_break_no_rule() {
    let (after, outcome) = grounded(&BOTH).settled().used(&stitch(Some(2.0)));
    assert_eq!(after.via_places(), lattice(6, 2.0));
    assert_eq!(outcome.summary, ["168 vias of GND were added"]);
    assert_eq!((outcome.done.len(), outcome.left_out.len()), (168, 0));
    let via = &after.vias()[0];
    assert_eq!((via.diameter, via.hole, via.net.as_ref()), (long(0.6), long(0.3), Some(&"GND".into())));
    assert_eq!(after.broken_rules(), []);
}

#[test]
fn t_btool_05_another_time_there_is_nothing_to_add() {
    let (stitched, _) = grounded(&BOTH).settled().used(&stitch(Some(2.0)));
    let again = stitched.work_out(&stitch(Some(2.0))).unwrap();
    assert_eq!((again.edits, again.done), Default::default());
    assert_eq!(again.summary, ["No via of GND was added"]);
    assert_eq!(sentences(&again.left_out), ["168 places have a via or a pin of GND nearby already"]);
}

#[test]
fn t_btool_05_the_usual_distance_goes_by_the_vias() {
    let (after, _) = grounded(&BOTH).settled().used(&stitch(None));
    assert_eq!(after.via_places(), lattice(4, 3.0));

    let mut bench = grounded(&BOTH);
    let class = &mut bench.scene.board.rules.default;
    (class.via_diameter, class.via_hole) = (long(1.8), long(0.9));
    let (after, _) = bench.settled().used(&stitch(None));
    assert_eq!(after.via_places(), lattice(3, 3.6));
    assert_eq!(after.broken_rules(), []);
}

/// Ground lies on the front and on the first inner layer, so only vias come to the back.
#[test]
fn t_btool_05_places_are_left_out_for_a_reason() {
    let mut bench = grounded(&["F.Cu", "In1.Cu"]);
    bench.scene.board.copper_layers = 4;
    for pin in &mut bench.scene.footprints {
        Arc::make_mut(pin).copper_layers = 4;
    }
    // Where an area leaves room around something, nobody expects a via.
    bench.scene.track("F.Cu", [10.0, 11.2], [20.0, 11.2]);
    bench.scene.track("B.Cu", [10.0, 21.0], [20.0, 21.0]);
    bench.scene.pad(surface_pad(round(1.0)), [25.0, 25.0], Side::Back);
    bench.scene.via_of("GND", [14.0, 16.0], "F.Cu", "B.Cu");
    let keepout = bench.scene.area_of("GND", &["B.Cu"], &rectangle([1.0, 26.0], [6.0, 29.0]));
    keepout.kind = AreaKind::Keepout { forbids: Forbidden { vias: true, ..Forbidden::default() } };
    let plane = bench.scene.area_of("GND", &["F.Cu", "In1.Cu"], &rectangle([20.0, 2.0], [28.0, 6.0]));
    let AreaKind::Copper { priority, fill, .. } = &mut plane.kind else { panic!("it is a copper area") };
    (*priority, fill.pads) = (1, AreaJoin::Solid);
    bench.scene.pad_of("GND", surface_pad(round(1.0)), [23.0, 5.0], Side::Front);

    let before = bench.settled();
    let (after, outcome) = before.used(&stitch(Some(2.0)));
    assert_eq!(
        sentences(&outcome.left_out),
        [
            "4 places have a via or a pin of GND nearby already",
            "1 place lies in a pad, where a via draws solder away",
            "6 places are too close to copper of another net",
            "2 places are too close to a keep-out area",
        ]
    );
    assert_eq!(after.broken_rules(), before.broken_rules());
    let along_the_track = after.via_places().into_iter().filter(|[_, y]| *y == 11.0);
    let expected = [3.0, 5.0, 7.0, 9.0, 21.0, 23.0, 25.0, 27.0].map(|x| [x, 11.0]);
    assert_eq!(along_the_track.collect::<Vec<_>>(), expected);
}

#[test]
fn t_btool_05_nothing_is_cut_off_from_other_areas() {
    let mut bench = grounded(&BOTH);
    // Three places lie in the middle of the way, which is too narrow for a via and copper on both of its sides.
    let plane = dumbbell([[1.0, 1.0], [12.2, 29.0]], [14.4, 15.6], [[17.8, 1.0], [29.0, 29.0]]);
    bench.power_plane(&plane, [[4.0, 8.0], [26.0, 8.0]]);
    let before = bench.settled();
    assert_eq!(before.state.open_connections, []);
    let (after, outcome) = before.used(&stitch(Some(2.0)));
    assert_eq!(after.broken_rules(), before.broken_rules());
    let free = "3 places are left free, because a via there would cut something off from a copper area";
    assert_eq!(sentences(&outcome.left_out), [free]);
    let in_row: Vec<_> = after.via_places().into_iter().filter(|[_, y]| *y == 15.0).map(|[x, _]| x).collect();
    assert_eq!(in_row, [3.0, 5.0, 7.0, 9.0, 11.0, 19.0, 21.0, 23.0, 25.0, 27.0]);
}

#[test]
fn t_btool_05_only_within_one_area() {
    let mut bench = grounded(&BOTH);
    let other = bench.scene.area_of("GND", &BOTH, &rectangle([40.0, 1.0], [50.0, 9.0])).id;
    bench.scene.pad_of("GND", pin(1.6), [42.0, 5.0], Side::Front);
    bench.scene.edge(&rectangle([0.0, 0.0], [60.0, 30.0]), &[]);
    let foreign = bench.scene.area_of("VCC", &["F.Cu"], &rectangle([52.0, 1.0], [59.0, 9.0])).id;
    let settled = bench.settled();
    let within = |area: String| BoardTool::Stitch { net: "GND".into(), area: Some(area), spacing: Some(long(2.0)) };
    let (after, _) = settled.used(&within(BoardItem::Area(other).to_string()));
    let expected = [7.0, 5.0, 3.0].map(|y| [41.0, 43.0, 45.0, 47.0, 49.0].map(|x| [x, y])).concat();
    let is_free = |[x, y]: &[f64; 2]| (x - 42.0).hypot(y - 5.0) >= 2.0;
    assert_eq!(after.via_places(), expected.into_iter().filter(is_free).collect::<Vec<_>>());
    let refused = |area: String| settled.work_out(&within(area)).unwrap_err().to_string();
    assert_eq!(refused(BoardItem::Area(foreign).to_string()), "area is no copper area of GND");
    assert_eq!(refused("area:7".into()), "area:7 is not on this board");
}

#[test]
fn t_btool_05_an_area_that_nothing_connected_comes_back() {
    let mut bench = Bench::new();
    bench.scene.edge(&rectangle([0.0, 0.0], [30.0, 30.0]), &[]);
    bench.scene.area_of("GND", &BOTH, &rectangle([1.0, 1.0], [29.0, 29.0]));
    bench.scene.pad_of("GND", surface_pad(round(1.0)), [15.0, 15.0], Side::Front);
    let before = bench.settled();
    let pieces = |board: &Settled| board.state.areas.iter().map(|area| area.pieces.len()).collect::<Vec<_>>();
    assert_eq!(pieces(&before), [1, 0]);
    assert_eq!(pieces(&before.used(&stitch(None)).0), [1, 1]);
}

#[test]
fn t_btool_05_what_cannot_be_stitched() {
    let mut bench = grounded(&BOTH);
    bench.scene.area_of("VCC", &["F.Cu"], &rectangle([40.0, 1.0], [50.0, 9.0]));
    let settled = bench.settled();
    let refused = |net: &str, spacing: Option<f64>| {
        let tool = BoardTool::Stitch { net: net.into(), area: None, spacing: spacing.map(long) };
        settled.work_out(&tool).unwrap_err().to_string()
    };
    assert_eq!(refused("VCC", None), "net has copper areas on fewer than two layers, so vias would join nothing");
    assert_eq!(refused("VDD", None), "VDD is not on this board");
    assert_eq!(refused("GND", Some(0.5)), "spacing has to be 0.6 mm or more for vias of 0.6 mm");
    assert_eq!(refused("GND", Some(0.05)), "spacing has to be 0.6 mm or more for vias of 0.6 mm");
}

#[test]
fn t_btool_05_at_most_2000_at_once() {
    let mut bench = Bench::new();
    bench.scene.area_of("GND", &BOTH, &rectangle([1.0, 1.0], [99.0, 99.0]));
    bench.scene.pad_of("GND", pin(1.6), [50.0, 50.0], Side::Front);
    let (after, outcome) = bench.settled().used(&stitch(Some(1.0)));
    assert_eq!((after.vias().len(), after.via_places()[0]), (2_000, [2.0, 98.0]));
    assert_eq!(
        sentences(&outcome.left_out),
        ["7400 places are left for the next time, because 2000 vias at once are the most"]
    );
    let dense = "the board has more than 150,000 holes per square metre now, which costs extra at JLCPCB";
    assert_eq!(sentences(&outcome.to_check), [dense]);
}
