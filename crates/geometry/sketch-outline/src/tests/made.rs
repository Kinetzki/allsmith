//! Curves and regions that are put together without a sketch.

use std::f64::consts::PI;

use allsmith_doc_model::Point2;

use super::{area, of, round};
use crate::{Curve, Loop, Region, Segment, SegmentKind};

fn square(from: Point2, side: f64) -> Loop {
    let corners = [[0.0, 0.0], [side, 0.0], [side, side], [0.0, side]].map(|[x, y]| [from[0] + x, from[1] + y]);
    of((0..4).map(|index| Segment::line(corners[index], corners[(index + 1) % 4])))
}

#[test]
fn an_arc_runs_through_its_three_points() {
    let far = 10.0 + 5.0 * (PI / 6.0).cos();
    let cases = [
        ("counter-clockwise", [[1.0, 0.0], [0.0, 1.0], [-1.0, 0.0]], [0.0, 0.0], 1.0, PI),
        ("clockwise", [[-1.0, 0.0], [0.0, 1.0], [1.0, 0.0]], [0.0, 0.0], 1.0, -PI),
        ("most of a circle", [[far, 6.5], [5.0, 4.0], [far, 1.5]], [10.0, 4.0], 5.0, 5.0 * PI / 3.0),
        (
            "a corner",
            [[0.0, 3.0], [3.0 - 3.0 * 0.5_f64.sqrt(), 3.0 - 3.0 * 0.5_f64.sqrt()], [3.0, 0.0]],
            [3.0, 3.0],
            3.0,
            PI / 2.0,
        ),
    ];
    for (name, [start, middle, end], center, radius, turn) in cases {
        let arc = Segment::through(start, middle, end);
        assert_eq!((arc.kind, arc.start, arc.end), (SegmentKind::Arc, start, end), "{name}");
        assert_eq!((arc.center.map(round), round(arc.radius)), (center, radius), "{name}");
        assert_eq!((round(arc.turn()), arc.clockwise), (round(turn), turn < 0.0), "{name}");
        assert_eq!(arc.middle().map(round), middle.map(round), "{name}");
        assert_eq!(round(arc.length()), round(radius * turn.abs()), "{name}");
    }
}

#[test]
fn an_arc_that_is_as_good_as_straight_is_a_line() {
    let kind = |middle, end| Segment::through([0.0, 0.0], middle, end).kind;
    assert_eq!(kind([1.0, 1.0], [2.0, 2.0]), SegmentKind::Line);
    assert_eq!(kind([50.0, 4e-6], [100.0, 0.0]), SegmentKind::Line);
    assert_eq!(kind([50.0, 4e-5], [100.0, 0.0]), SegmentKind::Arc);
    assert_eq!(kind([5e-6, 0.0], [5e-6, 5e-6]), SegmentKind::Line);
    // Its ends nearly meet, but it goes around almost a whole circle.
    assert_eq!(kind([2.0, 0.0], [0.0, 1e-3]), SegmentKind::Arc);
}

#[test]
fn a_region_gives_every_line_its_direction() {
    let forwards = square([0.0, 0.0], 10.0);
    let backwards = Loop { curves: forwards.curves.iter().rev().map(Curve::reversed).collect() };
    let hole = of([Segment::circle([5.0, 5.0], 1.0)]);
    for edge in [&forwards, &backwards] {
        let region = Region::new(edge, std::slice::from_ref(&hole));
        assert_eq!((area(&region.edge), area(&region.cutouts[0])), (100.0, round(-PI)));
        assert_eq!(region.crossing(), None);
    }
}

#[test]
fn a_region_says_where_its_lines_touch() {
    let edge = square([0.0, 0.0], 10.0);
    let crossing = |cutouts: &[Loop]| Region::new(&edge, cutouts).crossing().map(|at| at.map(round));
    assert_eq!(crossing(&[square([1.0, 1.0], 2.0), square([4.0, 1.0], 2.0)]), None);
    assert_eq!(crossing(&[of([Segment::circle([9.0, 5.0], 1.0)])]), Some([10.0, 5.0]));
    assert!(crossing(&[square([1.0, 1.0], 2.0), square([2.0, 2.0], 2.0)]).is_some());
}
