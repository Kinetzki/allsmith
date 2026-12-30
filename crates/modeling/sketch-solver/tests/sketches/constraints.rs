//! T-SKETCH-04: each constraint type alone, from a start that breaks it. The checks measure the
//! geometry directly and share no code with the solver.

use allsmith_doc_model::{ConstraintRule as Rule, EntityId};
use allsmith_sketch_solver::SolvedSketch;

use crate::common::*;

#[test]
fn t_sketch_04_coincident() {
    let mut d = Drawing::new();
    let (a, b) = (d.point(1.0, 2.0), d.point(4.0, -3.0));
    d.rule(Rule::Coincident { a, b });
    let p = d.solved().points;
    near(gap(p[&a], p[&b]), 0.0, "gap");
}

#[test]
fn t_sketch_04_point_on_line_arc_and_circle() {
    let mut d = Drawing::new();
    let (line, p, q) = d.segment([0.0, 0.0], [10.0, 4.0]);
    let on_line = d.point(3.0, 7.0);
    d.rule(Rule::PointOn { point: on_line, curve: line });

    let center = d.point(50.0, 0.0);
    let circle = d.circle(center, 5.0);
    let on_circle = d.point(52.0, 1.0);
    d.rule(Rule::PointOn { point: on_circle, curve: circle });
    d.rule(Rule::Radius { curve: circle, value: 5.0 });

    let (arc_center, start, end) = (d.point(100.0, 0.0), d.point(108.0, 0.0), d.point(100.0, 7.0));
    let arc = d.arc(arc_center, start, end);
    let on_arc = d.point(104.0, 5.0);
    d.rule(Rule::PointOn { point: on_arc, curve: arc });

    let s = d.solved();
    near(height(s.points[&on_line], [s.points[&p], s.points[&q]]), 0.0, "off the line");
    near(gap(s.points[&on_circle], s.points[&center]), 5.0, "circle");
    near(s.circle_radii[&circle], 5.0, "radius");
    let radius = gap(s.points[&arc_center], s.points[&start]);
    near(gap(s.points[&arc_center], s.points[&end]), radius, "arc end");
    near(gap(s.points[&arc_center], s.points[&on_arc]), radius, "point on arc");
}

#[test]
fn t_sketch_04_horizontal_and_vertical() {
    let mut d = Drawing::new();
    let (flat, a, b) = d.segment([0.0, 0.0], [10.0, 3.0]);
    let (upright, e, f) = d.segment([20.0, 0.0], [23.0, 10.0]);
    d.rule(Rule::Horizontal { line: flat });
    d.rule(Rule::Vertical { line: upright });
    let p = d.solved().points;
    near(p[&a][1], p[&b][1], "same height");
    near(p[&e][0], p[&f][0], "same x");
    assert!(p[&b][0] - p[&a][0] > 5.0 && p[&f][1] - p[&e][1] > 5.0, "the lines kept their direction and size");
}

#[test]
fn t_sketch_04_parallel_and_perpendicular() {
    for (reversed, expected) in [(false, 0.0), (true, 180.0)] {
        let mut d = Drawing::new();
        let (a, a0, a1) = d.segment([0.0, 0.0], [10.0, 1.0]);
        let ends = if reversed { ([10.0, 9.0], [0.0, 5.0]) } else { ([0.0, 5.0], [10.0, 9.0]) };
        let (b, b0, b1) = d.segment(ends.0, ends.1);
        d.rule(Rule::Parallel { a, b });
        let p = d.solved().points;
        let angle = turn([p[&a0], p[&a1]], [p[&b0], p[&b1]]);
        near((angle - expected + 180.0).rem_euclid(360.0) - 180.0, 0.0, "parallel");
        assert!(gap(p[&b0], p[&b1]) > 5.0, "the line did not shrink");
    }
    for (up, expected) in [(true, 90.0), (false, 270.0)] {
        let mut d = Drawing::new();
        let (a, a0, a1) = d.segment([0.0, 0.0], [10.0, 1.0]);
        let (b, b0, b1) = d.segment([20.0, 0.0], [24.0, if up { 10.0 } else { -10.0 }]);
        d.rule(Rule::Perpendicular { a, b });
        let p = d.solved().points;
        near(turn([p[&a0], p[&a1]], [p[&b0], p[&b1]]), expected, "perpendicular");
        assert!(gap(p[&b0], p[&b1]) > 5.0, "the line did not shrink");
    }
}

