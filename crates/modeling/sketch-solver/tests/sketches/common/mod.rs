//! Builds sketches by small numbers instead of ids, and measures solved ones.
#![allow(dead_code)]

use allsmith_doc_model::*;
use allsmith_sketch_solver::{SketchError, SolvedSketch, solve};
use uuid::Uuid;

pub struct Drawing {
    pub sketch: Sketch,
    next: u128,
}

pub type P = EntityId;

impl Drawing {
    pub fn new() -> Self {
        Self { sketch: Sketch { plane: PlaneRef::Xy { offset: 0.0 }, entities: vec![], constraints: vec![] }, next: 1 }
    }

    fn id(&mut self) -> Uuid {
        self.next += 1;
        Uuid::from_u128(self.next)
    }

    fn entity(&mut self, geometry: SketchGeometry) -> EntityId {
        let id = EntityId(self.id());
        self.sketch.entities.push(SketchEntity { id, ..SketchEntity::new(geometry) });
        id
    }

    pub fn point(&mut self, x: f64, y: f64) -> P {
        self.entity(SketchGeometry::Point { at: [x, y] })
    }

    pub fn line(&mut self, start: P, end: P) -> EntityId {
        self.entity(SketchGeometry::Line { start, end })
    }

    /// A line with its own two points.
    pub fn segment(&mut self, from: Point2, to: Point2) -> (EntityId, P, P) {
        let (a, b) = (self.point(from[0], from[1]), self.point(to[0], to[1]));
        (self.line(a, b), a, b)
    }

    pub fn arc(&mut self, center: P, start: P, end: P) -> EntityId {
        self.entity(SketchGeometry::Arc { center, start, end })
    }

    pub fn circle(&mut self, center: P, radius: f64) -> EntityId {
        self.entity(SketchGeometry::Circle { center, radius })
    }

    pub fn rule(&mut self, rule: ConstraintRule) -> ConstraintId {
        let id = ConstraintId(self.id());
        self.sketch.constraints.push(SketchConstraint { id, ..SketchConstraint::new(rule) });
        id
    }

    pub fn put(&mut self, point: P, to: Point2) {
        let entity = self.sketch.entities.iter_mut().find(|entity| entity.id == point).unwrap();
        entity.geometry = SketchGeometry::Point { at: to };
    }

    pub fn solved(&self) -> SolvedSketch {
        self.solved_with(&[])
    }

    /// Solves after an edit that put `placed` somewhere.
    ///
    /// The project stores the result, so solving that again must not move anything. The steps
    /// after the sketch would be built again for nothing.
    pub fn solved_with(&self, placed: &[EntityId]) -> SolvedSketch {
        let solved = solve(&self.sketch, placed).unwrap_or_else(|error| panic!("{error:?}"));
        assert_eq!(solve(&self.stored(&solved), &[]).as_ref(), Ok(&solved), "solved again");
        solved
    }

    /// The sketch with its solved positions, as the project keeps it.
    pub fn stored(&self, solved: &SolvedSketch) -> Sketch {
        let mut sketch = self.sketch.clone();
        for entity in &mut sketch.entities {
            match &mut entity.geometry {
                SketchGeometry::Point { at } => *at = solved.points[&entity.id],
                SketchGeometry::Circle { radius, .. } => *radius = solved.circle_radii[&entity.id],
                SketchGeometry::Line { .. } | SketchGeometry::Arc { .. } => {}
            }
        }
        sketch
    }

    pub fn conflict(&self) -> Vec<ConstraintId> {
        match solve(&self.sketch, &[]) {
            Err(SketchError::Conflict { constraints, .. }) => constraints,
            other => panic!("expected a conflict, got {other:?}"),
        }
    }
}

pub fn gap(a: Point2, b: Point2) -> f64 {
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2)).sqrt()
}

/// Counter-clockwise angle in degrees from line `a` to line `b`, from 0 to 360.
pub fn turn(a: [Point2; 2], b: [Point2; 2]) -> f64 {
    let heading = |[p, q]: [Point2; 2]| (q[1] - p[1]).atan2(q[0] - p[0]).to_degrees();
    (heading(b) - heading(a)).rem_euclid(360.0)
}

/// Distance from a point to the endless line through two others.
pub fn height(point: Point2, [p, q]: [Point2; 2]) -> f64 {
    let doubled_area = (q[0] - p[0]) * (point[1] - p[1]) - (q[1] - p[1]) * (point[0] - p[0]);
    (doubled_area / gap(p, q)).abs()
}

#[track_caller]
pub fn near(actual: f64, expected: f64, what: &str) {
    assert!((actual - expected).abs() <= 1e-6, "{what}: {actual} instead of {expected}");
}
