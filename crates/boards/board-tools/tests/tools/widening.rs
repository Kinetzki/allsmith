//! T-BTOOL-08: tracks get as wide as the rules allow.

use std::sync::Arc;

use allsmith_board_tools::BoardTool;
use allsmith_copper_geometry::testing::{long, mm, rectangle, round, surface_pad};
use allsmith_electronics_model::{AreaJoin, AreaKind, BoardEdit, Side, Track};
use allsmith_electronics_state::BoardRule;

use crate::bench::{Bench, Settled, sentences};

fn widen(nets: &[&str], width: f64) -> BoardTool {
    BoardTool::Widen { nets: nets.iter().map(|net| (*net).into()).collect(), width: Some(long(width)) }
}

/// In the order in which they were drawn.
fn widths(board: &Settled) -> Vec<f64> {
    board.tracks().iter().map(|track| track.width.mm()).collect()
}

#[test]
fn t_btool_08_as_wide_as_there_is_room() {
    let mut bench = Bench::new();
    bench.scene.track("F.Cu", [10.0, 10.0], [30.0, 10.0]);
    // From here to the middle of this one there are 1.03 mm, and 0.2 mm have to stay free.
    let between = bench.scene.track("F.Cu", [30.0, 10.0], [30.0, 40.0]);
    bench.scene.pad_of("VCC", surface_pad(round(1.0)), [28.47, 25.0], Side::Front);
    bench.scene.pad_of("VCC", surface_pad(round(1.0)), [32.0, 25.0], Side::Front);
    let edge = bench.scene.track("F.Cu", [10.0, 0.9], [40.0, 0.9]);
    let beside_via = bench.scene.track("B.Cu", [50.0, 50.0], [70.0, 50.0]);
    bench.scene.via_of("VCC", [60.0, 50.7], "F.Cu", "B.Cu");
    bench.scene.track("F.Cu", [80.0, 10.0], [80.0, 40.0]);
    Arc::make_mut(bench.scene.board.tracks.last_mut().unwrap()).width = long(2.5);
    bench.scene.track_of("SCL", "F.Cu", mm(60.0, 80.0), mm(80.0, 80.0));

    let before = bench.settled();
    let (after, outcome) = before.used(&widen(&["SDA"], 2.0));
    assert_eq!(widths(&after), [2.0, 1.65, 0.8, 0.4, 2.5, 0.2]);
    assert_eq!(after.broken_rules(), before.broken_rules());
    assert_eq!(outcome.summary, ["1 track is 2 mm wide now", "3 tracks are wider than before, but less than 2 mm"]);
    assert_eq!(
        sentences(&outcome.left_out),
        [
            "1 track is 0.4 mm wide, because more would come too close to copper of another net",
            "1 track is 0.8 mm wide, because more would come too close to the edge of the board",
            "1 track is 1.65 mm wide, because more would come too close to copper of another net",
        ]
    );
    let named: Vec<_> = outcome.left_out.iter().flat_map(|remark| &remark.items).cloned().collect();
    assert_eq!(named, [beside_via, edge, between].map(|item| item.to_string()));
    let again = after.work_out(&widen(&["SDA"], 2.0)).unwrap();
    assert_eq!((again.edits, again.summary), (Vec::new(), vec!["No track can be wider than it is".to_owned()]));
}

#[test]
fn t_btool_08_the_first_net_gets_the_room() {
    let bench = || {
        let mut bench = Bench::new();
        bench.scene.track("F.Cu", [10.0, 10.0], [30.0, 10.0]);
        bench.scene.track_of("SCL", "F.Cu", mm(10.0, 11.0), mm(30.0, 11.0));
        bench.settled()
    };
    let (after, _) = bench().used(&widen(&["SDA", "SCL", "SDA"], 1.2));
    assert_eq!(widths(&after), [1.2, 0.4]);
    let (after, _) = bench().used(&widen(&["SCL", "SDA"], 1.2));
    assert_eq!(widths(&after), [0.4, 1.2]);
    let (after, _) = bench().used(&widen(&["SCL", "SDA"], 5.0));
    assert_eq!(widths(&after), [0.2, 1.4]);
}

