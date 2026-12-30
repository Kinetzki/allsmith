//! T-BTOOL-06: vias along both sides of tracks.

use allsmith_board_tools::BoardTool;
use allsmith_copper_geometry::testing::{long, mm, rectangle, round, surface_pad};
use allsmith_electronics_model::Side;
use allsmith_electronics_state::BoardItem;

use crate::bench::{Bench, dumbbell, pin, sentences};

/// 60 x 60 mm with ground on both sides, and a pin of it in a corner.
fn grounded() -> Bench {
    let mut bench = Bench::new();
    bench.scene.edge(&rectangle([0.0, 0.0], [60.0, 60.0]), &[]);
    bench.scene.area_of("GND", &["F.Cu", "B.Cu"], &rectangle([1.0, 1.0], [59.0, 59.0]));
    bench.scene.pad_of("GND", pin(1.6), [5.0, 5.0], Side::Front);
    bench
}

fn line(tracks: &[BoardItem], spacing: Option<f64>) -> BoardTool {
    let tracks = tracks.iter().map(ToString::to_string).collect();
    BoardTool::LineWithVias { net: "GND".into(), tracks, spacing: spacing.map(long) }
}

fn away([x, y]: [f64; 2], [from, to]: [[f64; 2]; 2]) -> f64 {
    let way = [to[0] - from[0], to[1] - from[1]];
    let part = ((x - from[0]) * way[0] + (y - from[1]) * way[1]) / (way[0] * way[0] + way[1] * way[1]);
    let part = part.clamp(0.0, 1.0);
    (x - from[0] - part * way[0]).hypot(y - from[1] - part * way[1])
}

#[test]
fn t_btool_06_on_both_sides_as_close_as_the_rules_allow() {
    let mut bench = grounded();
    let track = bench.scene.track("F.Cu", [20.0, 30.0], [40.0, 30.0]);
    let before = bench.settled();
    let (after, outcome) = before.used(&line(&[track], None));
    // Half of the track, 0.2 mm of distance and half of the via.
    let row = |y: f64| (0..=10).map(move |step| [20.0 + 2.0 * f64::from(step), y]);
    assert_eq!(after.via_places(), row(30.6).chain(row(29.4)).collect::<Vec<_>>());
    assert_eq!(outcome.summary, ["22 vias of GND were added"]);
    assert_eq!(sentences(&outcome.left_out), Vec::<String>::new());
    assert_eq!(after.broken_rules(), before.broken_rules());
    let again = after.work_out(&line(&[track], None)).unwrap();
    assert_eq!((again.edits, again.left_out), Default::default());
}

#[test]
fn t_btool_06_around_a_bend() {
    let corners = [[15.0, 20.0], [35.0, 20.0], [45.0, 30.0], [45.0, 50.0]];
    let mut bench = grounded();
    // Not in the order of the way, and one of them the other way round.
    let tracks = [[2, 3], [1, 0], [1, 2]].map(|[from, to]| bench.scene.track("F.Cu", corners[from], corners[to]));
    let before = bench.settled();
    let (after, _) = before.used(&line(&tracks, None));
    assert_eq!(after.broken_rules(), before.broken_rules());
    let pieces = [[0, 1], [1, 2], [2, 3]].map(|[from, to]| [corners[from], corners[to]]);
    let places = after.via_places();
    let is_left = |[x, y]: &[f64; 2]| {
        let [from, to] = *pieces.iter().min_by(|a, b| away([*x, *y], **a).total_cmp(&away([*x, *y], **b))).unwrap();
        (to[0] - from[0]) * (y - from[1]) > (to[1] - from[1]) * (x - from[0])
    };
    let (left, right): (Vec<_>, Vec<_>) = places.iter().copied().partition(is_left);
    for side in [left, right] {
        assert!(side.len() >= 25, "{side:?}");
        for [x, y] in &side {
            let gap = pieces.iter().map(|piece| away([*x, *y], *piece)).fold(f64::INFINITY, f64::min);
            assert!((gap - 0.6).abs() < 1e-5, "{gap} mm at {x}, {y}");
            let mut others: Vec<_> = side.iter().map(|[ox, oy]| (ox - x).hypot(oy - y)).collect();
            others.sort_by(f64::total_cmp);
            assert!(others[1] > 1.999 && others[1] < 2.2, "{} mm to the next one at {x}, {y}", others[1]);
        }
    }
}

