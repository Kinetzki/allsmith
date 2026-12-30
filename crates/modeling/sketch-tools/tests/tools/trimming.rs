use std::f64::consts::PI;

use allsmith_doc_model::{ConstraintRule, EntityId, Point2};
use allsmith_sketch_tools::{SketchTool, ToolError};

use crate::common::*;

fn trim(curve: EntityId, at: Point2) -> SketchTool {
    SketchTool::Trim { curve, at }
}

/// A level line from 0 to 30 that two upright ones cross at 10 and 20.
fn ladder() -> (Drawing, EntityId, [EntityId; 2], [Vec<EntityId>; 2]) {
    let mut drawing = Drawing::new();
    let (level, _) = drawing.lines(&[[0.0, 0.0], [30.0, 0.0]]);
    let [(first, first_ends), (last, last_ends)] = [10.0, 20.0].map(|x| drawing.lines(&[[x, -5.0], [x, 5.0]]));
    (drawing, level[0], [first[0], last[0]], [first_ends, last_ends])
}

#[test]
fn t_sktool_03_the_end_of_a_line_goes_up_to_the_next_line() {
    let (ladder, level, _, [first, last]) = ladder();
    for (click, left, moved, follows) in [
        ([25.0, 0.1], [[0.0, 0.0], [20.0, 0.0]], &last, [[0.0, 0.0], [23.0, 0.0]]),
        ([1.0, -0.1], [[10.0, 0.0], [30.0, 0.0]], &first, [[13.0, 0.0], [30.0, 0.0]]),
    ] {
        let mut trimmed = ladder.with(trim(level, click)).sketch;
        assert_eq!(ends(&trimmed, level), left);
        // The new end stays on the line that cut it off.
        hold(&mut trimmed, ConstraintRule::Horizontal { line: level });
        for point in moved {
            let [x, y] = at(&trimmed, *point);
            hold(&mut trimmed, ConstraintRule::Fixed { point: *point, at: [x + 3.0, y] });
        }
        let trimmed = settled(&trimmed);
        let is_free_end = |place: &Point2| left.contains(place);
        for (end, expected) in ends(&trimmed, level).into_iter().zip(follows) {
            near(end[0], expected[0], if is_free_end(&expected) { "free end" } else { "cut end" });
        }
    }
}

#[test]
fn an_edge_of_the_body_cuts_other_curves_and_is_not_trimmed_itself() {
    let (mut ladder, level, [upright, _], _) = ladder();
    ladder.follow(upright);
    assert_eq!(ladder.refuses(trim(upright, [10.0, 1.0])), ToolError::FollowsEdge);
    let trimmed = ladder.with(trim(level, [1.0, -0.1])).sketch;
    assert_eq!(ends(&trimmed, level), [[10.0, 0.0], [30.0, 0.0]]);
}

#[test]
fn t_sktool_03_a_piece_in_the_middle_leaves_two() {
    let (ladder, level, ..) = ladder();
    let trimmed = ladder.with(trim(level, [15.0, 0.0])).sketch;
    let rest = new_curves(&ladder.0, &trimmed);
    assert_eq!(rest.len(), 1);
    assert_eq!(ends(&trimmed, level), [[0.0, 0.0], [10.0, 0.0]]);
    assert_eq!(ends(&trimmed, rest[0]), [[20.0, 0.0], [30.0, 0.0]]);
}

#[test]
fn t_sktool_03_two_pieces_of_a_line_stay_in_one_line() {
    let (ladder, level, ..) = ladder();
    let mut trimmed = ladder.with(trim(level, [15.0, 0.0])).sketch;
    let rest = new_curves(&ladder.0, &trimmed)[0];
    let [first, last] = [0, 1].map(|index| ladder.0.entities[index].id);
    hold(&mut trimmed, ConstraintRule::Fixed { point: first, at: [0.0, 0.0] });
    hold(&mut trimmed, ConstraintRule::Fixed { point: last, at: [30.0, 3.0] });
    let trimmed = settled(&trimmed);
    for [x, y] in ends(&trimmed, level).into_iter().chain(ends(&trimmed, rest)) {
        near(y, x / 10.0, "height");
    }
}

