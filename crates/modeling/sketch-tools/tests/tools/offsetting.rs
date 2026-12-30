use std::f64::consts::PI;

use allsmith_doc_model::{ConstraintRule, EntityId, Point2};
use allsmith_sketch_outline::{Loop, Region, outline as outline_of};
use allsmith_sketch_tools::{SketchPlace, SketchTool, ToolError, outline_offset};

use crate::common::*;

fn offset(curves: &[EntityId], distance: f64) -> SketchTool {
    SketchTool::Offset { curves: curves.to_vec(), distance, closed: false }
}

fn wall(curves: &[EntityId], distance: f64) -> SketchTool {
    SketchTool::Offset { curves: curves.to_vec(), distance, closed: true }
}

const RECTANGLE: [Point2; 4] = [[0.0, 0.0], [40.0, 0.0], [40.0, 20.0], [0.0, 20.0]];

/// The area inside the copy, as it is drawn and when its distance is half as large again.
#[track_caller]
fn areas(drawing: &Drawing, curves: &[EntityId], distance: f64) -> [f64; 2] {
    let drawn = drawing.with(offset(curves, distance)).sketch;
    let copy = new_curves(&drawing.0, &drawn);
    assert_eq!(copy.len(), curves.len());
    let larger = resized(&drawn, &[(size(&drawing.0, &drawn, distance.abs()), distance.abs() * 1.5)]);
    [area_of(&drawn, &copy), area_of(&larger, &copy)]
}

#[test]
fn t_sktool_04_a_rectangle_keeps_its_sharp_corners() {
    for clockwise in [false, true] {
        let mut drawing = Drawing::new();
        let mut places = RECTANGLE;
        if clockwise {
            places.reverse();
        }
        let (lines, _) = drawing.outline(&places);
        drawing.pin();
        let [outside, further] = areas(&drawing, &lines, 2.0);
        near(outside, 44.0 * 24.0, "outside");
        near(further, 46.0 * 26.0, "further outside");
        let [inside, deeper] = areas(&drawing, &lines, -2.0);
        near(inside, 36.0 * 16.0, "inside");
        near(deeper, 34.0 * 14.0, "deeper inside");
    }
}

#[test]
fn a_copy_beside_edges_of_the_body_follows_none_itself() {
    let mut drawing = Drawing::new();
    let (lines, _) = drawing.outline(&RECTANGLE);
    lines.iter().for_each(|line| drawing.follow(*line));
    let drawn = drawing.with(offset(&lines, 2.0)).sketch;
    assert_eq!(drawn.followers().map(|(curve, _)| curve.id).collect::<Vec<_>>(), lines);
    near(area_of(&drawn, &new_curves(&drawing.0, &drawn)), 44.0 * 24.0, "outside");
}

#[test]
fn t_sktool_04_corners_that_point_inwards_are_kept_too() {
    let mut drawing = Drawing::new();
    let (lines, _) = drawing.outline(&[[0.0, 0.0], [40.0, 0.0], [40.0, 10.0], [10.0, 10.0], [10.0, 30.0], [0.0, 30.0]]);
    drawing.pin();
    // Every corner of 90° adds a square, and the one that points inwards takes one away.
    let expected = |by: f64| 600.0 + 140.0 * by + 4.0 * by * by;
    let [near_by, further] = areas(&drawing, &lines, 2.0);
    near(near_by, expected(2.0), "outside");
    near(further, expected(3.0), "further outside");
    let [inside, deeper] = areas(&drawing, &lines, -2.0);
    near(inside, expected(-2.0), "inside");
    near(deeper, expected(-3.0), "deeper inside");
}

#[test]
fn t_sktool_04_arcs_that_run_on_smoothly_stay_arcs() {
    let empty = Drawing::new();
    let [from, to] = [[3.0, 1.0], [27.0, 19.0]].map(SketchPlace::At);
    let slot = SketchTool::Slot { from, to, width: 12.0, construction: false };
    let mut drawing = Drawing(empty.with(slot).sketch);
    let curves = new_curves(&empty.0, &drawing.0);
    drawing.pin();
    let expected = |width: f64| 30.0 * width + PI * width * width / 4.0;
    let [outside, further] = areas(&drawing, &curves, 2.0);
    near(outside, expected(16.0), "outside");
    near(further, expected(18.0), "further outside");
    let [inside, deeper] = areas(&drawing, &curves, -2.0);
    near(inside, expected(8.0), "inside");
    near(deeper, expected(6.0), "deeper inside");
}

