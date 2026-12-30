//! T-TEMPLATE-05: what a case takes over from a board.

use allsmith_doc_model::Point2;
use allsmith_part_templates::{BoardShape, Bulk, MountingHole};
use allsmith_sketch_outline::{Loop, Region, Segment};

use crate::boards::{chain, lines, rectangle};

fn circle(center: Point2, diameter: f64) -> Loop {
    chain([Segment::circle(center, diameter / 2.0)])
}

#[test]
fn t_template_05_round_cut_outs_are_holes_for_screws() {
    let arc = |from: Point2, over: Point2, to: Point2| Segment::through(from, over, to);
    let halves = chain([arc([42.0, 4.0], [44.0, 6.0], [46.0, 4.0]), arc([46.0, 4.0], [44.0, 2.0], [42.0, 4.0])]);
    let square = lines(&[[20.0, 10.0], [23.0, 10.0], [23.0, 13.0], [20.0, 13.0]]);
    // As wide as it is high, but not round.
    let lens = chain([arc([30.0, 10.0], [32.0, 11.0], [34.0, 10.0]), arc([34.0, 10.0], [32.0, 9.0], [30.0, 10.0])]);
    let (wire, window) = (circle([10.0, 20.0], 1.0), circle([25.0, 20.0], 12.0));
    let edge = Region::new(&rectangle(), &[circle([4.0, 4.004], 3.2), halves, square, lens, wire, window]);

    let board = BoardShape::new(&edge, 1.6);
    let holes: Vec<_> = board.holes.iter().map(|hole| (hole.name.as_str(), hole.at, hole.diameter)).collect();
    assert_eq!(holes[0], ("Hole at (4, 4)", [4.0, 4.004], 3.2));
    let (name, at, diameter) = holes[1];
    assert_eq!(name, "Hole at (44, 4)");
    assert!((at[0] - 44.0).abs() + (at[1] - 4.0).abs() + (diameter - 4.0).abs() < 1e-9, "{at:?}, {diameter}");
    assert_eq!(holes.len(), 2);
    assert_eq!((board.thickness, board.outline.curves.len(), board.components.len()), (1.6, 4, 0));
}

#[test]
fn t_template_05_holes_for_wires_and_openings_are_for_no_screw() {
    let is_for_a_screw = |diameter| MountingHole::new("H1", [0.0, 0.0], diameter).is_some();
    assert_eq!([1.0, 1.5, 1.6, 5.3, 8.4, 9.0].map(is_for_a_screw), [false, false, true, true, true, false]);
}

#[test]
fn t_template_05_only_what_is_above_the_board_is_in_the_box() {
    // A pyramid that stands half in the board, so that it is half as wide at the surface.
    let ([left, right, back], top) = ([[-2.0, -2.0, -1.0], [2.0, -2.0, -1.0], [0.0, 2.0, -1.0]], [0.5, 0.0, 1.0]);
    let sides = [[left, right, top], [right, back, top], [back, left, top], [left, back, right]];
    let at_surface = Bulk { low: [-0.75, -1.0], high: [1.25, 1.0], height: 1.0 };
    assert_eq!(Bulk::above(sides), Some(at_surface));

    let lowered = |by: f64| sides.map(|corners| corners.map(|[x, y, z]| [x, y, z - by]));
    assert_eq!(Bulk::above(lowered(1.0)), None, "it only touches the surface");
    assert_eq!(Bulk::above(lowered(0.995)), None, "nobody notices five thousandths");
    assert_eq!(Bulk::above(lowered(-1.0)).unwrap(), Bulk { low: [-2.0, -2.0], high: [2.0, 2.0], height: 2.0 });
    assert_eq!(Bulk::above([]), None);
}