#[test]
fn t_sketch_04_tangent_line_keeps_its_side() {
    for (height_of_center, reversed) in [(7.0, false), (7.0, true), (-7.0, false), (-7.0, true)] {
        let mut d = Drawing::new();
        let (from, to) = if reversed { ([20.0, 0.0], [0.0, 1.0]) } else { ([0.0, 0.0], [20.0, 1.0]) };
        let (line, p, q) = d.segment(from, to);
        let center = d.point(10.0, height_of_center);
        let circle = d.circle(center, 4.0);
        d.rule(Rule::Fixed { point: p, at: from });
        d.rule(Rule::Fixed { point: q, at: to });
        d.rule(Rule::Radius { curve: circle, value: 5.0 });
        d.rule(Rule::Tangent { a: line, b: circle });
        let s = d.solved();
        near(height(s.points[&center], [s.points[&p], s.points[&q]]), 5.0, "distance to the line");
        assert!((s.points[&center][1] > 0.5) == (height_of_center > 0.0), "same side");
    }
}

#[test]
fn t_sketch_04_the_other_side_is_taken_when_only_that_one_fits() {
    let mut d = Drawing::new();
    let (line, p, q) = d.segment([0.0, 0.0], [10.0, 0.0]);
    let point = d.point(5.0, 3.0);
    d.rule(Rule::Fixed { point: p, at: [0.0, 0.0] });
    d.rule(Rule::Fixed { point: q, at: [10.0, 0.0] });
    d.rule(Rule::Distance { a: point, b: line, value: 4.0 });
    d.rule(Rule::VerticalDistance { a: p, b: point, value: -4.0 });
    let at = d.solved().points[&point];
    assert!(gap(at, [5.0, -4.0]) < 1e-6, "{at:?}");
}

#[test]
fn t_sketch_04_an_outline_turns_over_when_its_width_changes_sign() {
    let mut d = Drawing::new();
    let corners = [d.point(0.0, 0.0), d.point(40.0, 0.0), d.point(40.0, 25.0), d.point(0.0, 25.0)];
    let sides = [0, 1, 2, 3].map(|n| d.line(corners[n], corners[(n + 1) % 4]));
    for n in 0..3 {
        d.rule(Rule::Perpendicular { a: sides[n], b: sides[n + 1] });
    }
    d.rule(Rule::Fixed { point: corners[0], at: [0.0, 0.0] });
    d.rule(Rule::Horizontal { line: sides[0] });
    d.rule(Rule::HorizontalDistance { a: corners[0], b: corners[1], value: -40.0 });
    d.rule(Rule::VerticalDistance { a: corners[1], b: corners[2], value: 25.0 });
    let solved = d.solved();
    for (corner, expected) in corners.iter().zip([[0.0, 0.0], [-40.0, 0.0], [-40.0, 25.0], [0.0, 25.0]]) {
        let at = solved.points[corner];
        assert!(gap(at, expected) < 1e-6, "{at:?} instead of {expected:?}");
    }
}

#[test]
fn t_sketch_04_tangent_line_and_arc_that_share_an_end() {
    let mut d = Drawing::new();
    let (p, corner) = (d.point(0.0, 0.0), d.point(10.0, 0.0));
    let line = d.line(p, corner);
    let (center, end) = (d.point(11.0, 6.0), d.point(17.0, 6.0));
    let arc = d.arc(center, corner, end);
    d.rule(Rule::Fixed { point: p, at: [0.0, 0.0] });
    d.rule(Rule::Fixed { point: corner, at: [10.0, 0.0] });
    d.rule(Rule::Tangent { a: line, b: arc });
    d.rule(Rule::Radius { curve: arc, value: 6.0 });
    d.rule(Rule::VerticalDistance { a: center, b: end, value: 0.0 });
    let s = d.solved();
    assert!(gap(s.points[&center], [10.0, 6.0]) < 1e-6, "{:?}", s.points[&center]);
    assert!(gap(s.points[&end], [16.0, 6.0]) < 1e-6, "{:?}", s.points[&end]);
    assert_eq!(s.under_constrained, []);
}