#[test]
fn t_sktool_04_an_arc_that_ends_in_sharp_corners_is_made_longer_or_shorter() {
    let mut drawing = Drawing::new();
    let (lines, points) = drawing.lines(&[[-20.0, 0.0], [20.0, 0.0]]);
    let center = drawing.point([0.0, 0.0]);
    let curves = [lines[0], drawing.arc(center, points[1], points[0])];
    drawing.pin();
    // A disc of radius r that is cut off h below its centre.
    let expected = |by: f64| {
        let (r, h) = (20.0 + by, by);
        r * r * (PI / 2.0 + (h / r).asin()) + h * (r * r - h * h).sqrt()
    };
    let [outside, further] = areas(&drawing, &curves, 2.0);
    near(outside, expected(2.0), "outside");
    near(further, expected(3.0), "further outside");
    let [inside, deeper] = areas(&drawing, &curves, -2.0);
    near(inside, expected(-2.0), "inside");
    near(deeper, expected(-3.0), "deeper inside");
}

#[test]
fn t_sktool_04_an_open_chain_becomes_a_wall() {
    let mut drawing = Drawing::new();
    let (lines, _) = drawing.lines(&[[0.0, 20.0], [0.0, 0.0], [40.0, 0.0], [40.0, 20.0]]);
    drawing.pin();
    // To the left is inside of this trough.
    for (curves, by, outer, inner) in [
        ([lines[0], lines[1], lines[2]], 2.0, 40.0 * 20.0, 36.0 * 18.0),
        ([lines[0], lines[1], lines[2]], -2.0, 44.0 * 22.0, 40.0 * 20.0),
        ([lines[2], lines[1], lines[0]], 2.0, 44.0 * 22.0, 40.0 * 20.0),
        ([lines[2], lines[0], lines[1]], -2.0, 40.0 * 20.0, 36.0 * 18.0),
    ] {
        let drawn = drawing.with(wall(&curves, by)).sketch;
        near(area(&drawn), outer - inner, "area of the wall");
        let thicker = resized(&drawn, &[(size(&drawing.0, &drawn, 2.0), 3.0)]);
        let thicker_area = if outer > 40.0 * 20.0 { 46.0 * 23.0 - 800.0 } else { 800.0 - 34.0 * 17.0 };
        near(area(&thicker), thicker_area, "area of a thicker wall");
    }
}

#[test]
fn t_sktool_04_a_chain_runs_on_from_the_first_chosen_curve() {
    let mut drawing = Drawing::new();
    let (lines, points) = drawing.lines(&[[0.0, 0.0], [20.0, 0.0]]);
    let [center, end] = [[20.0, 10.0], [30.0, 10.0]].map(|at| drawing.point(at));
    let arc = drawing.arc(center, points[1], end);
    let height = |curves: &[EntityId]| {
        let drawn = drawing.with(offset(curves, 3.0)).sketch;
        let copy = new_curves(&drawing.0, &drawn);
        let line = copy.iter().find(|curve| geometry(&drawn, **curve).unwrap().points().len() == 2).unwrap();
        let arc = copy.iter().find(|curve| *curve != line).unwrap();
        (ends(&drawn, *line)[0][1], radius_of(&drawn, *arc))
    };
    assert_eq!(height(&[lines[0], arc]), (3.0, 7.0));
    assert_eq!(height(&[arc, lines[0]]), (-3.0, 13.0));
}

#[test]
fn t_sktool_04_a_circle_is_drawn_again_around_its_centre() {
    let mut drawing = Drawing::new();
    let circle = drawing.circle([5.0, 5.0], 10.0);
    let radius = drawing.rule(ConstraintRule::Radius { curve: circle, value: 10.0 });
    for (by, larger, with_other_distance) in [(2.0, 12.0, 13.0), (-2.0, 8.0, 7.0), (30.0, 40.0, 55.0)] {
        let drawn = drawing.with(offset(&[circle], by)).sketch;
        let copy = new_curves(&drawing.0, &drawn)[0];
        near(radius_of(&drawn, copy), larger, "radius");
        let distance = size(&drawing.0, &drawn, by.abs());
        near(radius_of(&resized(&drawn, &[(distance, by.abs() * 1.5)]), copy), with_other_distance, "other distance");
        near(radius_of(&resized(&drawn, &[(radius, 11.0)]), copy), larger + 1.0, "it follows the original");
    }
}

#[test]
fn t_sktool_04_the_copy_follows_its_original() {
    let mut drawing = Drawing::new();
    let (lines, points) = drawing.outline(&RECTANGLE);
    let drawn = drawing.with(offset(&lines, 2.0)).sketch;
    let mut stretched = drawn.clone();
    for (point, to) in points.iter().zip([[0.0, 0.0], [60.0, 0.0], [60.0, 30.0], [0.0, 30.0]]) {
        hold(&mut stretched, ConstraintRule::Fixed { point: *point, at: to });
    }
    near(area_of(&settled(&stretched), &new_curves(&drawing.0, &drawn)), 64.0 * 34.0, "area");
}

