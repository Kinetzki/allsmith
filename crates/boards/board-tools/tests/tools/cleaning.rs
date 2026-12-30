//! T-BTOOL-07: what a net does not need goes away, and everything that was joined stays joined.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_board_checker::check_new;
use allsmith_board_tools::BoardTool;
use allsmith_copper_geometry::testing::{long, mm, rectangle, round, surface_pad};
use allsmith_electronics_model::Side;
use allsmith_electronics_state::{BoardItem, BoardRule};

use crate::bench::{Bench, Settled, pin, sentences};

const ALL: BoardTool = BoardTool::CleanUp { nets: Vec::new() };

/// 100 x 100 mm with pads of 1 mm in these places on the front.
fn with_pads(places: &[[f64; 2]]) -> Bench {
    let mut bench = Bench::new();
    for at in places {
        bench.scene.pad(surface_pad(round(1.0)), *at, Side::Front);
    }
    bench
}

/// Through several corners on the front.
fn way(bench: &mut Bench, corners: &[[f64; 2]]) -> Vec<BoardItem> {
    corners.windows(2).map(|ends| bench.scene.track("F.Cu", ends[0], ends[1])).collect()
}

/// Cleaned up, with what was said about it. A second time there is nothing to do.
fn cleaned(bench: &Bench) -> (Settled, Vec<String>, Vec<String>) {
    let before = bench.settled();
    let (after, outcome) = before.used(&ALL);
    assert_eq!(joined(&after), joined(&before));
    let again = after.work_out(&ALL).unwrap();
    assert_eq!((again.edits, again.done), Default::default());
    assert_eq!(again.summary, ["There was nothing to clean up"]);
    (after, outcome.summary, sentences(&outcome.left_out))
}

/// The pads of every net that are joined.
fn joined(board: &Settled) -> BTreeSet<BTreeSet<BoardItem>> {
    let shapes = board.copper.shapes();
    let groups = board.copper.nets().flat_map(|net| board.copper.groups(net));
    let pads = groups.map(|group| {
        let items = group.shapes.iter().map(|shape| shapes[*shape].item);
        items.filter(|item| matches!(item, BoardItem::Pad { .. })).collect::<BTreeSet<_>>()
    });
    pads.filter(|pads| !pads.is_empty()).collect()
}

/// In millimetres, each with its smaller end first.
fn lines(board: &Settled) -> Vec<[[f64; 2]; 2]> {
    let line = |ends: [allsmith_electronics_model::Point; 2]| {
        let [a, b] = ends.map(|end| end.mm());
        if a <= b { [a, b] } else { [b, a] }
    };
    board.tracks().iter().map(|track| line([track.from, track.to])).collect()
}

const fn none() -> Vec<String> {
    Vec::new()
}

#[test]
fn t_btool_07_doubled_pieces_and_loose_ends_go_away() {
    let mut bench = with_pads(&[[10.0, 10.0], [50.0, 10.0]]);
    way(&mut bench, &[[10.0, 10.0], [30.0, 10.0], [50.0, 10.0]]);
    // The same again, a piece of it, and a way of three pieces to nowhere.
    way(&mut bench, &[[30.0, 10.0], [10.0, 10.0]]);
    way(&mut bench, &[[35.0, 10.0], [45.0, 10.0]]);
    way(&mut bench, &[[30.0, 10.0], [30.0, 20.0], [35.0, 25.0], [60.0, 25.0]]);
    let (after, done, left_out) = cleaned(&bench);
    assert_eq!(lines(&after), [[[10.0, 10.0], [50.0, 10.0]]]);
    assert_eq!(
        done,
        ["2 doubled tracks were removed", "3 tracks that led nowhere were removed", "2 tracks in one line became 1"]
    );
    assert_eq!(left_out, none());
    assert_eq!(after.broken_rules(), []);
}