#[test]
fn t_btool_06_where_something_is_in_the_way() {
    let mut bench = grounded();
    let track = bench.scene.track("F.Cu", [20.0, 30.0], [50.0, 30.0]);
    bench.scene.pad(surface_pad(round(2.0)), [30.0, 31.5], Side::Back);
    bench.scene.track("B.Cu", [40.0, 30.9], [44.0, 30.9]);
    let before = bench.settled();
    let (after, outcome) = before.used(&line(&[track], None));
    assert_eq!(after.broken_rules(), before.broken_rules());
    // Behind the pad the next one stands a little further on. Beside the longer track there is no room for two.
    let above: Vec<_> = after.via_places().into_iter().filter(|[_, y]| *y > 30.0).map(|[x, _]| x).collect();
    assert_eq!(above, [20.0, 22.0, 24.0, 26.0, 28.0, 31.2, 33.2, 35.2, 37.2, 39.2, 44.6, 46.6, 48.6]);
    assert_eq!(sentences(&outcome.left_out), ["1 place is too close to copper of another net"]);
}

#[test]
fn t_btool_06_nothing_is_cut_off_from_other_areas() {
    let mut bench = grounded();
    let track = bench.scene.track("F.Cu", [20.0, 30.0], [40.0, 30.0]);
    // The upper row runs along the middle of the way.
    let plane = dumbbell([[2.0, 10.0], [25.2, 50.0]], [30.0, 31.2], [[34.8, 10.0], [58.0, 50.0]]);
    bench.power_plane(&plane, [[10.0, 20.0], [50.0, 20.0]]);
    let before = bench.settled();
    assert!(before.state.open_connections.is_empty());
    let (after, outcome) = before.used(&line(&[track], None));
    assert_eq!(after.broken_rules(), before.broken_rules());
    let above: Vec<_> = after.via_places().into_iter().filter(|[_, y]| *y > 30.0).map(|[x, _]| x).collect();
    assert_eq!(above, [20.0, 22.0, 24.0, 36.0, 38.0, 40.0]);
    let free = "5 places are left free, because a via there would cut something off from a copper area";
    assert_eq!(sentences(&outcome.left_out), [free]);
}

#[test]
fn t_btool_06_vias_that_are_there_count_on_their_side() {
    let mut bench = grounded();
    let track = bench.scene.track("F.Cu", [20.0, 30.0], [24.0, 30.0]);
    bench.scene.via_of("GND", [22.0, 31.0], "F.Cu", "B.Cu");
    let (after, _) = bench.settled().used(&line(&[track], None));
    assert_eq!(
        after.via_places(),
        [[22.0, 31.0], [20.0, 30.6], [24.0, 30.6], [20.0, 29.4], [22.0, 29.4], [24.0, 29.4]]
    );
}

#[test]
fn t_btool_06_nothing_between_two_tracks_side_by_side() {
    let mut bench = grounded();
    let pair = [30.0, 30.5].map(|y| bench.scene.track("F.Cu", [20.0, y], [40.0, y]));
    let (after, outcome) = bench.settled().used(&line(&pair, Some(4.0)));
    let heights: Vec<_> = after.via_places().into_iter().map(|[_, y]| y).collect();
    assert_eq!(heights, [[31.1; 6], [29.4; 6]].concat());
    assert_eq!(sentences(&outcome.left_out), Vec::<String>::new());
}

#[test]
fn t_btool_06_where_the_net_has_no_copper() {
    let mut bench = Bench::new();
    bench.scene.area_of("GND", &["F.Cu", "B.Cu"], &rectangle([1.0, 1.0], [30.0, 59.0]));
    bench.scene.pad_of("GND", pin(1.6), [5.0, 5.0], Side::Front);
    let track = bench.scene.track("F.Cu", [20.0, 30.0], [36.0, 30.0]);
    let (after, outcome) = bench.settled().used(&line(&[track], None));
    assert!(after.via_places().iter().all(|[x, _]| *x < 30.2));
    assert_eq!(sentences(&outcome.left_out), ["6 places have no copper of GND on two layers"]);
}

#[test]
fn t_btool_06_tracks_that_cannot_be_lined() {
    let mut bench = grounded();
    let own = bench.scene.track_of("GND", "F.Cu", mm(20.0, 30.0), mm(40.0, 30.0));
    let settled = bench.settled();
    let refused = |tracks: Vec<String>| {
        let tool = BoardTool::LineWithVias { net: "GND".into(), tracks, spacing: None };
        settled.work_out(&tool).unwrap_err().to_string()
    };
    assert_eq!(refused(vec![own.to_string()]), "tracks belong to GND themselves");
    assert_eq!(refused(Vec::new()), "tracks must name at least one");
    assert_eq!(refused(vec!["R1".into()]), "R1 is not on this board");
}
