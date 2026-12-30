//! Curves that follow edges of the body. Where they lie is given, and everything else has to fit.

use allsmith_doc_model::{ConstraintRule as Rule, EntityId, Point2, ShapeKind, ShapeRef};
use allsmith_sketch_solver::{Edges, SketchError, SolvedSketch, solve, solve_on_edges};

use crate::common::*;

/// Lets curves follow some edge, as the rebuilder hands them over: they already lie where that edge is.
fn follow(d: &mut Drawing, curves: &[EntityId]) {
    let edge = ShapeRef { kind: ShapeKind::Edge, name: "box/cap/end|box/side/1".to_owned(), neighbors: vec![] };
    for entity in d.sketch.entities.iter_mut().filter(|entity| curves.contains(&entity.id)) {
        entity.follows = Some(edge.clone());
    }
}

/// Two edges with a common corner.
struct Corner {
    points: [P; 3],
    level: EntityId,
    upright: EntityId,
}

fn corner(d: &mut Drawing, places: [Point2; 3]) -> Corner {
    let points = places.map(|[x, y]| d.point(x, y));
    let [level, upright] = [d.line(points[0], points[1]), d.line(points[1], points[2])];
    follow(d, &[level, upright]);
    Corner { points, level, upright }
}

const PLACES: [Point2; 3] = [[0.0, 0.0], [30.0, 0.0], [30.0, 20.0]];

/// The sketch after the body has changed. What is stored then stays as it is.
fn on_edges(d: &Drawing, points: &[(P, Point2)], circle_radii: &[(EntityId, f64)]) -> SolvedSketch {
    let edges =
        Edges { points: points.iter().copied().collect(), circle_radii: circle_radii.iter().copied().collect() };
    let solved = solve_on_edges(&d.sketch, &[], &edges).unwrap_or_else(|error| panic!("{error:?}"));
    assert_eq!(solve(&d.stored(&solved), &[]).as_ref(), Ok(&solved), "solved again");
    solved
}

#[test]
fn t_sketch_22_own_lines_follow_the_edges_that_they_are_tied_to_and_keep_their_side() {
    let mut d = Drawing::new();
    let Corner { points, level, upright } = corner(&mut d, PLACES);
    let (own, start, end) = d.segment([3.0, 5.0], [30.0, 5.0]);
    d.rule(Rule::Parallel { a: level, b: own });
    d.rule(Rule::Distance { a: start, b: level, value: 5.0 });
    d.rule(Rule::HorizontalDistance { a: points[0], b: start, value: 3.0 });
    d.rule(Rule::PointOn { point: end, curve: upright });
    let solved = d.solved();
    assert_eq!((solved.points[&start], solved.points[&end]), ([3.0, 5.0], [30.0, 5.0]));
    assert_eq!(solved.under_constrained, []);

    // Farther than the line is from the edge.
    let by_fifty_mm = [
        ("aside", [[50.0, 0.0], [80.0, 0.0], [80.0, 20.0]], [[53.0, 5.0], [80.0, 5.0]]),
        ("up", [[0.0, 50.0], [30.0, 50.0], [30.0, 70.0]], [[3.0, 55.0], [30.0, 55.0]]),
        ("down", [[0.0, -50.0], [30.0, -50.0], [30.0, -30.0]], [[3.0, -45.0], [30.0, -45.0]]),
        ("by as much as the rule says, twice", [[0.0, 10.0], [30.0, 10.0], [30.0, 30.0]], [[3.0, 15.0], [30.0, 15.0]]),
        ("apart", [[0.0, 0.0], [80.0, 0.0], [80.0, 70.0]], [[3.0, 5.0], [80.0, 5.0]]),
    ];
    for (how, places, expected) in by_fifty_mm {
        let edges: Vec<_> = points.into_iter().zip(places).collect();
        let solved = on_edges(&d, &edges, &[]);
        assert_eq!(points.map(|point| solved.points[&point]), places, "{how}: exactly where the edges are");
        for (point, expected) in [start, end].into_iter().zip(expected) {
            assert!(gap(solved.points[&point], expected) < 1e-6, "{how}: {:?}", solved.points[&point]);
        }
    }
}

#[test]
fn t_sketch_22_a_rule_that_contradicts_the_edges_is_named() {
    let conflict = |d: &Drawing| match solve(&d.sketch, &[]) {
        Err(error @ SketchError::Conflict { .. }) => (d.conflict(), error.to_string()),
        other => panic!("expected a conflict, got {other:?}"),
    };
    let mut d = Drawing::new();
    let Corner { points, level, .. } = corner(&mut d, PLACES);
    d.rule(Rule::Horizontal { line: level });
    let too_long = d.rule(Rule::Distance { a: points[0], b: points[1], value: 31.0 });
    let one = "a sketch constraint contradicts the edges that the sketch follows";
    assert_eq!(conflict(&d), (vec![too_long], one.to_owned()));

    let mut d = Drawing::new();
    let Corner { points, .. } = corner(&mut d, PLACES);
    let between = d.point(15.0, 1.0);
    let ties = [points[0], points[2]].map(|a| d.rule(Rule::Coincident { a, b: between }));
    let several = "2 sketch constraints contradict each other or the edges that the sketch follows";
    assert_eq!(conflict(&d), (ties.to_vec(), several.to_owned()));
}