#[test]
fn t_btool_07_useless_vias_go_away_with_the_tracks_to_them() {
    let mut bench = with_pads(&[[10.0, 10.0]]);
    way(&mut bench, &[[10.0, 10.0], [20.0, 10.0]]);
    bench.scene.via([20.0, 10.0], "F.Cu", "B.Cu");
    // Twice in one place, and one in the hole of a pin.
    bench.scene.pad(pin(1.6), [40.0, 40.0], Side::Front);
    bench.scene.via([40.1, 40.0], "F.Cu", "B.Cu");
    bench.scene.pad(surface_pad(round(1.0)), [40.0, 50.0], Side::Back);
    bench.scene.track("F.Cu", [40.0, 40.0], [44.0, 40.0]);
    bench.scene.track("B.Cu", [44.0, 40.0], [40.0, 50.0]);
    let kept = bench.scene.via([44.0, 40.0], "F.Cu", "B.Cu");
    bench.scene.via([44.0, 40.0], "F.Cu", "B.Cu");
    let (after, done, left_out) = cleaned(&bench);
    assert_eq!(after.vias().iter().map(|via| BoardItem::Via(via.id)).collect::<Vec<_>>(), [kept]);
    assert_eq!(after.tracks().len(), 2);
    assert_eq!(
        done,
        [
            "2 doubled vias were removed",
            "1 track that led nowhere was removed",
            "1 via that joined nothing was removed"
        ]
    );
    assert_eq!(left_out, none());
}

#[test]
fn t_btool_07_a_track_that_goes_too_far_ends_where_it_is_needed() {
    let mut bench = with_pads(&[[10.0, 10.0], [50.0, 10.0], [30.0, 30.0]]);
    let [long_one] = way(&mut bench, &[[10.0, 10.0], [60.0, 10.0]])[..] else { panic!("one track") };
    way(&mut bench, &[[30.0, 30.0], [30.0, 5.0]]);
    let (after, done, _) = cleaned(&bench);
    assert_eq!(lines(&after), [[[10.0, 10.0], [50.0, 10.0]], [[30.0, 10.0], [30.0, 30.0]]]);
    assert_eq!(BoardItem::Track(after.tracks()[0].id), long_one);
    assert_eq!(done, ["2 tracks with a loose end were shortened"]);
}

#[test]
fn t_btool_07_a_track_ends_in_the_area_that_it_leaves() {
    let mut bench = Bench::new();
    bench.scene.area(&["F.Cu"], &rectangle([20.0, 10.0], [40.0, 30.0]));
    bench.scene.pad(surface_pad(round(1.0)), [10.0, 20.0], Side::Front);
    bench.scene.pad(surface_pad(round(1.0)), [30.0, 25.0], Side::Front);
    way(&mut bench, &[[10.0, 20.0], [60.0, 20.0]]);
    let (after, done, _) = cleaned(&bench);
    assert_eq!(lines(&after), [[[10.0, 20.0], [30.0, 20.0]]]);
    assert_eq!(done, ["1 track with a loose end was shortened"]);
}

#[test]
fn t_btool_07_a_track_ends_at_the_corner_of_an_area_that_it_only_brushes() {
    let mut bench = Bench::new();
    bench.scene.area(&["F.Cu"], &rectangle([20.0, 10.0], [40.0, 30.0]));
    bench.scene.pad(surface_pad(round(1.0)), [30.0, 25.0], Side::Front);
    bench.scene.pad(surface_pad(round(1.0)), [50.0, 20.0], Side::Front);
    way(&mut bench, &[[50.0, 20.0], [30.0, 40.0]]);
    let (after, done, left_out) = cleaned(&bench);
    let [[[x, y], from]] = lines(&after)[..] else { panic!("one track") };
    assert_eq!(from, [50.0, 20.0]);
    // The fill rounds its corner off a little.
    assert!((x - 40.0).hypot(y - 30.0) < 0.1, "{x}, {y}");
    assert_eq!((done, left_out), (vec!["1 track with a loose end was shortened".to_owned()], none()));
    assert_eq!(after.broken_rules(), []);
}

