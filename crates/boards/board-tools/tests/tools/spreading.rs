//! T-BTOOL-01: components with equal gaps between them.

use allsmith_board_tools::{Along, BoardTool};
use allsmith_copper_geometry::testing::long;
use allsmith_electronics_model::Angle;
use allsmith_electronics_state::BoardState;

use crate::bench::{Bench, found, names, room, sentences};

const ALL: [&str; 6] = ["R1", "R2", "C1", "U1", "J1", "D1"];

/// From left to right they are C1, R1, J1, R2, U1 and D1, and from top to bottom J1, D1, C1, U1, R2 and R1.
fn six() -> Bench {
    let mut bench = Bench::new();
    bench.component("R1", [3.0, 1.5], [20.0, 20.0]);
    bench.component("R2", [3.0, 1.5], [35.0, 27.0]);
    bench.component("C1", [2.0, 1.0], [12.0, 44.0]);
    bench.component("U1", [9.0, 7.0], [47.0, 35.0]).angle = Angle::from_degrees(90);
    bench.with_courtyard("J1", [-1.5, -1.5], [6.5, 1.5], [24.0, 80.0]);
    bench.component("D1", [1.0, 2.0], [70.0, 71.0]);
    bench
}

fn spread(references: &[&str], along: Along, gap: Option<f64>) -> BoardTool {
    BoardTool::Spread { components: names(references), along, gap: gap.map(long) }
}

/// Between each two that follow each other, in nanometres.
fn gaps(state: &BoardState, along: Along, order: &[&str]) -> Vec<i64> {
    let rooms: Vec<_> = order.iter().map(|reference| room(state, reference)).collect();
    let gap = |pair: &[allsmith_electronics_model::Bounds]| match along {
        Along::X => pair[1].min.x - pair[0].max.x,
        Along::Y => pair[0].min.y - pair[1].max.y,
    };
    rooms.windows(2).map(gap).collect()
}

#[test]
fn t_btool_01_gaps_are_equal_between_the_two_outermost() {
    let bench = six();
    let before = bench.state();
    let orders = [(Along::X, ["C1", "R1", "J1", "R2", "U1", "D1"]), (Along::Y, ["J1", "D1", "C1", "U1", "R2", "R1"])];
    for (along, order) in orders {
        let (after, outcome) = bench.used(&spread(&ALL, along, None));
        let gaps = gaps(&after, along, &order);
        let (least, most) = (gaps.iter().min().unwrap(), gaps.iter().max().unwrap());
        assert!(*least > 0 && most - least <= 1, "{along:?}: {gaps:?}");
        for outermost in [order[0], order[5]] {
            assert_eq!(found(&before, outermost).at, found(&after, outermost).at);
        }
        for reference in ALL {
            let [old, new] = [&before, &after].map(|state| found(state, reference).at);
            let is_level = if along == Along::X { old.y == new.y } else { old.x == new.x };
            assert!(is_level, "{reference} only moves along: {along:?}");
        }
        assert!(outcome.to_check.is_empty(), "{outcome:?}");
    }
}

#[test]
fn t_btool_01_with_a_chosen_gap_the_first_one_stays() {
    let bench = six();
    let before = bench.state();
    let (after, _) = bench.used(&spread(&ALL, Along::X, Some(0.4)));
    assert_eq!(gaps(&after, Along::X, &["C1", "R1", "J1", "R2", "U1", "D1"]), [400_000; 5]);
    assert_eq!(found(&before, "C1").at, found(&after, "C1").at);
    let (after, _) = bench.used(&spread(&ALL, Along::Y, Some(0.0)));
    assert_eq!(gaps(&after, Along::Y, &["J1", "D1", "C1", "U1", "R2", "R1"]), [0; 5]);
    assert_eq!(found(&before, "J1").at, found(&after, "J1").at);
}

#[test]
fn t_btool_01_a_locked_one_parts_the_row() {
    let mut bench = Bench::new();
    for (reference, x) in [("R1", 10.0), ("R2", 12.0), ("R3", 40.0), ("R4", 41.0), ("R5", 90.0)] {
        bench.component(reference, [2.0, 1.0], [x, 50.0]).is_locked = reference == "R3";
    }
    let all = ["R1", "R2", "R3", "R4", "R5"];
    let (after, outcome) = bench.used(&spread(&all, Along::X, None));
    assert_eq!(gaps(&after, Along::X, &all), [13_000_000, 13_000_000, 23_000_000, 23_000_000]);
    assert_eq!(sentences(&outcome.left_out), ["R3 is locked and stays where it is"]);

    // The others come to it from both sides.
    let (after, _) = bench.used(&spread(&all, Along::X, Some(1.0)));
    assert_eq!(gaps(&after, Along::X, &all), [1_000_000; 4]);
    assert_eq!(found(&after, "R3").at, found(&bench.state(), "R3").at);
}

#[test]
fn t_btool_01_too_few_to_spread_are_refused() {
    let bench = six();
    let refused = |tool: &BoardTool| bench.work_out(tool).unwrap_err().to_string();
    let two = ["R1", "D1"];
    assert_eq!(refused(&spread(&two, Along::X, None)), "this needs at least 3 components, and there are 2");
    let (after, _) = bench.used(&spread(&two, Along::X, Some(3.0)));
    assert_eq!(gaps(&after, Along::X, &two), [3_000_000]);
    assert_eq!(refused(&spread(&two, Along::X, Some(-0.1))), "gap has to be 0 or more");
}
