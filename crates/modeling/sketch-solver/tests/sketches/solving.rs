use std::time::{Duration, Instant};

use allsmith_doc_model::{ConstraintId, ConstraintRule as Rule, EntityId, Point2};
use allsmith_sketch_solver::solve;

use crate::common::*;

/// Drawn roughly, then dimensioned 40 by 25 with one corner fixed at (10, 5).
fn rectangle() -> (Drawing, [P; 4]) {
    let mut d = Drawing::new();
    let corners = [d.point(9.0, 6.0), d.point(52.0, 3.0), d.point(49.0, 33.0), d.point(12.0, 28.0)];
    let sides: Vec<EntityId> = (0..4).map(|n| d.line(corners[n], corners[(n + 1) % 4])).collect();
    d.rule(Rule::Horizontal { line: sides[0] });
    d.rule(Rule::Vertical { line: sides[1] });
    d.rule(Rule::Horizontal { line: sides[2] });
    d.rule(Rule::Vertical { line: sides[3] });
    d.rule(Rule::Fixed { point: corners[0], at: [10.0, 5.0] });
    d.rule(Rule::Distance { a: corners[0], b: corners[1], value: 40.0 });
    d.rule(Rule::Distance { a: corners[1], b: corners[2], value: 25.0 });
    (d, corners)
}

#[test]
fn t_sketch_01_a_dimensioned_rectangle_is_exact() {
    let (d, corners) = rectangle();
    let solved = d.solved();
    for (corner, expected) in corners.iter().zip([[10.0, 5.0], [50.0, 5.0], [50.0, 30.0], [10.0, 30.0]]) {
        let at = solved.points[corner];
        assert!(gap(at, expected) < 1e-6, "{at:?} instead of {expected:?}");
    }
    assert_eq!(solved.under_constrained, []);
}

#[test]
fn t_sketch_01_size_and_place_do_not_matter() {
    for (scale, offset) in [(1e-3, 0.0), (1.0, 0.0), (1.0, 900_000.0), (1e4, 0.0), (2e4, -500_000.0)] {
        let mut d = Drawing::new();
        let (width, height) = (40.0 * scale, 25.0 * scale);
        let at = |x: f64, y: f64| [x * scale + offset, y * scale + offset];
        let drawn = [at(1.0, 2.0), at(43.0, -1.0), at(41.0, 29.0), at(-3.0, 24.0)];
        let corners = drawn.map(|[x, y]| d.point(x, y));
        let sides: Vec<EntityId> = (0..4).map(|n| d.line(corners[n], corners[(n + 1) % 4])).collect();
        for pair in [(0, 1), (1, 2), (2, 3)] {
            d.rule(Rule::Perpendicular { a: sides[pair.0], b: sides[pair.1] });
        }
        d.rule(Rule::Distance { a: corners[0], b: corners[1], value: width });
        d.rule(Rule::Distance { a: corners[1], b: corners[2], value: height });
        let solved = d.solved();
        let p = corners.map(|corner| solved.points[&corner]);
        let tolerance = 1e-6 * width.max(1.0);
        assert!((gap(p[0], p[1]) - width).abs() < tolerance, "scale {scale}");
        assert!((gap(p[0], p[2]) - width.hypot(height)).abs() < tolerance, "scale {scale}");
        assert!((gap(p[1], p[3]) - width.hypot(height)).abs() < tolerance, "scale {scale}");
    }
}

#[test]
fn t_sketch_01_solved_positions_are_rounded_to_a_billionth_of_a_millimetre() {
    let mut d = Drawing::new();
    let (a, b, top) = (d.point(0.0, 0.0), d.point(10.0, 0.0), d.point(5.0, 8.0));
    d.rule(Rule::Fixed { point: a, at: [0.0, 0.0] });
    d.rule(Rule::Fixed { point: b, at: [10.0, 0.0] });
    d.rule(Rule::Distance { a, b: top, value: 10.0 });
    d.rule(Rule::Distance { a: b, b: top, value: 10.0 });
    assert_eq!(d.solved().points[&top], [5.0, 8.660_254_038]);
}

#[test]
fn t_sketch_02_free_entities_are_listed() {
    let mut d = Drawing::new();
    let (line, a, b) = d.segment([0.0, 0.0], [9.0, 1.0]);
    let lonely = d.point(50.0, 50.0);
    let center = d.point(20.0, 20.0);
    let circle = d.circle(center, 4.0);
    d.rule(Rule::Fixed { point: a, at: [0.0, 0.0] });
    d.rule(Rule::Horizontal { line });
    d.rule(Rule::Fixed { point: center, at: [20.0, 20.0] });
    let solved = d.solved();
    assert_eq!(solved.under_constrained, [b, lonely, circle]);
    near(solved.points[&b][1], 0.0, "height of the free end");
    assert_eq!(solved.points[&lonely], [50.0, 50.0]);
    assert_eq!(solved.circle_radii[&circle], 4.0);
}