#[test]
fn t_btool_07_loops_and_vias_between_areas_stay() {
    let mut bench = with_pads(&[[10.0, 10.0]]);
    way(&mut bench, &[[10.0, 10.0], [20.0, 10.0], [20.0, 20.0], [10.0, 20.0], [10.0, 10.0]]);
    bench.scene.area_of("GND", &["F.Cu", "B.Cu"], &rectangle([40.0, 40.0], [90.0, 90.0]));
    bench.scene.area_of("GND", &["F.Cu"], &rectangle([40.0, 5.0], [90.0, 30.0]));
    bench.scene.pad_of("GND", pin(1.6), [50.0, 50.0], Side::Front);
    bench.scene.pad_of("GND", pin(1.6), [50.0, 10.0], Side::Front);
    let kept = bench.scene.via_of("GND", [70.0, 70.0], "F.Cu", "B.Cu");
    bench.scene.via_of("GND", [70.0, 20.0], "F.Cu", "B.Cu");
    let (after, done, left_out) = cleaned(&bench);
    assert_eq!(after.tracks().len(), 4);
    assert_eq!(after.vias().iter().map(|via| BoardItem::Via(via.id)).collect::<Vec<_>>(), [kept]);
    assert_eq!((done, left_out), (vec!["1 via that joined nothing was removed".to_owned()], none()));
}

#[test]
fn t_btool_07_pieces_in_one_line_become_one_up_to_what_ends_there() {
    let pads = [[10.0, 10.0], [90.0, 10.0], [50.0, 30.0], [10.0, 50.0], [40.0, 80.0]];
    let mut bench = with_pads(&pads);
    let first = way(&mut bench, &[10.0, 14.0, 21.0, 30.0, 50.0, 57.0, 66.0, 90.0].map(|x| [x, 10.0]))[0];
    way(&mut bench, &[[50.0, 10.0], [50.0, 30.0]]);
    // Other pieces overlap, run at an angle, or have another width.
    way(&mut bench, &[[10.0, 50.0], [27.0, 67.0]]);
    way(&mut bench, &[[40.0, 80.0], [20.0, 60.0]]);
    let (after, done, _) = cleaned(&bench);
    assert_eq!(
        lines(&after),
        [
            [[10.0, 10.0], [50.0, 10.0]],
            [[50.0, 10.0], [90.0, 10.0]],
            [[50.0, 10.0], [50.0, 30.0]],
            [[10.0, 50.0], [40.0, 80.0]]
        ]
    );
    assert_eq!(BoardItem::Track(after.tracks()[0].id), first);
    assert_eq!(done, ["9 tracks in one line became 3"]);

    let mut bench = with_pads(&[[10.0, 10.0], [50.0, 10.0]]);
    way(&mut bench, &[[10.0, 10.0], [30.0, 10.0], [50.0, 10.0]]);
    Arc::make_mut(&mut bench.scene.board.tracks[0]).width = long(0.3);
    assert_eq!(cleaned(&bench).0.tracks().len(), 2);
}

#[test]
fn t_btool_07_a_piece_that_holds_others_together_stays() {
    let mut bench = Bench::new();
    // The track and the via reach both others, which do not touch each other.
    bench.scene.pad(surface_pad(round(1.0)), [10.0, 10.0], Side::Front);
    bench.scene.pad(surface_pad(round(1.0)), [10.0, 11.1], Side::Front);
    let [bridge] = way(&mut bench, &[[10.0, 10.55], [10.05, 10.55]])[..] else { panic!("one track") };
    bench.scene.pad(surface_pad(round(1.0)), [30.0, 10.0], Side::Front);
    bench.scene.pad(surface_pad(round(1.0)), [40.0, 10.0], Side::Front);
    way(&mut bench, &[[30.0, 10.0], [34.8, 10.0]]);
    way(&mut bench, &[[40.0, 10.0], [35.2, 10.0]]);
    let via = bench.scene.via([35.0, 10.0], "F.Cu", "B.Cu");
    let (after, done, left_out) = cleaned(&bench);
    assert_eq!((after.tracks().len(), after.vias().len()), (3, 1));
    assert_eq!(done, ["There was nothing to clean up"]);
    let _ = (bridge, via);
    assert_eq!(left_out, ["1 via joins no two layers, but holds tracks together"]);
}

