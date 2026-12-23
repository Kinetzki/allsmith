//! Edits that put points and circles somewhere, such as a drag. Those stay there as far as the
//! constraints allow.

mod common;

use allsmith_doc_model::{ConstraintRule as Rule, EntityId, Point2};
use common::*;

/// Drawn from (10, 10) to (40, 25).
fn outline() -> (Drawing, [P; 4], [EntityId; 4]) {
    let mut d = Drawing::new();
    let corners = [d.point(10.0, 10.0), d.point(40.0, 10.0), d.point(40.0, 25.0), d.point(10.0, 25.0)];
    let sides = [0, 1, 2, 3].map(|n| d.line(corners[n], corners[(n + 1) % 4]));
    (d, corners, sides)
}

fn level_and_upright(d: &mut Drawing, sides: [EntityId; 4]) {
    for n in [0, 2] {
        d.rule(Rule::Horizontal { line: sides[n] });
        d.rule(Rule::Vertical { line: sides[n + 1] });
    }
}

fn at_right_angles(d: &mut Drawing, sides: [EntityId; 4]) {
    d.rule(Rule::Horizontal { line: sides[0] });
    for n in 0..3 {
        d.rule(Rule::Perpendicular { a: sides[n], b: sides[n + 1] });
    }
}

#[track_caller]
fn assert_at(d: &Drawing, placed: &[P], points: [P; 4], expected: [Point2; 4]) {
    let solved = d.solved_with(placed).points;
    let at = points.map(|point| solved[&point]);
    let is_close = at.iter().zip(expected).all(|(at, expected)| gap(*at, expected) < 1e-6);
    assert!(is_close, "{at:?} instead of {expected:?}");
}

#[test]
fn t_sketch_06_a_dragged_corner_stays_under_the_pointer() {
    for [x, y] in [[60.0, 45.0], [70.0, 55.0], [12.5, 11.0]] {
        for rules in [level_and_upright, at_right_angles] {
            let (mut d, corners, sides) = outline();
            rules(&mut d, sides);
            d.put(corners[2], [x, y]);
            assert_eq!(d.solved_with(&corners[2..3]).points[&corners[2]], [x, y]);
        }
        let (mut d, corners, sides) = outline();
        level_and_upright(&mut d, sides);
        d.put(corners[2], [x, y]);
        assert_at(&d, &corners[2..3], corners, [[10.0, 10.0], [x, 10.0], [x, y], [10.0, y]]);
    }
}

#[test]
fn t_sketch_06_a_dragged_corner_can_cross_the_opposite_sides() {
    for rules in [level_and_upright, at_right_angles] {
        let (mut d, corners, sides) = outline();
        rules(&mut d, sides);
        d.rule(Rule::Fixed { point: corners[0], at: [10.0, 10.0] });
        d.put(corners[2], [40.0, -5.0]);
        assert_at(&d, &corners[2..3], corners, [[10.0, 10.0], [40.0, 10.0], [40.0, -5.0], [10.0, -5.0]]);
    }
}

#[test]
fn t_sketch_06_a_corner_that_cannot_follow_sideways_still_follows_in_height() {
    for rules in [level_and_upright, at_right_angles] {
        let (mut d, corners, sides) = outline();
        rules(&mut d, sides);
        d.rule(Rule::Fixed { point: corners[0], at: [10.0, 10.0] });
        d.rule(Rule::Distance { a: corners[0], b: corners[1], value: 30.0 });
        d.put(corners[2], [60.0, 45.0]);
        assert_at(&d, &corners[2..3], corners, [[10.0, 10.0], [40.0, 10.0], [40.0, 45.0], [10.0, 45.0]]);
    }
}

#[test]
fn t_sketch_06_a_dragged_side_moves_as_a_whole() {
    let (mut d, corners, sides) = outline();
    level_and_upright(&mut d, sides);
    d.put(corners[1], [52.5, 13.0]);
    d.put(corners[2], [52.5, 28.0]);
    assert_at(&d, &corners[1..3], corners, [[10.0, 13.0], [52.5, 13.0], [52.5, 28.0], [10.0, 28.0]]);
}

#[test]
fn t_sketch_06_a_point_on_a_curve_goes_to_the_place_nearest_to_the_pointer() {
    let mut d = Drawing::new();
    let (line, p, q) = d.segment([0.0, 0.0], [100.0, 100.0]);
    d.rule(Rule::Fixed { point: p, at: [0.0, 0.0] });
    d.rule(Rule::Fixed { point: q, at: [100.0, 100.0] });
    let point = d.point(80.0, 40.0);
    d.rule(Rule::PointOn { point, curve: line });
    let at = d.solved_with(&[point]).points[&point];
    assert!(gap(at, [60.0, 60.0]) < 0.5, "on the line: {at:?}");

    for (pointer, expected) in [([30.0, 40.0], [6.0, 8.0]), ([0.3, 0.4], [6.0, 8.0]), ([0.0, -90.0], [0.0, -10.0])] {
        let mut d = Drawing::new();
        let (center, point) = (d.point(0.0, 0.0), d.point(pointer[0], pointer[1]));
        let circle = d.circle(center, 10.0);
        d.rule(Rule::Fixed { point: center, at: [0.0, 0.0] });
        d.rule(Rule::Radius { curve: circle, value: 10.0 });
        d.rule(Rule::PointOn { point, curve: circle });
        let at = d.solved_with(&[point]).points[&point];
        assert!(gap(at, expected) < 0.5, "on the circle: {at:?} instead of {expected:?}");
    }
}

/// A circle standing on a level line.
fn circle_on_a_line(radius: f64) -> (Drawing, EntityId) {
    let mut d = Drawing::new();
    let (line, ..) = d.segment([-20.0, 5.0], [20.0, 5.0]);
    let center = d.point(0.0, 10.0);
    let circle = d.circle(center, radius);
    d.rule(Rule::Horizontal { line });
    d.rule(Rule::Tangent { a: line, b: circle });
    (d, circle)
}

#[test]
fn t_sketch_06_a_circle_keeps_the_radius_it_was_given() {
    let (d, circle) = circle_on_a_line(8.0);
    assert_eq!(d.solved_with(&[circle]).circle_radii[&circle], 8.0);
}

#[test]
fn t_sketch_06_rules_win_over_the_pointer() {
    let (mut d, circle) = circle_on_a_line(8.0);
    d.rule(Rule::Radius { curve: circle, value: 5.0 });
    near(d.solved_with(&[circle]).circle_radii[&circle], 5.0, "radius");

    let (mut d, corners, sides) = outline();
    level_and_upright(&mut d, sides);
    d.rule(Rule::Fixed { point: corners[2], at: [40.0, 25.0] });
    d.put(corners[2], [60.0, 45.0]);
    assert_at(&d, &corners[2..3], corners, [[10.0, 10.0], [40.0, 10.0], [40.0, 25.0], [10.0, 25.0]]);
}

/// The window shows a preview while dragging and applies the same edit at the end.
#[test]
fn t_sketch_06_the_same_drag_always_ends_the_same() {
    let (mut d, corners, sides) = outline();
    at_right_angles(&mut d, sides);
    d.rule(Rule::Distance { a: corners[0], b: corners[2], value: 35.0 });
    d.put(corners[2], [61.3, 44.9]);
    assert_eq!(d.solved_with(&corners[2..3]), d.solved_with(&corners[2..3]));
}