/// Finding out what can move takes too long in a large group, however simple it is.
#[test]
fn t_sketch_02_what_nobody_checked_does_not_pass_for_fully_constrained() {
    let mut d = Drawing::new();
    let points: Vec<P> = (0..1000).map(|at| d.point(f64::from(at), 0.0)).collect();
    d.rule(Rule::Fixed { point: points[0], at: [0.0, 0.0] });
    for pair in points.windows(2) {
        let line = d.line(pair[0], pair[1]);
        d.rule(Rule::Horizontal { line });
        d.rule(Rule::HorizontalDistance { a: pair[0], b: pair[1], value: 1.0 });
    }
    assert_eq!(d.solved().under_constrained, points[1..]);
}

#[test]
fn t_sketch_02_geometry_that_already_fits_does_not_move() {
    let mut d = Drawing::new();
    let (line, a, b) = d.segment([0.1, 0.3], [0.7, 0.3]);
    let (center, start, end) = (d.point(10.1, 0.0), d.point(13.1, 0.0), d.point(10.1, 3.0));
    d.arc(center, start, end);
    d.rule(Rule::Horizontal { line });
    let solved = d.solved();
    assert_eq!((solved.points[&a], solved.points[&b]), ([0.1, 0.3], [0.7, 0.3]));
    assert_eq!((solved.points[&start], solved.points[&end]), ([13.1, 0.0], [10.1, 3.0]));
    assert_eq!(solved.circle_radii.len(), 0);
    assert_eq!(solved.under_constrained, [a, b, center, start, end]);
}

#[test]
fn t_sketch_03_contradictions_name_their_constraints() {
    let mut two_lengths = Drawing::new();
    let (line, a, b) = two_lengths.segment([0.0, 0.0], [9.0, 1.0]);
    two_lengths.rule(Rule::Horizontal { line });
    let expected = [
        two_lengths.rule(Rule::Distance { a, b, value: 10.0 }),
        two_lengths.rule(Rule::Distance { a, b, value: 12.0 }),
    ];
    assert_eq!(two_lengths.conflict(), expected);

    let mut both_ways = Drawing::new();
    let (line, a, _) = both_ways.segment([0.0, 0.0], [9.0, 1.0]);
    both_ways.rule(Rule::Fixed { point: a, at: [0.0, 0.0] });
    let expected = [both_ways.rule(Rule::Horizontal { line }), both_ways.rule(Rule::Vertical { line })];
    assert_eq!(both_ways.conflict(), expected);

    let (mut rectangle, [_, _, c, d]) = rectangle();
    let extra = rectangle.rule(Rule::Distance { a: c, b: d, value: 41.0 });
    let named = rectangle.conflict();
    let width = rectangle.sketch.constraints[5].id;
    assert!(named.contains(&extra) && named.contains(&width), "{named:?}");
    let height = rectangle.sketch.constraints[6].id;
    assert!(!named.contains(&height), "{named:?}");
}

/// Sides of 6, 8 and 10.1 mm around a right angle. Any three of the four rules fit together.
fn impossible_triangle(d: &mut Drawing, corner: P, [x, y]: Point2) -> [ConstraintId; 4] {
    let (right, up) = (d.point(x + 6.0, y), d.point(x, y + 8.0));
    let (level, upright) = (d.line(corner, right), d.line(corner, up));
    [
        d.rule(Rule::Perpendicular { a: level, b: upright }),
        d.rule(Rule::Distance { a: corner, b: right, value: 6.0 }),
        d.rule(Rule::Distance { a: corner, b: up, value: 8.0 }),
        d.rule(Rule::Distance { a: right, b: up, value: 10.1 }),
    ]
}

#[test]
fn t_sketch_03_every_constraint_of_a_contradiction_is_named_and_no_other() {
    let mut alone = Drawing::new();
    let corner = alone.point(0.0, 0.0);
    let expected = impossible_triangle(&mut alone, corner, [0.0, 0.0]);
    assert_eq!(alone.conflict(), expected);

    let mut in_a_large_group = Drawing::new();
    let d = &mut in_a_large_group;
    let mut at = [0.0, 0.0];
    let mut last = d.point(0.0, 0.0);
    for n in 0..30 {
        at[n % 2] += 5.0;
        let next = d.point(at[0], at[1]);
        let line = d.line(last, next);
        d.rule(if n % 2 == 0 { Rule::Horizontal { line } } else { Rule::Vertical { line } });
        d.rule(Rule::Distance { a: last, b: next, value: 5.0 });
        last = next;
    }
    let expected = impossible_triangle(d, last, at);
    assert_eq!(in_a_large_group.conflict(), expected);
}