#[test]
fn t_sktool_04_construction_stays_construction() {
    let mut drawing = Drawing::new();
    let (lines, _) = drawing.outline(&RECTANGLE);
    drawing.construction(lines[2]);
    let drawn = drawing.with(offset(&lines, 2.0)).sketch;
    assert_eq!(new_curves(&drawing.0, &drawn).len(), 3);
}

#[test]
fn t_sktool_04_too_far_is_refused_with_the_largest_that_fits() {
    let mut drawing = Drawing::new();
    let (lines, _) = drawing.outline(&RECTANGLE);
    let circle = drawing.circle([90.0, 0.0], 10.0);
    for (curves, distance) in [(&lines[..], -10.0), (&lines[..], -500.0), (&[circle][..], -10.0)] {
        match drawing.refuses(offset(curves, distance)) {
            ToolError::TooLarge { at_most } if curves == [circle] => near_by(at_most, 10.0),
            // In the middle of a short side.
            ToolError::TooNarrow { at: [x, y], at_most } if [0.0, 40.0].contains(&x) && y == 10.0 => {
                near_by(at_most, 10.0);
            }
            other => panic!("{other:?}"),
        }
    }
    drawing.with(offset(&lines, -9.9));
}

#[track_caller]
fn near_by(at_most: f64, expected: f64) {
    assert!((at_most - expected).abs() < 1e-3, "{at_most} instead of {expected}");
}

/// An L whose inner corner is rounded by 1 mm and one of whose outer corners is cut off by 2 mm.
fn l_with_a_small_arc() -> (Drawing, Vec<EntityId>) {
    let mut drawing = Drawing::new();
    let places = [[0.0, 0.0], [38.0, 0.0], [40.0, 2.0], [40.0, 10.0], [11.0, 10.0]];
    let (mut curves, points) = drawing.lines(&places);
    let (more, others) = drawing.lines(&[[10.0, 11.0], [10.0, 30.0], [0.0, 30.0]]);
    let center = drawing.point([11.0, 11.0]);
    curves.push(drawing.arc(center, others[0], points[4]));
    curves.extend(more);
    curves.push(drawing.line(others[2], points[0]));
    drawing.pin();
    (drawing, curves)
}

#[test]
fn t_sktool_04_what_gets_shorter_until_nothing_is_left_of_it_goes() {
    let (drawing, curves) = l_with_a_small_arc();
    let copy_at = |distance: f64| {
        let drawn = drawing.with(offset(&curves, distance)).sketch;
        let copy = new_curves(&drawing.0, &drawn);
        let larger = resized(&drawn, &[(size(&drawing.0, &drawn, distance.abs()), distance.abs() * 1.2)]);
        (copy.len(), area_of(&drawn, &copy), area_of(&larger, &copy))
    };
    // Like that of an L with sharp corners, without what is missing at the corner that is cut off: a triangle whose
    // height becomes smaller by 0.414 mm for each millimetre outwards.
    let sharp = |by: f64| 600.0 + 140.0 * by + 4.0 * by * by;
    let cut_off = |by: f64| (2f64.sqrt() + by * (2f64.sqrt() - 1.0)).powi(2);
    let rounded = |by: f64| (1.0 - by).powi(2) * (1.0 - PI / 4.0);
    let expected = |by: f64| sharp(by) - cut_off(by) + if by < 1.0 { rounded(by) } else { 0.0 };
    for (by, count) in [(0.5, 8), (3.0, 7), (-1.5, 8)] {
        let (curves, area, larger) = copy_at(by);
        assert_eq!(curves, count, "curves at {by}");
        near(area, expected(by), "area");
        near(larger, expected(by * 1.2), "area with another distance");
    }
    // The corner that is cut off becomes sharp 3.41 mm further in.
    let (curves, area, larger) = copy_at(-3.5);
    assert_eq!(curves, 7);
    near(area, sharp(-3.5) + rounded(-3.5), "area");
    near(larger, sharp(-4.2) + rounded(-4.2), "area with another distance");
}

#[test]
fn t_sktool_04_a_wall_along_an_open_chain_loses_its_small_arc_too() {
    let mut drawing = Drawing::new();
    let (before, points) = drawing.lines(&[[0.0, 20.0], [0.0, 1.0]]);
    let (after, others) = drawing.lines(&[[1.0, 0.0], [30.0, 0.0]]);
    let center = drawing.point([1.0, 1.0]);
    let curves = [before[0], drawing.arc(center, points[1], others[0]), after[0]];
    drawing.pin();
    let corner = 1.0 - PI / 4.0;
    let inside = drawing.with(wall(&curves, 2.0)).sketch;
    near(area(&inside), 20.0 * 30.0 - corner - 18.0 * 28.0, "area of the wall");
    // Its last line would be gone.
    let refused = drawing.refuses(wall(&curves, 20.5));
    assert!(matches!(refused, ToolError::TooNarrow { at_most, .. } if (19.9..20.1).contains(&at_most)), "{refused:?}");
}

