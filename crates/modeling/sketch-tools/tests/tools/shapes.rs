use std::f64::consts::PI;

use allsmith_doc_model::{ConstraintRule, Point2, Sketch, SketchGeometry};
use allsmith_sketch_tools::{
    SketchPlace::{self, At},
    SketchTool, ToolError,
};

use crate::common::*;

fn slot(from: Point2, to: Point2, width: f64) -> SketchTool {
    SketchTool::Slot { from: At(from), to: At(to), width, construction: false }
}

fn polygon(center: Point2, sides: u32, across: f64, angle: f64) -> SketchTool {
    SketchTool::Polygon { center: At(center), sides, across, angle, construction: false }
}

fn invalid_field(error: ToolError) -> &'static str {
    match error {
        ToolError::Invalid { field, .. } => field,
        other => panic!("{other:?}"),
    }
}

/// Holds the first points of a sketch where they are.
fn hold_points(sketch: &mut Sketch, count: usize) {
    let points = sketch.entities.iter().filter(|entity| matches!(entity.geometry, SketchGeometry::Point { .. }));
    for point in points.take(count).map(|entity| entity.id).collect::<Vec<_>>() {
        let at = at(sketch, point);
        hold(sketch, ConstraintRule::Fixed { point, at });
    }
}

#[test]
fn t_sktool_01_a_slot_has_its_width_and_the_distance_of_its_centres_as_numbers() {
    let empty = Drawing::new();
    for (from, to) in [([0.0, 0.0], [30.0, 0.0]), ([5.0, -3.0], [23.0, 21.0]), ([0.0, 0.0], [0.0, -30.0])] {
        let slot = empty.with(slot(from, to, 8.0)).sketch;
        near(area(&slot), 30.0 * 8.0 + PI * 16.0, "area");
        let (width, length) = (size(&empty.0, &slot, 8.0), size(&empty.0, &slot, 30.0));
        near(area(&resized(&slot, &[(width, 10.0), (length, 50.0)])), 500.0 + PI * 25.0, "area with other sizes");
    }
}

#[test]
fn t_sktool_01_a_polygon_is_measured_across_its_flats() {
    let empty = Drawing::new();
    for (sides, angle) in [(3, 90.0), (4, 0.0), (5, 13.0), (6, 30.0), (7, -200.0), (50, 1.0)] {
        let polygon = empty.with(polygon([4.0, 3.0], sides, 10.0, angle)).sketch;
        let area_across = |across: f64| f64::from(sides) * (across / 2.0).powi(2) * (PI / f64::from(sides)).tan();
        near(area(&polygon), area_across(10.0), "area");
        let (value, share) = if sides % 2 == 0 { (10.0, 1.0) } else { (5.0, 0.5) };
        let larger = resized(&polygon, &[(size(&empty.0, &polygon, value), 16.0 * share)]);
        near(area(&larger), area_across(16.0), "area of a larger one");
    }
}

#[test]
fn t_sktool_01_the_angle_of_a_polygon_leads_to_the_middle_of_a_side() {
    let empty = Drawing::new();
    for sides in [3, 6, 9] {
        let polygon = empty.with(polygon([0.0, 0.0], sides, 10.0, 90.0)).sketch;
        let [start, end] = ends(&polygon, new_curves(&empty.0, &polygon)[0]);
        near((start[0] + end[0]) / 2.0, 0.0, "middle of the first side");
        near(start[1], 5.0, "height of its start");
        near(end[1], 5.0, "height of its end");
    }
}

#[test]
fn t_sktool_01_a_slanted_shape_can_only_move_and_turn() {
    let empty = Drawing::new();
    let shapes = [
        slot([1.0, 2.0], [25.0, 20.0], 8.0),
        polygon([1.0, 2.0], 3, 10.0, 80.0),
        polygon([1.0, 2.0], 6, 10.0, 80.0),
        polygon([1.0, 2.0], 11, 10.0, 80.0),
    ];
    for tool in shapes {
        let mut drawn = empty.with(tool.clone()).sketch;
        let mut turning = drawn.clone();
        hold_points(&mut turning, 1);
        assert!(!free(&turning).is_empty(), "{tool:?} can still turn");
        hold_points(&mut drawn, 2);
        assert!(free(&drawn).is_empty(), "{tool:?}: {:?}", free(&drawn));
    }
}