/// The twelve treads of a staircase make up 60 mm of its width.
#[test]
#[ignore = "slow"]
fn t_sketch_03_a_long_contradiction_is_named_quickly() {
    let mut d = Drawing::new();
    let foot = d.point(0.0, 0.0);
    let (mut at, mut last) = ([0.0, 0.0], foot);
    let mut expected = Vec::new();
    for n in 0..23 {
        let is_tread = n % 2 == 0;
        at[n % 2] += 5.0;
        let next = d.point(at[0], at[1]);
        let line = d.line(last, next);
        let direction = d.rule(if is_tread { Rule::Horizontal { line } } else { Rule::Vertical { line } });
        let length = d.rule(Rule::Distance { a: last, b: next, value: 5.0 });
        expected.push(if is_tread { length } else { direction });
        last = next;
    }
    expected.push(d.rule(Rule::HorizontalDistance { a: foot, b: last, value: 62.0 }));
    let started = Instant::now();
    assert_eq!(d.conflict(), expected);
    assert!(started.elapsed() < Duration::from_secs(3), "{:?}", started.elapsed());
}

#[test]
fn t_sketch_03_a_small_contradiction_is_still_one() {
    let mut d = Drawing::new();
    let (_, a, b) = d.segment([0.0, 0.0], [9.0, 1.0]);
    d.rule(Rule::Distance { a, b, value: 10.0 });
    d.rule(Rule::Distance { a, b, value: 10.00001 });
    assert_eq!(d.conflict().len(), 2);
}

#[test]
fn t_sketch_03_repeating_a_constraint_is_no_conflict() {
    let (mut d, [a, b, ..]) = rectangle();
    d.rule(Rule::Distance { a, b, value: 40.0 });
    near(d.solved().points[&b][0], 50.0, "corner");
}

#[test]
fn t_sketch_05_degenerate_input_ends_quickly() {
    let mut cases: Vec<(&str, Drawing)> = vec![("empty", Drawing::new())];

    let mut d = Drawing::new();
    let (line, a, b) = d.segment([5.0, 5.0], [5.0, 5.0]);
    d.rule(Rule::Horizontal { line });
    d.rule(Rule::Distance { a, b, value: 3.0 });
    cases.push(("zero-length line", d));

    let mut d = Drawing::new();
    let (line, a, b) = d.segment([5.0, 5.0], [8.0, 5.0]);
    let (other, ..) = d.segment([5.0, 5.0], [5.0, 5.0]);
    d.rule(Rule::Coincident { a, b });
    d.rule(Rule::Parallel { a: line, b: other });
    cases.push(("collapsing line", d));

    let mut d = Drawing::new();
    let (one, two) = (d.point(1.0, 1.0), d.point(1.0, 1.0));
    let (a, b) = (d.circle(one, 5.0), d.circle(two, 5.0));
    d.rule(Rule::Tangent { a, b });
    cases.push(("concentric circles made tangent", d));

    let mut d = Drawing::new();
    let center = d.point(1.0, 1.0);
    let (a, b) = (d.circle(center, 5.0), d.circle(center, 3.0));
    d.rule(Rule::Tangent { a, b });
    cases.push(("circles on one centre made tangent", d));

    let mut d = Drawing::new();
    let points = [d.point(0.0, 0.0), d.point(0.0, 0.0), d.point(0.0, 0.0)];
    let arc = d.arc(points[0], points[1], points[2]);
    d.rule(Rule::Radius { curve: arc, value: 2.0 });
    cases.push(("arc drawn as a dot", d));

    let mut d = Drawing::new();
    let (axis, ..) = d.segment([0.0, 0.0], [0.0, 0.0]);
    let (a, b) = (d.point(1.0, 0.0), d.point(2.0, 0.0));
    d.rule(Rule::Symmetric { a, b, line: axis });
    cases.push(("mirror line without direction", d));

    for (case, drawing) in cases {
        let started = Instant::now();
        let result = solve(&drawing.sketch, &[]);
        assert!(started.elapsed() < Duration::from_secs(1), "{case} took {:?}", started.elapsed());
        if let Ok(solved) = result {
            assert!(solved.points.values().flatten().all(|value| value.is_finite()), "{case}");
        }
    }
}

#[test]
fn a_triangle_drawn_flat_still_opens() {
    let mut d = Drawing::new();
    let (a, b, c) = (d.point(0.0, 0.0), d.point(10.0, 0.0), d.point(20.0, 0.0));
    d.rule(Rule::Distance { a, b, value: 3.0 });
    d.rule(Rule::Distance { a: b, b: c, value: 4.0 });
    d.rule(Rule::Distance { a, b: c, value: 5.0 });
    let p = d.solved().points;
    near(gap(p[&a], p[&b]), 3.0, "ab");
    near(gap(p[&b], p[&c]), 4.0, "bc");
    near(gap(p[&a], p[&c]), 5.0, "ac");
}

#[test]
fn references_to_missing_entities_are_errors() {
    let mut d = Drawing::new();
    let a = d.point(0.0, 0.0);
    d.rule(Rule::Horizontal { line: a });
    assert!(solve(&d.sketch, &[]).is_err());
}
