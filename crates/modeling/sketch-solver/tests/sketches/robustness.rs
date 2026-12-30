//! Throws many random sketches at the solver. It may refuse them, but must not panic, hang, or
//! claim success with geometry that breaks a rule.

use std::time::{Duration, Instant};

use allsmith_doc_model::{ConstraintRule as Rule, EntityId, Point2, SketchGeometry};
use allsmith_sketch_solver::{SketchError, SolvedSketch, solve};

use crate::common::*;

/// A small repeatable generator, so that a failure can be reproduced from its seed.
struct Random(u64);

impl Random {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        self.0 >> 33
    }

    fn below(&mut self, limit: usize) -> usize {
        (self.next() % limit as u64) as usize
    }

    fn pick(&mut self, items: &[EntityId]) -> EntityId {
        items[self.below(items.len())]
    }
}

fn random_sketch(seed: u64) -> Drawing {
    let mut r = Random(seed);
    let mut d = Drawing::new();
    let points: Vec<EntityId> = (0..8).map(|_| d.point(r.below(12) as f64, r.below(12) as f64)).collect();
    let mut lines = Vec::new();
    let mut rounds = Vec::new();
    for n in 0..4 {
        lines.push(d.line(points[n], points[n + 1]));
    }
    for _ in 0..2 {
        let center = r.pick(&points);
        rounds.push(d.circle(center, 1.0 + r.below(5) as f64));
    }
    rounds.push(d.arc(points[5], points[6], points[7]));
    for _ in 0..2 + r.below(7) {
        let (a, b) = (r.pick(&points), r.pick(&points));
        let (la, lb) = (r.pick(&lines), r.pick(&lines));
        let (ca, cb) = (r.pick(&rounds), r.pick(&rounds));
        let value = 1.0 + r.below(9) as f64;
        d.rule(match r.below(20) {
            0 => Rule::Coincident { a, b },
            1 => Rule::PointOn { point: a, curve: la },
            2 => Rule::PointOn { point: a, curve: ca },
            3 => Rule::Horizontal { line: la },
            4 => Rule::Vertical { line: la },
            5 => Rule::Parallel { a: la, b: lb },
            6 => Rule::Perpendicular { a: la, b: lb },
            7 => Rule::Tangent { a: la, b: ca },
            8 => Rule::Tangent { a: ca, b: cb },
            9 => Rule::Equal { a: la, b: lb },
            10 => Rule::Equal { a: ca, b: cb },
            11 => Rule::Distance { a, b, value },
            12 => Rule::Angle { a: la, b: lb, degrees: value * 37.0 },
            13 => Rule::Symmetric { a, b, line: la },
            14 => Rule::Radius { curve: ca, value },
            15 => Rule::Midpoint { point: a, line: la },
            16 => Rule::Distance { a: la, b, value },
            17 => Rule::HorizontalDistance { a, b, value: value - 5.0 },
            18 => Rule::VerticalDistance { a, b, value: value - 5.0 },
            _ => Rule::Fixed { point: a, at: [value, 3.0] },
        });
    }
    d
}