#[test]
fn t_sketch_22_a_sketch_of_nothing_but_edges_stays_as_it_is() {
    let mut d = Drawing::new();
    let Corner { points, level, upright } = corner(&mut d, PLACES);
    let middle = d.point(7.25, 1.0 / 3.0);
    let circle = d.circle(middle, 2.0);
    let [center, start, end] = [[50.0, 0.0], [55.0, 0.0], [50.0, 5.0]].map(|[x, y]| d.point(x, y));
    let arc = d.arc(center, start, end);
    follow(&mut d, &[circle, arc]);
    // They hold, so they do no harm.
    d.rule(Rule::Perpendicular { a: level, b: upright });
    d.rule(Rule::Radius { curve: arc, value: 5.0 });
    let solved = d.solved();
    assert_eq!(points.map(|point| solved.points[&point]), PLACES);
    assert_eq!((solved.points[&middle], solved.circle_radii[&circle]), ([7.25, 1.0 / 3.0], 2.0));
    assert_eq!(solved.under_constrained, []);
}

#[test]
fn t_sketch_22_a_line_stays_on_its_side_of_a_hole_that_grows() {
    let mut d = Drawing::new();
    let middle = d.point(0.0, 0.0);
    let hole = d.circle(middle, 4.0);
    follow(&mut d, &[hole]);
    let (above, start, end) = d.segment([-9.0, 4.0], [9.0, 4.0]);
    d.rule(Rule::Horizontal { line: above });
    d.rule(Rule::Tangent { a: above, b: hole });
    let solved = on_edges(&d, &[(middle, [0.0, -20.0])], &[(hole, 9.0)]);
    assert_eq!((solved.points[&middle], solved.circle_radii[&hole]), ([0.0, -20.0], 9.0));
    for point in [start, end] {
        near(solved.points[&point][1], -11.0, "right above the hole");
    }
}

#[test]
fn t_sketch_22_only_what_is_drawn_by_hand_can_still_move() {
    let mut d = Drawing::new();
    let middle = d.point(0.0, 0.0);
    let hole = d.circle(middle, 4.0);
    follow(&mut d, &[hole]);
    let (own_middle, spot) = (d.point(20.0, 0.0), d.point(9.0, 9.0));
    let own = d.circle(own_middle, 1.0);
    d.rule(Rule::Equal { a: hole, b: own });
    let solved = d.solved();
    near(solved.circle_radii[&own], 4.0, "the radius of the hole");
    assert_eq!(solved.circle_radii[&hole], 4.0);
    assert_eq!(solved.under_constrained, [own_middle, spot]);
}

/// Where a line touches an arc in the end of both, only their directions tell how the line has to run.
#[test]
fn t_sketch_22_a_line_goes_on_smoothly_from_a_rounded_edge() {
    let mut d = Drawing::new();
    let [center, start, end] = [[0.0, 0.0], [5.0, 0.0], [0.0, 5.0]].map(|[x, y]| d.point(x, y));
    let arc = d.arc(center, start, end);
    follow(&mut d, &[arc]);
    let tip = d.point(-9.0, 7.0);
    let line = d.line(end, tip);
    d.rule(Rule::Tangent { a: line, b: arc });
    d.rule(Rule::Distance { a: end, b: tip, value: 12.0 });
    let solved = d.solved();
    assert!(gap(solved.points[&tip], [-12.0, 5.0]) < 1e-6, "{:?}", solved.points[&tip]);
    assert_eq!(solved.under_constrained, []);
    assert_eq!([center, start, end].map(|point| solved.points[&point]), [[0.0, 0.0], [5.0, 0.0], [0.0, 5.0]]);
}

#[test]
fn t_sketch_22_a_dragged_point_stays_on_its_edge() {
    let mut d = Drawing::new();
    let Corner { level, .. } = corner(&mut d, PLACES);
    let spot = d.point(4.0, 0.0);
    d.rule(Rule::PointOn { point: spot, curve: level });
    d.put(spot, [12.0, 6.0]);
    let solved = d.solved_with(&[spot]);
    assert!(gap(solved.points[&spot], [12.0, 0.0]) < 1e-6, "{:?}", solved.points[&spot]);
}