/// Tracks around three sides of a pad and of a via, which ground reaches through the fourth.
#[test]
fn t_btool_08_nothing_is_cut_off_from_an_area() {
    let mut bench = Bench::new();
    let ground = bench.scene.area_of("GND", &["F.Cu", "B.Cu"], &rectangle([1.0, 1.0], [99.0, 99.0]));
    let AreaKind::Copper { fill, .. } = &mut ground.kind else { panic!("it is a copper area") };
    fill.pads = AreaJoin::Solid;
    for (net, y) in [("SDA", 30.0), ("SCL", 60.0)] {
        let corners = [mm(30.0, y - 2.0), mm(43.0, y - 2.0), mm(43.0, y + 2.0), mm(30.0, y + 2.0)];
        for ends in corners.windows(2) {
            bench.scene.track_of(net, "F.Cu", ends[0], ends[1]);
        }
    }
    bench.scene.pad_of("GND", surface_pad(round(0.6)), [40.0, 30.0], Side::Front);
    bench.scene.via_of("GND", [40.0, 60.0], "F.Cu", "B.Cu");
    bench.scene.pad_of("GND", surface_pad(round(1.0)), [80.0, 80.0], Side::Front);
    bench.scene.via_of("GND", [80.0, 85.0], "F.Cu", "B.Cu");

    let before = bench.settled();
    let laid = |tracks: Vec<Track>| before.after(&[BoardEdit::Lay { tracks, vias: Vec::new() }]).broken_rules();
    let wide = before.tracks().iter().map(|track| Track { width: long(3.0), ..Track::clone(track) });
    let at_once = laid(wide.collect());
    for rule in [BoardRule::UnconnectedItems, BoardRule::ViaDangling] {
        assert!(at_once.contains(&rule) && !before.broken_rules().contains(&rule), "{at_once:?}");
    }

    let (after, outcome) = before.used(&widen(&["SDA", "SCL"], 3.0));
    assert_eq!(after.broken_rules(), before.broken_rules());
    let narrower = || (0..6).filter(|index| widths(&after)[*index] < 3.0);
    let [around_pad, around_via] = [0..3, 3..6].map(|three| narrower().filter(|index| three.contains(index)).count());
    // Two tracks can share what is missing.
    assert!((1..=2).contains(&around_pad) && (1..=2).contains(&around_via), "{:?}", widths(&after));
    for index in narrower() {
        let mut wider: Vec<_> = after.tracks().iter().map(|track| Track::clone(track)).collect();
        assert!(wider[index].width > long(2.0), "{:?}", widths(&after));
        wider[index].width = wider[index].width + long(0.05);
        assert_ne!(laid(wider), before.broken_rules(), "it could have been wider: {:?}", widths(&after));
    }
    let reasons = sentences(&outcome.left_out);
    let is_told = |reason: &String| reason.ends_with("because more would cut something off from a copper area");
    assert!(reasons.iter().all(is_told), "{reasons:?}");
}

#[test]
fn t_btool_08_what_is_wide_enough_already_is_not_named() {
    let mut bench = Bench::new();
    bench.scene.track("F.Cu", [10.0, 10.0], [30.0, 10.0]);
    let outcome = bench.settled().work_out(&widen(&["SDA"], 0.15)).unwrap();
    assert_eq!((outcome.edits, outcome.done, outcome.left_out), Default::default());
    assert_eq!(outcome.summary, ["All of the tracks are 0.15 mm wide or wider already"]);
}

#[test]
fn t_btool_08_what_cannot_be_widened() {
    let mut bench = Bench::new();
    bench.scene.track("F.Cu", [10.0, 10.0], [30.0, 10.0]);
    bench.scene.pad_of("VCC", surface_pad(round(1.0)), [50.0, 50.0], Side::Front);
    let settled = bench.settled();
    let refused = |nets: &[&str], width: f64| settled.work_out(&widen(nets, width)).unwrap_err().to_string();
    assert_eq!(refused(&["SDA"], 0.05), "width has to be 0.1 to 100 mm");
    assert_eq!(refused(&["SDA"], 100.1), "width has to be 0.1 to 100 mm");
    assert_eq!(refused(&["SDA", "VDD"], 1.0), "VDD is not on this board");
    assert_eq!(refused(&["VCC"], 1.0), "nets must have tracks");
    assert_eq!(refused(&[], 1.0), "nets must have tracks");
}