/// How far solved geometry is from obeying a rule, in millimetres. Shares no code with the solver.
fn error_of(rule: &Rule, d: &Drawing, solved: &SolvedSketch) -> f64 {
    let at = |id: &EntityId| solved.points[id];
    let geometry = |id: &EntityId| &d.sketch.entities.iter().find(|entity| entity.id == *id).unwrap().geometry;
    let ends = |id: &EntityId| match geometry(id) {
        SketchGeometry::Line { start, end } => Some([at(start), at(end)]),
        _ => None,
    };
    let round = |id: &EntityId| match geometry(id) {
        SketchGeometry::Circle { center, .. } => Some((at(center), solved.circle_radii[id])),
        SketchGeometry::Arc { center, start, .. } => Some((at(center), gap(at(center), at(start)))),
        _ => None,
    };
    let line = |id: &EntityId| ends(id).unwrap();
    let length = |[p, q]: [Point2; 2]| gap(p, q);
    // How far the end of the second line is off after turning by the angle in between.
    let off = |a, b, degrees: f64| {
        let difference = (turn(a, b) - degrees + 180.0).rem_euclid(360.0) - 180.0;
        difference.to_radians().abs() * length(b)
    };
    match rule {
        Rule::Coincident { a, b } => gap(at(a), at(b)),
        Rule::PointOn { point, curve } => match (ends(curve), round(curve)) {
            (Some(ends), _) => height(at(point), ends),
            (_, round) => round.map(|(center, radius)| gap(center, at(point)) - radius).unwrap(),
        },
        Rule::Horizontal { line: a } => line(a)[0][1] - line(a)[1][1],
        Rule::Vertical { line: a } => line(a)[0][0] - line(a)[1][0],
        Rule::Parallel { a, b } => off(line(a), line(b), 0.0).min(off(line(a), line(b), 180.0)),
        Rule::Perpendicular { a, b } => off(line(a), line(b), 90.0).min(off(line(a), line(b), -90.0)),
        Rule::Tangent { a, b } => match (ends(a), round(a), round(b).unwrap()) {
            (Some(ends), _, (center, radius)) => height(center, ends) - radius,
            (_, other, (center, radius)) => {
                let (other_center, other_radius) = other.unwrap();
                let between = gap(other_center, center);
                let inside = (other_radius - radius).abs();
                (between - other_radius - radius).abs().min((between - inside).abs())
            }
        },
        Rule::Equal { a, b } => match (ends(a), ends(b)) {
            (Some(a), Some(b)) => length(a) - length(b),
            _ => round(a).unwrap().1 - round(b).unwrap().1,
        },
        Rule::Distance { a, b, value } => ends(a).map_or_else(|| gap(at(a), at(b)), |ends| height(at(b), ends)) - value,
        Rule::HorizontalDistance { a, b, value } => at(b)[0] - at(a)[0] - value,
        Rule::VerticalDistance { a, b, value } => at(b)[1] - at(a)[1] - value,
        Rule::Radius { curve, value } => round(curve).unwrap().1 - value,
        Rule::Diameter { curve, value } => round(curve).unwrap().1 - value / 2.0,
        Rule::Angle { a, b, degrees } => off(line(a), line(b), *degrees),
        Rule::Midpoint { point, line: a } => {
            let [p, q] = line(a);
            gap(at(point), [(p[0] + q[0]) / 2.0, (p[1] + q[1]) / 2.0])
        }
        Rule::Symmetric { a, b, line: axis } => {
            let ([p, q], [a, b]) = (line(axis), [at(a), at(b)]);
            let along = ((b[0] - a[0]) * (q[0] - p[0]) + (b[1] - a[1]) * (q[1] - p[1])) / gap(p, q);
            along.hypot(height([(a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0], [p, q]))
        }
        Rule::Fixed { point, at: place } => gap(at(point), *place),
    }
}

#[test]
#[ignore = "slow"]
fn t_sketch_05_random_sketches_never_panic_or_hang() {
    let mut solved = 0;
    for seed in 0..150 {
        let drawing = random_sketch(seed);
        let started = Instant::now();
        let result = solve(&drawing.sketch, &[]);
        assert!(started.elapsed() < Duration::from_secs(1), "seed {seed} took {:?}", started.elapsed());
        match result {
            Ok(shape) => {
                solved += 1;
                for constraint in &drawing.sketch.constraints {
                    let rule = &constraint.rule;
                    near(error_of(rule, &drawing, &shape), 0.0, &format!("seed {seed}, {rule:?}"));
                }
                let again = solve(&drawing.stored(&shape), &[]);
                assert_eq!(again, Ok(shape), "seed {seed} solved again");
            }
            Err(SketchError::Conflict { constraints, .. }) => assert!(!constraints.is_empty(), "seed {seed}"),
            Err(SketchError::Unsolvable { reason }) => assert!(!reason.is_empty(), "seed {seed}"),
        }
    }
    assert!(solved > 40, "only {solved} of 150 were solved");
}
