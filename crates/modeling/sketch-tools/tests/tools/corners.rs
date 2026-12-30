use std::f64::consts::PI;

use allsmith_doc_model::{ConstraintRule, EntityId};
use allsmith_sketch_tools::{SketchTool, ToolError};

use crate::common::*;

fn round(point: EntityId, radius: f64) -> SketchTool {
    SketchTool::RoundCorner { point, radius }
}

fn bevel(point: EntityId, size: f64) -> SketchTool {
    SketchTool::BevelCorner { point, size }
}

/// A triangle with this angle in its first corner, between sides of 40 and 50 mm.
fn triangle(degrees: f64) -> (Drawing, Vec<EntityId>, Vec<EntityId>) {
    let mut drawing = Drawing::new();
    let (sin, cos) = degrees.to_radians().sin_cos();
    let (lines, points) = drawing.outline(&[[0.0, 0.0], [40.0, 0.0], [50.0 * cos, 50.0 * sin]]);
    (drawing, lines, points)
}

fn largest(error: ToolError) -> f64 {
    match error {
        ToolError::TooLarge { at_most } => at_most,
        other => panic!("{other:?}"),
    }
}

#[test]
fn t_sktool_02_an_arc_touches_both_sides_of_a_rounded_corner() {
    for degrees in [90.0, 30.0, 170.0] {
        let (mut triangle, _, points) = triangle(degrees);
        triangle.pin();
        // What a circle in the corner leaves empty.
        let half = f64::to_radians(degrees) / 2.0;
        let lost = |radius: f64| radius * radius * (1.0 / half.tan() - (PI / 2.0 - half));
        let radius = if degrees > 90.0 { 50.0 } else { 3.0 };
        let rounded = triangle.with(round(points[0], radius)).sketch;
        near(area(&rounded), area(&triangle.0) - lost(radius), "area");
        let larger = resized(&rounded, &[(size(&triangle.0, &rounded, radius), radius * 1.5)]);
        near(area(&larger), area(&triangle.0) - lost(radius * 1.5), "area with a larger radius");
    }
}

#[test]
fn t_sktool_02_a_bevel_lies_equally_far_away_on_both_sides() {
    for degrees in [90.0, 30.0, 170.0] {
        let (triangle, _, points) = triangle(degrees);
        let lost = |size: f64| size * size * f64::to_radians(degrees).sin() / 2.0;
        let bevelled = triangle.with(bevel(points[0], 6.0)).sketch;
        near(area(&bevelled), area(&triangle.0) - lost(6.0), "area");
    }
}

#[test]
fn a_corner_at_an_edge_of_the_body_is_not_cut() {
    let (mut triangle, lines, points) = triangle(90.0);
    triangle.follow(lines[0]);
    for corner in [points[0], points[1]] {
        assert_eq!(triangle.refuses(round(corner, 3.0)), ToolError::FollowsEdge);
        assert_eq!(triangle.refuses(bevel(corner, 3.0)), ToolError::FollowsEdge);
    }
    // Both of its sides are drawn by hand.
    triangle.with(round(points[2], 3.0));
}

#[test]
fn t_sktool_02_distances_measured_to_the_corner_hold() {
    for tool in [round as fn(EntityId, f64) -> SketchTool, bevel] {
        let (mut triangle, lines, points) = triangle(90.0);
        let width = triangle.rule(ConstraintRule::Distance { a: points[0], b: points[1], value: 40.0 });
        triangle.rule(ConstraintRule::Horizontal { line: lines[0] });
        triangle.rule(ConstraintRule::Fixed { point: points[0], at: [0.0, 0.0] });
        let drawn = triangle.with(tool(points[0], 5.0));
        assert_eq!(drawn.dropped, []);
        let wider = resized(&drawn.sketch, &[(width, 60.0)]);
        assert_eq!(ends(&wider, lines[0]).map(|[x, y]| [x.round(), y.round()]), [[5.0, 0.0], [60.0, 0.0]]);
        near(gap(at(&wider, points[0]), at(&wider, points[1])), 60.0, "width");
    }
}