#[test]
fn t_btool_07_only_the_nets_that_were_named() {
    let mut bench = with_pads(&[[10.0, 10.0]]);
    way(&mut bench, &[[10.0, 10.0], [30.0, 10.0]]);
    bench.scene.track_of("GND", "F.Cu", mm(10.0, 20.0), mm(30.0, 20.0));
    let settled = bench.settled();
    let (after, _) = settled.used(&BoardTool::CleanUp { nets: vec!["GND".into()] });
    assert_eq!(lines(&after), [[[10.0, 10.0], [30.0, 10.0]]]);
    let refused = settled.work_out(&BoardTool::CleanUp { nets: vec!["GND".into(), "VDD".into()] });
    assert_eq!(refused.unwrap_err().to_string(), "VDD is not on this board");
}

#[test]
fn t_btool_07_copper_without_a_net_is_only_named() {
    let mut bench = Bench::new();
    let tracks = way(&mut bench, &[[10.0, 10.0], [30.0, 10.0], [30.0, 20.0]]);
    for track in &mut bench.scene.board.tracks {
        Arc::make_mut(track).net = None;
    }
    let outcome = bench.settled().work_out(&ALL).unwrap();
    assert_eq!(
        (outcome.edits, sentences(&outcome.left_out)),
        (Vec::new(), vec!["2 pieces of copper without a net lead nowhere".to_owned()])
    );
    assert_eq!(outcome.left_out[0].items, tracks.iter().map(ToString::to_string).collect::<Vec<_>>());
}

#[test]
fn t_btool_07_a_track_that_breaks_a_rule_stays_as_it_is() {
    let mut bench = with_pads(&[[10.0, 10.0], [50.0, 10.0]]);
    way(&mut bench, &[[10.0, 10.0], [30.0, 10.0], [50.0, 10.0]]);
    bench.scene.pad_of("VCC", surface_pad(round(1.0)), [20.0, 10.65], Side::Front);
    let (after, done, left_out) = cleaned(&bench);
    assert_eq!(after.tracks().len(), 2);
    assert_eq!(done, ["There was nothing to clean up"]);
    assert_eq!(left_out, ["2 tracks break a rule of the board, so they were not changed"]);
}

/// Numbers that look random and are the same every time.
struct Dice(u64);

impl Dice {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) % limit
    }

    fn place(&mut self) -> [f64; 2] {
        [0, 1].map(|_| 10.0 + 2.0 * self.below(8) as f64)
    }
}

#[test]
fn t_btool_07_on_boards_of_every_kind_nothing_comes_apart() {
    let mut loose_ends = Vec::new();
    for seed in 0..300 {
        let mut dice = Dice(seed);
        let mut bench = Bench::new();
        for _ in 0..4 {
            bench.scene.pad(surface_pad(round(1.0)), dice.place(), Side::Front);
        }
        bench.scene.pad(pin(1.6), dice.place(), Side::Front);
        if dice.below(2) == 0 {
            bench.scene.area(&["B.Cu"], &rectangle([9.0, 9.0], [17.0, 25.0]));
        }
        for _ in 0..24 {
            let (from, way) = (dice.place(), [dice.below(5), dice.below(5)].map(|step| 2.0 * step as f64 - 4.0));
            let layer = ["F.Cu", "B.Cu"][dice.below(3) as usize % 2];
            bench.scene.track(layer, from, [from[0] + way[0], from[1] + way[1]]);
            let width = long([0.2, 0.2, 0.4][dice.below(3) as usize]);
            Arc::make_mut(bench.scene.board.tracks.last_mut().unwrap()).width = width;
        }
        for _ in 0..4 {
            bench.scene.via(dice.place(), "F.Cu", "B.Cu");
        }
        let (after, _, left_out) = cleaned(&bench);
        let laid = check_new(&after.state, &after.copper, after.tracks(), &[]);
        assert_eq!(laid, [], "seed {seed}");
        let loose = after.problems().iter().filter(|problem| problem.rule == BoardRule::TrackDangling);
        loose_ends.extend(loose.map(|problem| {
            let layers = after.tracks().iter().map(|track| track.layer);
            let tracks: Vec<_> = layers.zip(lines(&after)).collect();
            format!("seed {seed}: at {:?} among {tracks:?}, {left_out:?}", problem.at.mm())
        }));
    }
    assert!(loose_ends.is_empty(), "{}", loose_ends.join("\n"));
}
