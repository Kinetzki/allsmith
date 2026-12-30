//! T-BTOOL-01: components with one line in common.

use allsmith_board_tools::{AlignTo, BoardTool};
use allsmith_electronics_model::{Angle, Bounds, Side};

use crate::bench::{Bench, component_of, found, names, room, sentences};

const ALL: [&str; 6] = ["R1", "R2", "C1", "U1", "J1", "D1"];

fn align(to: AlignTo) -> BoardTool {
    BoardTool::Align { components: names(&ALL), to }
}

/// Of all sizes. The origin of J1 is its first pin.
fn six() -> Bench {
    let mut bench = Bench::new();
    bench.component("R1", [3.0, 1.5], [20.0, 20.0]);
    bench.component("R2", [3.0, 1.5], [31.0, 27.0]);
    bench.component("C1", [2.0, 1.0], [12.0, 44.0]);
    bench.component("U1", [9.0, 7.0], [40.0, 35.0]);
    bench.with_courtyard("J1", [-1.5, -1.5], [11.5, 1.5], [25.0, 60.0]);
    bench.component("D1", [1.0, 2.0], [50.0, 51.0]);
    bench
}

/// Which edge of a courtyard is to lie on the line, and where that is at first, in micrometres.
type Edge = (AlignTo, fn(&Bounds) -> i64, i64);

const EDGES: [Edge; 4] = [
    (AlignTo::Left, |room| room.min.x, 11_000),
    (AlignTo::Right, |room| room.max.x, 50_500),
    (AlignTo::Bottom, |room| room.min.y, 19_250),
    (AlignTo::Top, |room| room.max.y, 61_500),
];

#[test]
fn t_btool_01_courtyards_touch_the_line_of_the_outermost_one() {
    let bench = six();
    let before = bench.state();
    for (to, edge, line) in EDGES {
        let (after, outcome) = bench.used(&align(to));
        for reference in ALL {
            assert_eq!(edge(&room(&after, reference)), line * 1_000, "{to:?} {reference}");
            let [old, new] = [&before, &after].map(|state| found(state, reference).at);
            let is_straight =
                if matches!(to, AlignTo::Left | AlignTo::Right) { old.y == new.y } else { old.x == new.x };
            assert!(is_straight, "{to:?} {reference}");
        }
        assert_eq!(outcome.done.len(), 5, "the outermost one stays: {to:?}");
        assert!(outcome.left_out.is_empty() && outcome.not_judged.is_empty(), "{outcome:?}");
    }
}

#[test]
fn t_btool_01_middles_come_half_way_between_the_outermost_ones() {
    // Of J1 it is the middle of the courtyard and not the first pin.
    for (to, line) in [(AlignTo::Column, (12_000 + 50_000) / 2), (AlignTo::Row, (20_000 + 60_000) / 2)] {
        let (after, _) = six().used(&align(to));
        for reference in ALL {
            let middle = room(&after, reference).center();
            let place = if to == AlignTo::Column { middle.x } else { middle.y };
            assert_eq!(place, line * 1_000, "{to:?} {reference}");
        }
    }
}

#[test]
fn t_btool_01_turned_ones_and_those_on_the_back_touch_it_as_well() {
    let mut bench = Bench::new();
    bench.component("R1", [4.0, 2.0], [20.0, 20.0]);
    bench.with_courtyard("J1", [-1.0, -1.0], [9.0, 1.0], [30.0, 30.0]).angle = Angle::from_degrees(45);
    let back = bench.with_courtyard("U1", [-2.0, -1.0], [6.0, 3.0], [50.0, 40.0]);
    (back.side, back.angle) = (Side::Back, Angle::from_degrees(30));
    for (to, edge, _) in EDGES {
        let (after, outcome) = bench.used(&BoardTool::Align { components: names(&["R1", "J1", "U1"]), to });
        let edges = ["R1", "J1", "U1"].map(|reference| edge(&room(&after, reference)));
        assert!(edges.iter().all(|place| (place - edges[0]).abs() <= 1), "{to:?}: {edges:?}");
        assert!(!outcome.edits.is_empty());
        let turned = ["J1", "U1"].map(|reference| found(&after, reference).angle.degrees());
        assert_eq!(turned, [45.0, 30.0]);
    }
}

#[test]
fn t_btool_01_a_locked_one_gives_the_line() {
    let mut bench = Bench::new();
    bench.component("R1", [3.0, 1.5], [10.0, 10.0]);
    bench.component("R2", [3.0, 1.5], [20.0, 20.0]).is_locked = true;
    bench.component("R3", [5.0, 1.5], [30.0, 30.0]);
    for (to, line) in [(AlignTo::Left, 18_500), (AlignTo::Right, 21_500), (AlignTo::Column, 20_000)] {
        let (after, outcome) = bench.used(&BoardTool::Align { components: names(&["R1", "R2", "R3"]), to });
        let rooms = ["R1", "R2", "R3"].map(|reference| room(&after, reference));
        let places = rooms.map(|room| match to {
            AlignTo::Left => room.min.x,
            AlignTo::Right => room.max.x,
            _ => room.center().x,
        });
        assert_eq!(places, [line * 1_000; 3], "{to:?}");
        assert_eq!(sentences(&outcome.left_out), ["R2 is locked and stays where it is"]);
    }
}

#[test]
fn t_btool_01_two_are_enough_and_one_is_not() {
    let bench = six();
    let (after, outcome) = bench.used(&BoardTool::Align { components: names(&["R1", "R2"]), to: AlignTo::Top });
    assert_eq!(room(&after, "R1").max.y, room(&after, "R2").max.y);
    let id = component_of(&after, "R1");
    let [allsmith_electronics_model::BoardEdit::Place { placement }] = &outcome.edits[..] else {
        panic!("{outcome:?}")
    };
    assert_eq!(placement.component, id);

    // The same one twice is still one.
    let one = BoardTool::Align { components: names(&["R1", "r1"]), to: AlignTo::Top };
    let refused = bench.work_out(&one).unwrap_err();
    assert_eq!(refused.to_string(), "this needs at least 2 components, and there is one");
}