#[test]
fn t_sketch_04_a_point_at_the_very_edge_of_a_circle() {
    let mut d = Drawing::new();
    let (center, point) = (d.point(0.0, 0.0), d.point(5.0, 2.0));
    let circle = d.circle(center, 6.0);
    d.rule(Rule::Radius { curve: circle, value: 6.0 });
    d.rule(Rule::PointOn { point, curve: circle });
    d.rule(Rule::HorizontalDistance { a: center, b: point, value: 6.0 });
    let p = d.solved().points;
    near(gap(p[&center], p[&point]), 6.0, "radius");
    near(p[&point][0] - p[&center][0], 6.0, "distance");
}

#[test]
fn t_sketch_04_tangent_circles_outside_and_inside() {
    for (distance, expected) in [(14.0, 11.0), (3.0, 5.0)] {
        let mut d = Drawing::new();
        let (one, two) = (d.point(0.0, 0.0), d.point(distance, 1.0));
        let (a, b) = (d.circle(one, 8.0), d.circle(two, 3.0));
        d.rule(Rule::Radius { curve: a, value: 8.0 });
        d.rule(Rule::Radius { curve: b, value: 3.0 });
        d.rule(Rule::Tangent { a, b });
        let p = d.solved().points;
        near(gap(p[&one], p[&two]), expected, "distance of the centres");
    }
}

#[test]
fn t_sketch_04_small_free_radii_in_a_large_sketch_stay_as_drawn() {
    let mut d = Drawing::new();
    let (left, corner_start) = (d.point(0.0, 0.0), d.point(1999.0, 0.0));
    let (corner_end, top) = (d.point(2000.0, 1.0), d.point(2000.0, 1000.0));
    let center = d.point(1999.0, 1.0);
    let (level, upright) = (d.line(left, corner_start), d.line(corner_end, top));
    let arc = d.arc(center, corner_start, corner_end);
    d.rule(Rule::Tangent { a: level, b: arc });
    d.rule(Rule::Tangent { a: upright, b: arc });
    d.rule(Rule::Horizontal { line: level });
    let label = d.point(-5.0, 0.0);
    d.rule(Rule::Coincident { a: left, b: label });
    let p = d.solved().points;
    near(gap(p[&left], p[&label]), 0.0, "what had to change");
    assert_eq!([p[&corner_start], p[&corner_end], p[&center]], [[1999.0, 0.0], [2000.0, 1.0], [1999.0, 1.0]]);
}

#[test]
fn t_sketch_04_equal_lines_and_circles() {
    let mut d = Drawing::new();
    let (a, a0, a1) = d.segment([0.0, 0.0], [10.0, 1.0]);
    let (b, b0, b1) = d.segment([0.0, 5.0], [2.0, 9.0]);
    d.rule(Rule::Equal { a, b });
    let (one, two) = (d.point(50.0, 0.0), d.point(80.0, 0.0));
    let circle = d.circle(one, 5.0);
    let (start, end) = (d.point(89.0, 0.0), d.point(80.0, 9.0));
    let arc = d.arc(two, start, end);
    d.rule(Rule::Equal { a: circle, b: arc });
    let s = d.solved();
    near(gap(s.points[&a0], s.points[&a1]), gap(s.points[&b0], s.points[&b1]), "lengths");
    assert!(gap(s.points[&a0], s.points[&a1]) > 2.0);
    near(gap(s.points[&two], s.points[&start]), s.circle_radii[&circle], "radii");
    near(gap(s.points[&two], s.points[&end]), s.circle_radii[&circle], "radii");
}

