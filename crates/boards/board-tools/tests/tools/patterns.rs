//! T-BTOOL-02: components in grids and on circles.

use allsmith_board_tools::BoardTool;
use allsmith_copper_geometry::{
    Copper,
    testing::{long, mm},
};
use allsmith_electronics_model::{Angle, Point, Side};
use allsmith_electronics_state::BoardState;
use serde_json::json;

use crate::bench::{Bench, found, names, room, sentences};

/// In the order in which people read them.
const ALL: [&str; 10] = ["R1", "R2", "R3", "R4", "R5", "R6", "R7", "R8", "R9", "R10"];
/// As somebody clicks on them.
const CHOSEN: [&str; 10] = ["R10", "R3", "R1", "R7", "R2", "R9", "R4", "R8", "R6", "R5"];

/// Here and there on the board. R10 is the largest one.
fn ten() -> Bench {
    let mut bench = Bench::new();
    for (index, reference) in ALL.iter().enumerate() {
        let size = if index == 9 { [4.0, 2.0] } else { [3.0, 1.5] };
        bench.component(reference, size, [20.0 + (index * 7 % 10) as f64 * 6.0, 80.0 - index as f64 * 5.0]);
    }
    bench
}

fn grid(columns: u32) -> BoardTool {
    BoardTool::Grid { components: names(&CHOSEN), columns, across: None, down: None, at: None }
}

fn middles(state: &BoardState) -> Vec<Point> {
    ALL.iter().map(|reference| room(state, reference).center()).collect()
}

#[test]
fn t_btool_02_rows_follow_the_order_of_the_names() {
    let bench = ten();
    let (after, outcome) = bench.used(&grid(3));
    // As far apart as the largest courtyard with 0.5 mm of air.
    let place = |index: i32| mm(20.0 + f64::from(index % 3) * 4.5, 80.0 - f64::from(index / 3) * 2.5);
    assert_eq!(middles(&after), (0..10).map(place).collect::<Vec<_>>());
    assert_eq!(outcome.done.len(), 9, "R1 stays");
    assert!(outcome.to_check.is_empty() && outcome.left_out.is_empty(), "{outcome:?}");
}

#[test]
fn t_btool_02_a_grid_can_be_set_down_anywhere_with_any_spacing() {
    // What is not said comes from the largest courtyard, which is 4 x 2 mm.
    for (across, down, steps) in
        [(Some(10.0), Some(8.0), [10.0, 8.0]), (Some(10.0), None, [10.0, 2.5]), (None, Some(8.0), [4.5, 8.0])]
    {
        let (across, down, at) = (across.map(long), down.map(long), Some(mm(15.0, 60.0)));
        let (after, _) = ten().used(&BoardTool::Grid { components: names(&CHOSEN), columns: 4, across, down, at });
        let place = |index: i32| mm(15.0 + f64::from(index % 4) * steps[0], 60.0 - f64::from(index / 4) * steps[1]);
        assert_eq!(middles(&after), (0..10).map(place).collect::<Vec<_>>());
    }
}

#[test]
fn t_btool_02_a_locked_one_keeps_its_place_in_the_order() {
    let mut bench = Bench::new();
    for (reference, x) in [("R1", 10.0), ("R2", 70.0), ("R3", 30.0)] {
        bench.component(reference, [2.0, 2.0], [x, 50.0]).is_locked = reference == "R2";
    }
    let components = names(&["R1", "R2", "R3"]);
    let tool = BoardTool::Grid { components, columns: 3, across: Some(long(5.0)), down: None, at: None };
    let (after, outcome) = bench.used(&tool);
    assert_eq!(["R1", "R2", "R3"].map(|reference| found(&after, reference).at.x / 1_000_000), [10, 70, 20]);
    assert_eq!(sentences(&outcome.left_out), ["R2 is locked and stays where it is"]);
}

fn circle(start: i32, clockwise: bool, turn: bool) -> BoardTool {
    BoardTool::Circle {
        components: names(&CHOSEN),
        center: Some(mm(50.0, 40.0)),
        radius: Some(long(20.0)),
        start: Angle::from_degrees(start),
        clockwise,
        turn,
    }
}

/// Of the middles as seen from the centre, in degrees.
fn directions(state: &BoardState, center: Point) -> Vec<f64> {
    let seen = middles(state).into_iter().map(|middle| middle - center);
    seen.map(|way| (way.y as f64).atan2(way.x as f64).to_degrees().rem_euclid(360.0)).collect()
}