#[test]
fn t_sktool_03_a_circle_becomes_an_arc_with_its_rules() {
    let radius = |curve| ConstraintRule::Radius { curve, value: 10.0 };
    let diameter = |curve| ConstraintRule::Diameter { curve, value: 20.0 };
    for (rule, larger) in [(&radius as &dyn Fn(EntityId) -> ConstraintRule, 12.0), (&diameter, 24.0)] {
        let mut drawing = Drawing::new();
        let circle = drawing.circle([0.0, 0.0], 10.0);
        let (line, _) = drawing.lines(&[[-20.0, 6.0], [20.0, 6.0]]);
        let size = drawing.rule(rule(circle));
        let below = drawing.with(trim(circle, [0.0, 10.0]));
        let above = drawing.with(trim(circle, [0.0, -10.0]));
        assert_eq!((below.dropped, above.dropped), (vec![], vec![]));
        for (trimmed, start, end) in [(&below.sketch, -8.0, 8.0), (&above.sketch, 8.0, -8.0)] {
            assert!(geometry(trimmed, circle).is_none());
            let arc = new_curves(&drawing.0, trimmed)[0];
            let [from, to] = ends(trimmed, arc);
            near(gap(from, [start, 6.0]), 0.0, "start");
            near(gap(to, [end, 6.0]), 0.0, "end");
            let larger = resized(trimmed, &[(size, larger)]);
            near(radius_of(&larger, arc), 12.0, "radius");
            near(ends(&larger, line[0])[0][1], ends(&larger, arc)[0][1], "its ends stay on the line");
        }
    }
}

#[test]
fn t_sktool_03_arcs_are_trimmed_at_an_end_and_in_the_middle() {
    let mut drawing = Drawing::new();
    let [center, start, end] = [[0.0, 0.0], [10.0, 0.0], [-10.0, 0.0]].map(|at| drawing.point(at));
    let arc = drawing.arc(center, start, end);
    drawing.lines(&[[6.0, 0.0], [6.0, 20.0]]);
    drawing.lines(&[[-6.0, 0.0], [-6.0, 20.0]]);
    let shorter = drawing.with(trim(arc, [9.0, 3.0])).sketch;
    same_places(&ends(&shorter, arc), &[[6.0, 8.0], [-10.0, 0.0]]);
    let shorter = drawing.with(trim(arc, [-9.0, 3.0])).sketch;
    same_places(&ends(&shorter, arc), &[[10.0, 0.0], [-6.0, 8.0]]);

    let divided = drawing.with(trim(arc, [0.0, 10.0])).sketch;
    let rest = new_curves(&drawing.0, &divided)[0];
    same_places(&ends(&divided, arc), &[[10.0, 0.0], [6.0, 8.0]]);
    same_places(&ends(&divided, rest), &[[-6.0, 8.0], [-10.0, 0.0]]);
    let mut larger = divided;
    hold(&mut larger, ConstraintRule::Radius { curve: rest, value: 12.0 });
    near(radius_of(&settled(&larger), arc), 12.0, "both pieces have one radius");
}

#[test]
fn t_sktool_03_without_a_crossing_all_of_it_goes() {
    let mut drawing = Drawing::new();
    let (lines, points) = drawing.lines(&[[0.0, 0.0], [10.0, 0.0], [10.0, 10.0]]);
    let circle = drawing.circle([40.0, 40.0], 3.0);
    let center = drawing.0.entities.iter().rev().nth(1).unwrap().id;
    let trimmed = drawing.with(trim(lines[0], [5.0, 0.0])).sketch;
    assert!(geometry(&trimmed, lines[0]).is_none() && geometry(&trimmed, points[0]).is_none());
    assert!(geometry(&trimmed, points[1]).is_some(), "the other line still needs its point");
    let trimmed = drawing.with(trim(circle, [43.0, 40.0])).sketch;
    assert!(geometry(&trimmed, circle).is_none() && geometry(&trimmed, center).is_none());
}

#[test]
fn t_sktool_03_a_circle_that_is_only_touched_goes_entirely() {
    let mut drawing = Drawing::new();
    let circle = drawing.circle([0.0, 0.0], 10.0);
    drawing.lines(&[[-20.0, 10.0], [20.0, 10.0]]);
    assert!(geometry(&drawing.with(trim(circle, [0.0, -10.0])).sketch, circle).is_none());
}