#[test]
fn t_sktool_01_a_shape_that_is_drawn_level_or_upright_stays_so() {
    let empty = Drawing::new();
    let shapes = [
        slot([1.0, 2.0], [31.0, 2.0], 8.0),
        slot([1.0, 2.0], [1.0, -28.0], 8.0),
        polygon([1.0, 2.0], 5, 10.0, 90.0),
        polygon([1.0, 2.0], 6, 10.0, 0.0),
        polygon([1.0, 2.0], 6, 10.0, 30.0),
        polygon([1.0, 2.0], 7, 10.0, -180.0),
    ];
    for tool in shapes {
        let mut drawn = empty.with(tool.clone()).sketch;
        hold_points(&mut drawn, 1);
        assert!(free(&drawn).is_empty(), "{tool:?}: {:?}", free(&drawn));
    }
}

#[test]
fn t_sktool_01_a_shape_stays_on_points_that_were_there() {
    let mut drawing = Drawing::new();
    let (_, ends) = drawing.lines(&[[0.0, 0.0], [20.0, 15.0]]);
    let [first, last] = [ends[0], ends[1]].map(SketchPlace::Point);
    let numbers = |tool: &SketchTool| {
        let drawn = drawing.with(tool.clone()).sketch;
        drawn.constraints.iter().filter(|constraint| constraint.rule.number().is_some()).count()
    };
    let slot = |from, to| SketchTool::Slot { from, to, width: 6.0, construction: false };
    assert_eq!(numbers(&slot(first, last)), 1, "its length is that of the line");
    assert_eq!(numbers(&slot(first, At([9.0, 9.0]))), 2);
    assert_eq!(numbers(&slot(At([9.0, 9.0]), last)), 2);

    let mut between = drawing.with(slot(first, last)).sketch;
    let edge = new_curves(&drawing.0, &between);
    hold(&mut between, ConstraintRule::Fixed { point: ends[0], at: [0.0, 0.0] });
    hold(&mut between, ConstraintRule::Fixed { point: ends[1], at: [24.0, 18.0] });
    near(area_of(&settled(&between), &edge), 30.0 * 6.0 + PI * 9.0, "area once the line is longer");

    let around = SketchTool::Polygon { center: last, sides: 6, across: 6.0, angle: 90.0, construction: false };
    let mut around = drawing.with(around).sketch;
    hold_points(&mut around, 2);
    assert!(free(&around).is_empty(), "{:?}", free(&around));
}

#[test]
fn t_sktool_01_a_shape_can_be_of_construction_lines() {
    let empty = Drawing::new();
    let slot = SketchTool::Slot { from: At([0.0, 0.0]), to: At([9.0, 0.0]), width: 4.0, construction: true };
    let polygon = SketchTool::Polygon { center: At([0.0, 0.0]), sides: 5, across: 4.0, angle: 0.0, construction: true };
    for (tool, curves) in [(slot, 4), (polygon, 6)] {
        let drawn = empty.with(tool).sketch;
        let (points, drawn): (Vec<_>, Vec<_>) =
            drawn.entities.iter().partition(|entity| entity.geometry.points().is_empty());
        assert!(points.iter().all(|point| !point.construction), "as those of a construction line");
        assert_eq!(drawn.iter().filter(|curve| curve.construction).count(), curves);
        assert_eq!(drawn.len(), curves);
    }
}

#[test]
fn t_sktool_01_shapes_without_a_size_or_a_place_are_refused() {
    let mut drawing = Drawing::new();
    let (line, _) = drawing.lines(&[[0.0, 0.0], [20.0, 15.0]]);
    let refused = |tool| invalid_field(drawing.refuses(tool));
    assert_eq!(refused(slot([1.0, 1.0], [1.0, 1.0], 8.0)), "to");
    assert_eq!(refused(slot([f64::NAN, 1.0], [1.0, 1.0], 8.0)), "from");
    assert_eq!(refused(slot([0.0, 1.0], [1.0, f64::INFINITY], 8.0)), "to");
    for width in [0.0, -8.0, f64::NAN, f64::INFINITY] {
        assert_eq!(refused(slot([0.0, 0.0], [9.0, 0.0], width)), "width");
        assert_eq!(refused(polygon([0.0, 0.0], 6, width, 0.0)), "across");
    }
    for sides in [0, 2, 51, u32::MAX] {
        assert_eq!(refused(polygon([0.0, 0.0], sides, 10.0, 0.0)), "sides");
    }
    for angle in [f64::NAN, 361.0, f64::NEG_INFINITY] {
        assert_eq!(refused(polygon([0.0, 0.0], 6, 10.0, angle)), "angle");
    }
    let no_point = SketchPlace::Point(line[0]);
    let slot = |from, to| SketchTool::Slot { from, to, width: 6.0, construction: false };
    assert_eq!(refused(slot(no_point, At([9.0, 0.0]))), "from");
    assert_eq!(refused(slot(At([9.0, 0.0]), no_point)), "to");
    let around = SketchTool::Polygon { center: no_point, sides: 6, across: 6.0, angle: 0.0, construction: false };
    assert_eq!(refused(around), "center");
}