#[test]
fn t_btool_02_on_a_circle_the_angles_are_equal() {
    let mut bench = ten();
    // One whose origin is its first pin stands with its middle on the circle all the same.
    bench.scene.footprints.pop();
    bench.with_courtyard("R10", [-1.0, -1.0], [7.0, 1.0], [70.0, 20.0]);
    let center = mm(50.0, 40.0);
    for (start, clockwise, step) in [(90, false, 36.0), (0, true, -36.0)] {
        let (after, outcome) = bench.used(&circle(start, clockwise, true));
        for (index, (middle, direction)) in middles(&after).into_iter().zip(directions(&after, center)).enumerate() {
            let off = (middle.distance(center) - 20e6).abs();
            assert!(off < 2.0, "R{} is {off} nm off the circle", index + 1);
            let wanted = (f64::from(start) + step * index as f64).rem_euclid(360.0);
            assert!((direction - wanted).abs() < 1e-5, "R{} stands at {direction}° and not {wanted}°", index + 1);
            let turned = found(&after, ALL[index]).angle.degrees();
            assert_eq!(turned, (step * index as f64).rem_euclid(360.0), "R{}", index + 1);
        }
        assert_eq!(outcome.done.len(), 10);
    }
}

#[test]
fn t_btool_02_they_turn_along_as_the_first_one_stands_or_not_at_all() {
    let mut bench = Bench::new();
    bench.component("D1", [2.0, 1.0], [50.0, 70.0]).angle = Angle::from_degrees(90);
    bench.component("D2", [2.0, 1.0], [40.0, 50.0]).angle = Angle::from_degrees(15);
    bench.component("D3", [2.0, 1.0], [50.0, 30.0]).side = Side::Back;
    bench.component("D4", [2.0, 1.0], [60.0, 50.0]);
    let all = ["D1", "D2", "D3", "D4"];
    let used = |turn| {
        let components = names(&all);
        let (center, radius) = (Some(mm(50.0, 50.0)), Some(long(10.0)));
        let start = Angle::from_degrees(90);
        bench.used(&BoardTool::Circle { components, center, radius, start, clockwise: false, turn }).0
    };
    let angles = |state: &BoardState| all.map(|reference| found(state, reference).angle.degrees());
    assert_eq!(angles(&used(true)), [90.0, 180.0, 270.0, 0.0]);
    assert_eq!(angles(&used(false)), [90.0, 15.0, 0.0, 0.0]);
    assert_eq!(found(&used(true), "D3").side, Side::Back);
}

#[test]
fn t_btool_02_they_turn_along_unless_that_is_switched_off() {
    let read = |json| serde_json::from_value::<BoardTool>(json).expect("only its components have to be named");
    let turns = |tool| matches!(tool, BoardTool::Circle { turn: true, clockwise: false, start: Angle::ZERO, .. });
    assert!(turns(read(json!({ "type": "circle", "components": ["D1", "D2"] }))));
    assert!(!turns(read(json!({ "type": "circle", "components": ["D1", "D2"], "turn": false }))));
}

#[test]
fn t_btool_02_without_sizes_they_come_as_near_as_they_fit() {
    let bench = ten();
    let tool = BoardTool::Circle {
        components: names(&CHOSEN),
        center: None,
        radius: None,
        start: Angle::ZERO,
        clockwise: false,
        turn: true,
    };
    let (after, outcome) = bench.used(&tool);
    assert!(outcome.to_check.is_empty(), "{outcome:?}");
    let middles = middles(&after);
    let around = middles.iter().zip(middles.iter().cycle().skip(1));
    let diagonal = 4e6_f64.hypot(2e6);
    for (one, next) in around {
        let distance = one.distance(*next);
        assert!((distance - diagonal - 500_000.0).abs() < 10.0, "{distance} nm");
    }

    // Used again, it finds nothing to do, because the circle has the same centre.
    let copper = Copper::new(&after.board, &after.footprints);
    let again = allsmith_board_tools::work_out(&after, &copper, &tool, &|| true).unwrap();
    assert!(again.edits.is_empty(), "{again:?}");
}

#[test]
fn t_btool_02_wishes_that_make_no_sense_are_refused() {
    let bench = ten();
    let refused = |tool: BoardTool| bench.work_out(&tool).unwrap_err().to_string();
    let one = names(&["R1"]);
    let too_few = "this needs at least 2 components, and there is one";
    let sized = |components, across, down| BoardTool::Grid { components, columns: 2, across, down, at: None };
    assert_eq!(refused(sized(one.clone(), None, None)), too_few);
    let BoardTool::Circle { center, radius, start, clockwise, turn, .. } = circle(0, false, true) else { return };
    assert_eq!(refused(BoardTool::Circle { components: one, center, radius, start, clockwise, turn }), too_few);
    assert_eq!(refused(grid(0)), "columns has to be 1 or more");
    let (nothing, some) = (Some(long(0.0)), Some(long(2.0)));
    assert_eq!(refused(sized(names(&ALL), nothing, some)), "across has to be more than 0");
    assert_eq!(refused(sized(names(&ALL), some, nothing)), "down has to be more than 0");
    let radius = Some(long(0.0));
    let point = BoardTool::Circle { components: names(&ALL), center, radius, start, clockwise, turn };
    assert_eq!(refused(point), "radius has to be more than 0");
}