#[test]
fn t_sketch_04_distances() {
    let mut d = Drawing::new();
    let (a, b) = (d.point(0.0, 0.0), d.point(3.0, 3.0));
    d.rule(Rule::Distance { a, b, value: 12.0 });
    let (e, f) = (d.point(100.0, 0.0), d.point(101.0, 1.0));
    d.rule(Rule::HorizontalDistance { a: e, b: f, value: -4.0 });
    d.rule(Rule::VerticalDistance { a: e, b: f, value: 2.5 });
    let p = d.solved().points;
    near(gap(p[&a], p[&b]), 12.0, "between points");
    near(p[&f][0] - p[&e][0], -4.0, "along x");
    near(p[&f][1] - p[&e][1], 2.5, "along y");

    for (side, point_first) in [(4.0, true), (-4.0, false)] {
        let mut d = Drawing::new();
        let (line, p, q) = d.segment([0.0, 0.0], [10.0, 1.0]);
        let point = d.point(5.0, side);
        let (a, b) = if point_first { (point, line) } else { (line, point) };
        d.rule(Rule::Fixed { point: p, at: [0.0, 0.0] });
        d.rule(Rule::Fixed { point: q, at: [10.0, 0.0] });
        d.rule(Rule::Distance { a, b, value: 6.0 });
        near(d.solved().points[&point][1], side.signum() * 6.0, "from the line, on the drawn side");
    }
}

#[test]
fn t_sketch_04_radius() {
    let mut d = Drawing::new();
    let one = d.point(0.0, 0.0);
    let circle = d.circle(one, 5.0);
    let (two, start, end) = (d.point(40.0, 0.0), d.point(44.0, 0.0), d.point(40.0, 5.0));
    let arc = d.arc(two, start, end);
    d.rule(Rule::Radius { curve: circle, value: 7.25 });
    d.rule(Rule::Radius { curve: arc, value: 9.5 });
    let s = d.solved();
    near(s.circle_radii[&circle], 7.25, "circle");
    near(gap(s.points[&two], s.points[&start]), 9.5, "arc start");
    near(gap(s.points[&two], s.points[&end]), 9.5, "arc end");
    assert_eq!(s.under_constrained, [one, two, start, end]);
}

/// A free circle and a free arc of about 5 mm radius.
fn two_rounds() -> (Drawing, [EntityId; 2], impl Fn(&SolvedSketch) -> [f64; 2]) {
    let mut d = Drawing::new();
    let (one, two) = (d.point(0.0, 0.0), d.point(40.0, 0.0));
    let circle = d.circle(one, 5.0);
    let (start, end) = (d.point(44.0, 0.0), d.point(40.0, 5.0));
    let arc = d.arc(two, start, end);
    let radii = move |solved: &SolvedSketch| {
        let from_center = [start, end].map(|point| gap(solved.points[&two], solved.points[&point]));
        near(from_center[0], from_center[1], "both ends of the arc");
        [solved.circle_radii[&circle], from_center[0]]
    };
    (d, [circle, arc], radii)
}

#[test]
fn t_sketch_21_a_diameter_is_twice_the_radius() {
    let (mut d, [circle, arc], radii) = two_rounds();
    d.rule(Rule::Diameter { curve: circle, value: 14.5 });
    d.rule(Rule::Diameter { curve: arc, value: 19.0 });
    let found = radii(&d.solved());
    near(found[0], 7.25, "circle");
    near(found[1], 9.5, "arc");
}

#[test]
fn t_sketch_21_a_diameter_and_another_radius_contradict_each_other() {
    for at in [0, 1] {
        for (value, fits) in [(12.0, true), (13.0, false)] {
            let (mut d, rounds, radii) = two_rounds();
            let curve = rounds[at];
            let both = [d.rule(Rule::Radius { curve, value: 6.0 }), d.rule(Rule::Diameter { curve, value })];
            if fits {
                near(radii(&d.solved())[at], 6.0, "both say the same");
            } else {
                assert_eq!(d.conflict(), both);
            }
        }
    }
}