#[test]
fn t_sktool_02_rules_about_the_length_of_a_shortened_line_go_and_are_named() {
    let (mut triangle, lines, points) = triangle(60.0);
    let middle = triangle.point([20.0, 0.0]);
    let equal = triangle.rule(ConstraintRule::Equal { a: lines[0], b: lines[1] });
    let divides = triangle.rule(ConstraintRule::Midpoint { point: middle, line: lines[0] });
    let level = triangle.rule(ConstraintRule::Horizontal { line: lines[0] });
    let triangle = Drawing(settled(&triangle.0));
    let drawn = triangle.with(round(points[0], 2.0));
    assert_eq!(drawn.dropped, [equal, divides]);
    assert!(drawn.sketch.constraints.iter().any(|constraint| constraint.id == level));
}

#[test]
fn t_sktool_02_an_arc_and_a_line_are_rounded_and_bevelled_too() {
    // The upper half of a disc.
    for tool in [round as fn(EntityId, f64) -> SketchTool, bevel] {
        let mut disc = Drawing::new();
        let (lines, points) = disc.lines(&[[-20.0, 0.0], [20.0, 0.0]]);
        let center = disc.point([0.0, 0.0]);
        let arc = disc.arc(center, points[1], points[0]);
        let drawn = disc.with(tool(points[1], 4.0)).sketch;
        assert!(area(&drawn) < area(&disc.0));
        let [line, arc] = [lines[0], arc].map(|curve| ends(&drawn, curve));
        assert!(line[1][0] < 20.0 && line[1][1].abs() < 1e-9, "the line is shorter: {line:?}");
        assert!(arc[0][1] > 0.0, "the arc is shorter: {arc:?}");
        near(gap(arc[0], [0.0, 0.0]), 20.0, "radius of the arc");
    }
}

#[test]
fn t_sktool_02_the_largest_that_fits_is_named() {
    // In a corner of 90° a radius takes as much of both sides as it is large.
    let (triangle, _, points) = triangle(90.0);
    for tool in [round(points[0], 40.0), round(points[0], 1e4), bevel(points[0], 41.0)] {
        let most = largest(triangle.refuses(tool));
        assert!((most - 40.0).abs() < 1e-3, "{most}");
    }
    triangle.with(round(points[0], 39.9));
    assert_eq!(triangle.refuses(round(points[0], 1e4)).to_string(), "this does not fit, at most 39.999 mm do");
}

#[test]
fn t_sktool_02_what_is_no_corner_is_refused() {
    let mut drawing = Drawing::new();
    let (lines, points) = drawing.lines(&[[0.0, 0.0], [10.0, 0.0], [20.0, 0.0], [20.0, 10.0]]);
    let branch = drawing.point([30.0, 10.0]);
    drawing.line(points[2], branch);
    for (point, what) in [(points[0], "an end"), (points[1], "straight on"), (points[2], "three lines"), (branch, "")] {
        assert_eq!(drawing.refuses(round(point, 1.0)), ToolError::NotACorner, "{what}");
    }
    assert!(matches!(drawing.refuses(bevel(lines[0], 1.0)), ToolError::Invalid { field: "point", .. }));
    assert!(matches!(drawing.refuses(bevel(EntityId::new(), 1.0)), ToolError::Invalid { field: "point", .. }));
    for radius in [0.0, -1.0, f64::NAN] {
        assert!(matches!(drawing.refuses(round(points[3], radius)), ToolError::Invalid { field: "radius", .. }));
    }
}

#[test]
fn t_sktool_02_two_points_that_a_rule_joins_are_one_corner() {
    let mut drawing = Drawing::new();
    let (_, first) = drawing.lines(&[[0.0, 20.0], [0.0, 0.0]]);
    let (_, last) = drawing.lines(&[[0.0, 0.0], [20.0, 0.0]]);
    drawing.rule(ConstraintRule::Coincident { a: first[1], b: last[0] });
    let rounded = drawing.with(round(last[0], 5.0)).sketch;
    let arc = new_curves(&drawing.0, &rounded)[0];
    same_places(&ends(&rounded, arc), &[[0.0, 5.0], [5.0, 0.0]]);
    near(radius_of(&rounded, arc), 5.0, "radius");
}