#[test]
fn t_sktool_03_rules_that_lose_their_point_go_and_are_named() {
    let (mut ladder, level, ..) = ladder();
    let [start, end] = [0, 1].map(|index| ladder.0.entities[index].id);
    let length = ladder.rule(ConstraintRule::Distance { a: start, b: end, value: 30.0 });
    let flat = ladder.rule(ConstraintRule::Horizontal { line: level });
    let trimmed = ladder.with(trim(level, [25.0, 0.0]));
    assert_eq!(trimmed.dropped, [length]);
    assert!(geometry(&trimmed.sketch, end).is_none());
    assert!(trimmed.sketch.constraints.iter().any(|constraint| constraint.id == flat));
}

#[test]
fn t_sktool_03_a_corner_that_others_need_stays_on_the_shortened_line() {
    let mut drawing = Drawing::new();
    let (lines, points) = drawing.lines(&[[0.0, 0.0], [30.0, 0.0], [30.0, 10.0]]);
    drawing.lines(&[[20.0, -5.0], [20.0, 5.0]]);
    let mut trimmed = drawing.with(trim(lines[0], [25.0, 0.0])).sketch;
    assert_eq!(ends(&trimmed, lines[0]), [[0.0, 0.0], [20.0, 0.0]]);
    hold(&mut trimmed, ConstraintRule::Fixed { point: points[0], at: [0.0, 0.0] });
    hold(&mut trimmed, ConstraintRule::Fixed { point: points[1], at: [30.0, 3.0] });
    let trimmed = settled(&trimmed);
    let [_, [x, y]] = ends(&trimmed, lines[0]);
    near(y, x / 10.0, "the line still leads to the corner");
}

#[test]
fn t_sktool_03_a_line_that_ends_there_shares_its_point() {
    let mut drawing = Drawing::new();
    let (lines, _) = drawing.lines(&[[0.0, 0.0], [30.0, 0.0]]);
    let (other, points) = drawing.lines(&[[10.0, 0.0], [10.0, 10.0]]);
    drawing.rule(ConstraintRule::PointOn { point: points[0], curve: lines[0] });
    let trimmed = drawing.with(trim(lines[0], [20.0, 0.0]));
    assert_eq!(trimmed.dropped, [], "a point is on a line that ends in it anyway");
    assert!(trimmed.sketch.constraints.is_empty());
    let ends_in = |curve| geometry(&trimmed.sketch, curve).unwrap().points();
    assert_eq!(ends_in(lines[0])[1], ends_in(other[0])[0]);
}

#[test]
fn t_sktool_03_construction_lines_only_cut_each_other() {
    let (mut ladder, level, [first, _], _) = ladder();
    ladder.construction(first);
    assert_eq!(ends(&ladder.with(trim(level, [15.0, 0.0])).sketch, level), [[20.0, 0.0], [30.0, 0.0]]);
    ladder.construction(level);
    let trimmed = ladder.with(trim(level, [15.0, 0.0])).sketch;
    assert_eq!(ends(&trimmed, level), [[0.0, 0.0], [10.0, 0.0]]);
    assert_eq!(new_curves(&ladder.0, &trimmed), [], "the other piece is construction too");
}

#[test]
fn t_sktool_03_trimming_all_that_sticks_out_leaves_an_outline() {
    // Four lines that cross like a hash sign, and a circle over one corner of the square between them.
    let mut drawing = Drawing::new();
    let sides = [
        [[-5.0, 0.0], [25.0, 0.0]],
        [[20.0, -5.0], [20.0, 25.0]],
        [[-5.0, 20.0], [25.0, 20.0]],
        [[0.0, -5.0], [0.0, 25.0]],
    ];
    let lines = sides.map(|side| drawing.lines(&side).0[0]);
    let circle = drawing.circle([20.0, 20.0], 6.0);
    let mut clicks = vec![(circle, [24.0, 24.0])];
    for (line, [from, to]) in lines.into_iter().zip(sides) {
        clicks.extend([(line, from), (line, to)]);
    }
    clicks.extend([(lines[1], [20.0, 18.0]), (lines[2], [18.0, 20.0])]);
    for (curve, at) in clicks {
        let trimmed = drawing.with(trim(curve, at));
        drawing = Drawing(trimmed.sketch);
    }
    near(area(&drawing.0), 400.0 - PI * 9.0, "area");
}

#[test]
fn t_sktool_03_only_curves_can_be_trimmed() {
    let (ladder, _, _, [points, _]) = ladder();
    assert_eq!(ladder.refuses(trim(points[0], [0.0, 0.0])), ToolError::NothingToTrim);
    assert_eq!(ladder.refuses(trim(EntityId::new(), [0.0, 0.0])), ToolError::NothingToTrim);
}