#[test]
fn t_sketch_04_angle_turns_counter_clockwise_from_a_to_b() {
    let cases = [
        (30.0, 30.0),
        (-30.0, 330.0),
        (135.0, 135.0),
        (200.0, 200.0),
        (-350.0, 10.0),
        (270.0, 270.0),
        (0.0, 0.0),
        (180.0, 180.0),
        (360.0, 0.0),
    ];
    for (degrees, expected) in cases {
        for drawn in [20.0_f64, 100.0, 250.0] {
            let mut d = Drawing::new();
            let (a, a0, a1) = d.segment([0.0, 0.0], [10.0, 2.0]);
            let heading = drawn.to_radians();
            let (b, b0, b1) = d.segment([30.0, 0.0], [30.0 + 8.0 * heading.cos(), 8.0 * heading.sin()]);
            d.rule(Rule::Angle { a, b, degrees });
            let p = d.solved().points;
            let angle = turn([p[&a0], p[&a1]], [p[&b0], p[&b1]]);
            near((angle - expected + 180.0).rem_euclid(360.0) - 180.0, 0.0, &format!("{degrees} from {drawn}"));
            assert!(gap(p[&b0], p[&b1]) > 1.0, "the line did not shrink");
        }
    }
}

#[test]
fn t_sketch_04_midpoint_symmetric_and_fixed() {
    let mut d = Drawing::new();
    let (line, p, q) = d.segment([0.0, 0.0], [10.0, 4.0]);
    let middle = d.point(1.0, 7.0);
    d.rule(Rule::Midpoint { point: middle, line });

    let (axis, _, _) = d.segment([50.0, 0.0], [50.0, 10.0]);
    let (a, b) = (d.point(45.0, 3.0), d.point(58.0, 6.0));
    d.rule(Rule::Symmetric { a, b, line: axis });
    d.rule(Rule::Vertical { line: axis });

    let fixed = d.point(100.0, 100.0);
    d.rule(Rule::Fixed { point: fixed, at: [90.0, 111.0] });

    let s = d.solved().points;
    near(s[&middle][0], (s[&p][0] + s[&q][0]) / 2.0, "midpoint x");
    near(s[&middle][1], (s[&p][1] + s[&q][1]) / 2.0, "midpoint y");
    near(s[&a][1], s[&b][1], "mirrored height");
    assert!(s[&a][0] < s[&b][0] - 5.0, "the points stayed on their sides");
    assert!(gap(s[&fixed], [90.0, 111.0]) < 1e-9);
}

#[test]
fn t_sketch_04_symmetric_about_a_tilted_line() {
    let mut d = Drawing::new();
    let (axis, p, q) = d.segment([0.0, 0.0], [10.0, 10.0]);
    let (a, b) = (d.point(8.0, 1.0), d.point(2.0, 7.0));
    d.rule(Rule::Fixed { point: p, at: [0.0, 0.0] });
    d.rule(Rule::Fixed { point: q, at: [10.0, 10.0] });
    d.rule(Rule::Symmetric { a, b, line: axis });
    let s = d.solved().points;
    near(s[&a][0], s[&b][1], "x and y swap across the diagonal");
    near(s[&a][1], s[&b][0], "x and y swap across the diagonal");
}

#[test]
fn t_sketch_04_a_rounded_slot_uses_many_types_together() {
    let mut d = Drawing::new();
    let p = [d.point(0.0, 0.0), d.point(30.0, 1.0), d.point(31.0, 9.0), d.point(-1.0, 11.0)];
    let bottom = d.line(p[0], p[1]);
    let top = d.line(p[2], p[3]);
    let (right, left) = (d.point(32.0, 5.0), d.point(-1.0, 4.0));
    let right_arc = d.arc(right, p[1], p[2]);
    let left_arc = d.arc(left, p[3], p[0]);
    for (line, arc) in [(bottom, right_arc), (top, right_arc), (top, left_arc), (bottom, left_arc)] {
        d.rule(Rule::Tangent { a: line, b: arc });
    }
    d.rule(Rule::Horizontal { line: bottom });
    d.rule(Rule::Horizontal { line: top });
    d.rule(Rule::Radius { curve: right_arc, value: 5.0 });
    d.rule(Rule::HorizontalDistance { a: left, b: right, value: 30.0 });
    d.rule(Rule::Fixed { point: left, at: [0.0, 5.0] });
    let s = d.solved();
    let expected = [[0.0, 0.0], [30.0, 0.0], [30.0, 10.0], [0.0, 10.0]];
    for (point, expected) in p.iter().zip(expected) {
        assert!(gap(s.points[point], expected) < 1e-6, "{:?} instead of {expected:?}", s.points[point]);
    }
    assert_eq!(s.under_constrained, []);
}