#[test]
fn t_sktool_04_a_notch_that_would_close_is_refused_with_its_place() {
    let mut drawing = Drawing::new();
    let notch = [[0.0, 0.0], [40.0, 0.0], [40.0, 20.0], [22.0, 20.0], [22.0, 15.0], [18.0, 15.0], [18.0, 20.0]];
    let (lines, _) = drawing.outline(&[&notch[..], &[[0.0, 20.0]]].concat());
    drawing.with(offset(&lines, 1.9));
    for by in [2.0, 3.0] {
        match drawing.refuses(offset(&lines, by)) {
            ToolError::TooNarrow { at, at_most } => {
                near(gap(at, [20.0, 15.0]), 0.0, "place");
                near_by(at_most, 2.0);
            }
            other => panic!("{other:?}"),
        }
    }
}

#[test]
fn a_bare_outline_is_offset_like_a_drawn_one() {
    let bare = |drawing: &Drawing| -> Loop { outline_of(&drawing.0).unwrap().edge };
    let area = |outline: &Loop| Region::new(outline, &[]).area();
    let (drawing, curves) = l_with_a_small_arc();
    for by in [0.5, 3.0, -1.5, -3.5] {
        let copy = outline_offset(&bare(&drawing), by).unwrap();
        let drawn = drawing.with(offset(&curves, by)).sketch;
        near(area(&copy), area_of(&drawn, &new_curves(&drawing.0, &drawn)), "area");
    }
    assert!(matches!(outline_offset(&bare(&drawing), -6.0), Err(ToolError::TooNarrow { .. })));
    let mut circle = Drawing::new();
    circle.circle([3.0, 4.0], 10.0);
    near(area(&outline_offset(&bare(&circle), 2.0).unwrap()), 144.0 * PI, "area of a circle");
    near(area(&outline_offset(&bare(&circle), -2.0).unwrap()), 64.0 * PI, "area of a circle");
    assert!(matches!(outline_offset(&bare(&circle), -10.0), Err(ToolError::TooLarge { .. })));
}

#[test]
fn t_sktool_04_a_copy_that_would_cross_itself_is_refused() {
    // Its waist is 4 mm wide.
    let mut drawing = Drawing::new();
    let (lines, _) = drawing.outline(&[[0.0, 0.0], [20.0, 8.0], [40.0, 0.0], [40.0, 20.0], [20.0, 12.0], [0.0, 20.0]]);
    drawing.with(offset(&lines, -1.5));
    assert!(matches!(drawing.refuses(offset(&lines, -2.5)), ToolError::Crosses { .. }));

    // A hook that comes back to 3 mm beside its start.
    let mut drawing = Drawing::new();
    let (lines, _) = drawing.lines(&[[0.0, 0.0], [30.0, 0.0], [30.0, 20.0], [15.0, 20.0], [15.0, 3.0]]);
    drawing.with(wall(&lines, 2.0));
    assert!(matches!(drawing.refuses(wall(&lines, 4.0)), ToolError::Crosses { .. }));
    assert!(matches!(drawing.refuses(offset(&lines, 4.0)), ToolError::Crosses { .. }));
}

#[test]
fn t_sktool_04_only_one_chain_is_taken() {
    let mut drawing = Drawing::new();
    let (lines, points) = drawing.lines(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [20.0, 10.0]]);
    let away = drawing.point([20.0, 0.0]);
    let branch = drawing.line(points[1], away);
    let circle = drawing.circle([90.0, 0.0], 10.0);
    for curves in [
        &[][..],
        &[points[0]],
        &[EntityId::new()],
        &[lines[0], lines[2]],
        &[lines[0], lines[1], branch],
        &[lines[0], circle],
    ] {
        assert_eq!(drawing.refuses(offset(curves, 1.0)), ToolError::NotOneChain);
    }
    let twice = drawing.with(offset(&[lines[0], lines[1], lines[0]], 1.0)).sketch;
    assert_eq!(new_curves(&drawing.0, &twice).len(), 2);
    for distance in [0.0, f64::NAN, f64::INFINITY, 1e9] {
        let refused = drawing.refuses(offset(&lines, distance));
        assert!(matches!(refused, ToolError::Invalid { field: "distance", .. }), "{refused:?}");
    }
    let (closed, _) = drawing.outline(&[[0.0, 50.0], [9.0, 50.0], [9.0, 59.0]]);
    assert!(matches!(drawing.refuses(wall(&closed, 1.0)), ToolError::Invalid { field: "closed", .. }));
    assert!(matches!(drawing.refuses(wall(&[circle], 1.0)), ToolError::Invalid { field: "closed", .. }));
}
