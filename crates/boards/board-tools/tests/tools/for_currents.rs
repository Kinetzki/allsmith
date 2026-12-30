//! T-BTOOL-09: tracks get as wide as the current of their net asks for.

use allsmith_board_tools::BoardTool;
use allsmith_copper_geometry::testing::{long, mm, round, surface_pad};
use allsmith_electronics_model::Side;
use allsmith_electronics_state::BoardRule;

use crate::bench::{Bench, Settled, sentences};

fn widen(nets: &[&str]) -> BoardTool {
    BoardTool::Widen { nets: nets.iter().map(|net| (*net).into()).collect(), width: None }
}

/// All nets carry this much, and copper may get 20 K warmer.
fn bench(current: f64) -> Bench {
    let mut bench = Bench::new();
    let rules = &mut bench.scene.board.rules;
    (rules.default.current, rules.warmer_by) = (Some(current.try_into().unwrap()), 20);
    bench
}

fn widths(board: &Settled) -> Vec<f64> {
    board.tracks().iter().map(|track| track.width.mm()).collect()
}

fn is_too_narrow(board: &Settled) -> bool {
    board.broken_rules().contains(&BoardRule::TrackCurrent)
}

#[test]
fn t_btool_09_as_wide_as_the_check_asks_for() {
    let mut bench = bench(5.0);
    bench.scene.board.copper_layers = 4;
    for (layer, y) in [("F.Cu", 10.0), ("In1.Cu", 20.0), ("B.Cu", 30.0)] {
        bench.scene.track(layer, [10.0, y], [40.0, y]);
    }
    let before = bench.settled();
    assert!(is_too_narrow(&before));
    let (after, outcome) = before.used(&widen(&["SDA"]));
    // The copper within the board is half as thick.
    assert_eq!(widths(&after), [2.5, 4.56, 2.5]);
    assert!(!is_too_narrow(&after));
    assert_eq!(outcome.summary, ["3 tracks are wide enough for the current now"]);
    assert_eq!((outcome.left_out, outcome.not_judged), Default::default());
    let again = after.work_out(&widen(&["SDA"])).unwrap();
    let nothing = vec!["All of the tracks are wide enough for the current already".to_owned()];
    assert_eq!((again.edits, again.summary), (Vec::new(), nothing));
}

#[test]
fn t_btool_09_as_far_as_there_is_room() {
    let mut bench = bench(5.0);
    bench.scene.track("F.Cu", [30.0, 10.0], [30.0, 40.0]);
    bench.scene.pad_of("VCC", surface_pad(round(1.0)), [28.47, 25.0], Side::Front);
    bench.scene.track("F.Cu", [60.0, 10.0], [60.0, 40.0]);
    let (after, outcome) = bench.settled().used(&widen(&["SDA"]));
    let [narrow, wide] = widths(&after)[..] else { panic!("there are two") };
    assert!((1.6..=1.66).contains(&narrow) && wide == 2.5, "{narrow} and {wide} mm");
    let summary = [
        "1 track is wide enough for the current now",
        "1 track is wider than before, but not wide enough for the current",
    ];
    assert_eq!(outcome.summary, summary);
    let reason = format!("1 track is {narrow} mm wide, because more would come too close to copper of another net");
    assert_eq!(sentences(&outcome.left_out), [reason]);
    assert!(is_too_narrow(&after));
}

#[test]
fn t_btool_09_what_nobody_can_judge_stays_as_it_is() {
    let mut bench = bench(25.0);
    let much = bench.scene.track("F.Cu", [10.0, 10.0], [40.0, 10.0]);
    bench.scene.class(0.2, &["SCL"]);
    bench.scene.board.rules.classes[0].class.current = None;
    let nobody_knows = bench.scene.track_of("SCL", "F.Cu", mm(10.0, 20.0), mm(40.0, 20.0));
    let outcome = bench.settled().work_out(&widen(&["SDA", "SCL"])).unwrap();
    let not_judged = ["SDA carries 25 A, and IPC-2152 and IPC-2221 end at 20 A", "SCL has no current in its net class"];
    assert_eq!(sentences(&outcome.not_judged), not_judged);
    let items: Vec<_> = outcome.not_judged.iter().flat_map(|remark| remark.items.clone()).collect();
    assert_eq!(items, [much, nobody_knows].map(|item| item.to_string()));
    assert_eq!((outcome.edits, outcome.left_out), Default::default());
    assert_eq!(outcome.summary, ["No track is wider than before"]);
}

#[test]
fn t_btool_09_where_the_tables_end_only_a_copper_area_helps() {
    let mut bench = bench(15.0);
    let narrow = bench.scene.track("F.Cu", [10.0, 20.0], [40.0, 20.0]);
    bench.scene.track("F.Cu", [10.0, 60.0], [40.0, 60.0]);
    std::sync::Arc::make_mut(bench.scene.board.tracks.last_mut().unwrap()).width = long(10.0);
    let outcome = bench.settled().work_out(&widen(&["SDA"])).unwrap();
    assert_eq!(sentences(&outcome.left_out), ["1 track needs more than 10 mm, so lay a copper area there instead"]);
    assert_eq!(outcome.left_out[0].items, [narrow.to_string()]);
    assert_eq!((outcome.edits, outcome.summary), (Vec::new(), vec!["No track is wider than before".to_owned()]));
}
