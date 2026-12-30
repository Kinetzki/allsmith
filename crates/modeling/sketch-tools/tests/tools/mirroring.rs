use std::f64::consts::PI;

use allsmith_doc_model::{ConstraintRule, EntityId, SketchGeometry};
use allsmith_sketch_tools::{SketchTool, ToolError};

use crate::common::*;

fn mirror(entities: &[EntityId], line: EntityId) -> SketchTool {
    SketchTool::Mirror { entities: entities.to_vec(), line }
}

/// Half an outline whose ends lie on an upright construction line.
fn half() -> (Drawing, Vec<EntityId>, Vec<EntityId>, EntityId) {
    let mut drawing = Drawing::new();
    let (axis, _) = drawing.lines(&[[0.0, -10.0], [0.0, 50.0]]);
    drawing.construction(axis[0]);
    let (lines, points) = drawing.lines(&[[0.0, 0.0], [20.0, 0.0], [20.0, 30.0], [0.0, 40.0]]);
    (drawing, lines, points, axis[0])
}

#[test]
fn t_sktool_05_points_on_the_line_belong_to_both_sides() {
    let (half, lines, points, axis) = half();
    let whole = half.with(mirror(&lines, axis)).sketch;
    near(area(&whole), 2.0 * (600.0 + 100.0), "area");
    let copies = new_curves(&half.0, &whole);
    assert_eq!(geometry(&whole, copies[0]).unwrap().points()[0], points[0]);
    assert_eq!(geometry(&whole, copies[2]).unwrap().points()[1], points[3]);
}

#[test]
fn t_sktool_05_the_copy_follows_when_the_original_changes() {
    let (half, lines, points, axis) = half();
    let mut whole = half.with(mirror(&lines, axis)).sketch;
    for end in geometry(&whole, axis).unwrap().points() {
        let place = at(&whole, end);
        hold(&mut whole, ConstraintRule::Fixed { point: end, at: place });
    }
    for (point, to) in points.iter().zip([[0.0, 0.0], [30.0, 0.0], [30.0, 30.0], [0.0, 30.0]]) {
        hold(&mut whole, ConstraintRule::Fixed { point: *point, at: to });
    }
    near(area(&settled(&whole)), 1800.0, "area");
}

#[test]
fn t_sktool_05_arcs_and_circles_are_mirrored() {
    let mut drawing = Drawing::new();
    // The axis is slanted.
    let (axis, _) = drawing.lines(&[[0.0, 0.0], [10.0, 10.0]]);
    let (lines, points) = drawing.lines(&[[30.0, 0.0], [50.0, 0.0]]);
    let center = drawing.point([40.0, 0.0]);
    let arc = drawing.arc(center, points[1], points[0]);
    let circle = drawing.circle([40.0, 4.0], 2.0);
    let drawn = drawing.with(mirror(&[lines[0], arc, circle], axis[0])).sketch;
    let copies = new_curves(&drawing.0, &drawn);
    same_places(&ends(&drawn, copies[0]), &[[0.0, 30.0], [0.0, 50.0]]);
    // The half disc lay above its line, now it lies to the right of it.
    near(area_of(&drawn, &copies[..2]), PI * 50.0, "area of the half disc");
    let SketchGeometry::Arc { center, start, end } = *geometry(&drawn, copies[1]).unwrap() else { panic!() };
    same_places(&[at(&drawn, center), at(&drawn, start), at(&drawn, end)], &[[0.0, 40.0], [0.0, 30.0], [0.0, 50.0]]);
    near(at(&drawn, start)[1], 30.0, "it runs counter-clockwise from below");
    let mut larger = drawn.clone();
    hold(&mut larger, ConstraintRule::Radius { curve: circle, value: 3.0 });
    near(radius_of(&settled(&larger), copies[2]), 3.0, "the copied circle follows");
}

#[test]
fn t_sktool_05_construction_and_single_points_are_kept() {
    let (mut half, lines, _, axis) = half();
    half.construction(lines[1]);
    let place = half.point([7.0, 7.0]);
    let known = half.0.entities.len();
    let drawn = half.with(mirror(&[lines[1], place], axis)).sketch;
    assert_eq!(new_curves(&half.0, &drawn), []);
    let copies = &drawn.entities[known..];
    let places = copies.iter().filter_map(|entity| match entity.geometry {
        SketchGeometry::Point { at } => Some(at),
        _ => None,
    });
    same_places(&places.collect::<Vec<_>>(), &[[-20.0, 0.0], [-20.0, 30.0], [-7.0, 7.0]]);
}

#[test]
fn t_sktool_05_what_cannot_be_mirrored_is_refused() {
    let (mut half, lines, points, axis) = half();
    let circle = half.circle([0.0, 20.0], 3.0);
    let field = |tool| match half.refuses(tool) {
        ToolError::Invalid { field, .. } => field,
        other => panic!("{other:?}"),
    };
    assert_eq!(field(mirror(&lines, points[0])), "line");
    assert_eq!(field(mirror(&lines, circle)), "line");
    assert_eq!(field(mirror(&lines, EntityId::new())), "line");
    assert_eq!(field(mirror(&[], axis)), "entities");
    assert_eq!(field(mirror(&[lines[0], axis], axis)), "entities");
    assert_eq!(field(mirror(&[lines[0], EntityId::new()], axis)), "entities");
    assert_eq!(field(mirror(&[points[0], circle], axis)), "entities", "both lie on the line already");
}
