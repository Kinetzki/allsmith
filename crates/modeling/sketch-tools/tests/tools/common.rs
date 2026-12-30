//! Draws sketches, lets tools change them, and checks with the real solver what came out.

use std::collections::BTreeSet;

use allsmith_doc_model::*;
use allsmith_sketch_outline::outline;
use allsmith_sketch_solver::{SketchError, SolvedSketch, solve};
use allsmith_sketch_tools::{Drawn, SketchTool, ToolError, draw};

pub struct Drawing(pub Sketch);

impl Drawing {
    pub fn new() -> Self {
        Self(Sketch { plane: PlaneRef::Xy { offset: 0.0 }, entities: vec![], constraints: vec![] })
    }

    fn entity(&mut self, geometry: SketchGeometry) -> EntityId {
        let id = EntityId::new();
        self.0.entities.push(SketchEntity { id, ..SketchEntity::new(geometry) });
        id
    }

    pub fn point(&mut self, at: Point2) -> EntityId {
        self.entity(SketchGeometry::Point { at })
    }

    pub fn line(&mut self, start: EntityId, end: EntityId) -> EntityId {
        self.entity(SketchGeometry::Line { start, end })
    }

    /// Lines from one place to the next, with the points they share.
    pub fn lines(&mut self, places: &[Point2]) -> (Vec<EntityId>, Vec<EntityId>) {
        let points: Vec<_> = places.iter().map(|at| self.point(*at)).collect();
        let lines = points.windows(2).map(|ends| self.line(ends[0], ends[1])).collect();
        (lines, points)
    }

    /// The same, with a line back to the first place.
    pub fn outline(&mut self, places: &[Point2]) -> (Vec<EntityId>, Vec<EntityId>) {
        let (mut lines, points) = self.lines(places);
        lines.push(self.line(points[points.len() - 1], points[0]));
        (lines, points)
    }

    pub fn arc(&mut self, center: EntityId, start: EntityId, end: EntityId) -> EntityId {
        self.entity(SketchGeometry::Arc { center, start, end })
    }

    pub fn circle(&mut self, center: Point2, radius: f64) -> EntityId {
        let center = self.point(center);
        self.entity(SketchGeometry::Circle { center, radius })
    }

    pub fn construction(&mut self, id: EntityId) {
        self.0.entities.iter_mut().find(|entity| entity.id == id).unwrap().construction = true;
    }

    /// Lets a curve follow an edge of the body, which lies where the curve is.
    pub fn follow(&mut self, curve: EntityId) {
        let edge = ShapeRef { kind: ShapeKind::Edge, name: "box/cap/end|box/side/1".to_owned(), neighbors: vec![] };
        self.0.entities.iter_mut().find(|entity| entity.id == curve).unwrap().follows = Some(edge);
    }

    pub fn rule(&mut self, rule: ConstraintRule) -> ConstraintId {
        let id = ConstraintId::new();
        self.0.constraints.push(SketchConstraint { id, rule, formula: None });
        id
    }

    /// Holds everything where it is, so that whatever is free afterwards came with a tool.
    pub fn pin(&mut self) {
        for entity in self.0.entities.clone() {
            match entity.geometry {
                SketchGeometry::Point { at } => {
                    self.rule(ConstraintRule::Fixed { point: entity.id, at });
                }
                SketchGeometry::Circle { radius, .. } => {
                    self.rule(ConstraintRule::Radius { curve: entity.id, value: radius });
                }
                _ => {}
            }
        }
    }

    /// The sketch after the tool, which has drawn it so that the solver moves nothing.
    #[track_caller]
    pub fn with(&self, tool: SketchTool) -> Drawn {
        let drawn = draw(&self.0, &tool).unwrap_or_else(|error| panic!("{error}"));
        let solved = solved(&drawn.sketch);
        for (point, place) in &solved.points {
            near(gap(*place, at(&drawn.sketch, *point)), 0.0, "a point has moved");
        }
        for (circle, radius) in &solved.circle_radii {
            near(*radius, radius_of(&drawn.sketch, *circle), "radius");
        }
        drawn
    }

    pub fn refuses(&self, tool: SketchTool) -> ToolError {
        draw(&self.0, &tool).expect_err("the tool has to refuse")
    }
}

#[track_caller]
pub fn solved(sketch: &Sketch) -> SolvedSketch {
    solve(sketch, &[]).unwrap_or_else(|error| panic!("{error:?}"))
}

/// The sketch as the solver leaves it.
#[track_caller]
pub fn settled(sketch: &Sketch) -> Sketch {
    settle(sketch).unwrap_or_else(|error| panic!("{error:?}"))
}

pub fn settle(sketch: &Sketch) -> Result<Sketch, SketchError> {
    let solved = solve(sketch, &[])?;
    let mut sketch = sketch.clone();
    for entity in &mut sketch.entities {
        match &mut entity.geometry {
            SketchGeometry::Point { at } => *at = solved.points[&entity.id],
            SketchGeometry::Circle { radius, .. } => *radius = solved.circle_radii[&entity.id],
            _ => {}
        }
    }
    Ok(sketch)
}

#[track_caller]
pub fn free(sketch: &Sketch) -> BTreeSet<EntityId> {
    solved(sketch).under_constrained.into_iter().collect()
}

pub fn geometry(sketch: &Sketch, id: EntityId) -> Option<&SketchGeometry> {
    sketch.entities.iter().find(|entity| entity.id == id).map(|entity| &entity.geometry)
}

pub fn at(sketch: &Sketch, point: EntityId) -> Point2 {
    match geometry(sketch, point) {
        Some(SketchGeometry::Point { at }) => *at,
        other => panic!("{other:?} is no point"),
    }
}

pub fn radius_of(sketch: &Sketch, curve: EntityId) -> f64 {
    match geometry(sketch, curve) {
        Some(SketchGeometry::Circle { radius, .. }) => *radius,
        Some(SketchGeometry::Arc { center, start, .. }) => gap(at(sketch, *center), at(sketch, *start)),
        other => panic!("{other:?} is not round"),
    }
}

/// Where a line or arc starts and ends.
pub fn ends(sketch: &Sketch, curve: EntityId) -> [Point2; 2] {
    match geometry(sketch, curve) {
        Some(SketchGeometry::Line { start, end } | SketchGeometry::Arc { start, end, .. }) => {
            [at(sketch, *start), at(sketch, *end)]
        }
        other => panic!("{other:?} has no ends"),
    }
}

/// What the tool has drawn and is no construction, in its order.
pub fn new_curves(before: &Sketch, after: &Sketch) -> Vec<EntityId> {
    let is_new = |entity: &&SketchEntity| before.entities.iter().all(|known| known.id != entity.id);
    let curves = after.entities.iter().filter(is_new).filter(|entity| !entity.construction);
    curves.filter(|entity| !matches!(entity.geometry, SketchGeometry::Point { .. })).map(|entity| entity.id).collect()
}

/// The area inside the one outline that these curves form.
#[track_caller]
pub fn area_of(sketch: &Sketch, curves: &[EntityId]) -> f64 {
    let mut only = sketch.clone();
    only.entities
        .retain(|entity| matches!(entity.geometry, SketchGeometry::Point { .. }) || curves.contains(&entity.id));
    only.entities.iter_mut().for_each(|entity| entity.construction = false);
    outline(&only).unwrap_or_else(|error| panic!("{error}")).area()
}

#[track_caller]
pub fn area(sketch: &Sketch) -> f64 {
    outline(sketch).unwrap_or_else(|error| panic!("{error}")).area()
}

pub fn gap(a: Point2, b: Point2) -> f64 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[track_caller]
pub fn near(actual: f64, expected: f64, what: &str) {
    assert!((actual - expected).abs() <= 1e-6 * expected.abs().max(1.0), "{what}: {actual} instead of {expected}");
}

/// The same places, in whatever order.
#[track_caller]
pub fn same_places(actual: &[Point2], expected: &[Point2]) {
    let are_there = expected.iter().all(|place| actual.iter().any(|at| gap(*at, *place) < 1e-6));
    assert!(actual.len() == expected.len() && are_there, "{actual:?} instead of {expected:?}");
}

/// The one rule that the tool gave this number.
#[track_caller]
pub fn size(before: &Sketch, after: &Sketch, value: f64) -> ConstraintId {
    let is_new = |id: ConstraintId| before.constraints.iter().all(|known| known.id != id);
    let has_value = |rule: &ConstraintRule| number(&mut rule.clone()).is_some_and(|own| (*own - value).abs() < 1e-9);
    let found = after.constraints.iter().find(|constraint| is_new(constraint.id) && has_value(&constraint.rule));
    found.unwrap_or_else(|| panic!("no rule has the value {value}")).id
}

fn number(rule: &mut ConstraintRule) -> Option<&mut f64> {
    match rule {
        ConstraintRule::Distance { value, .. }
        | ConstraintRule::Radius { value, .. }
        | ConstraintRule::Diameter { value, .. } => Some(value),
        _ => None,
    }
}

/// The sketch solved again with this number at the rule.
#[track_caller]
pub fn resized(sketch: &Sketch, sizes: &[(ConstraintId, f64)]) -> Sketch {
    let mut sketch = sketch.clone();
    for (id, value) in sizes {
        let constraint = sketch.constraints.iter_mut().find(|constraint| constraint.id == *id).unwrap();
        *number(&mut constraint.rule).unwrap() = *value;
    }
    settled(&sketch)
}

pub fn hold(sketch: &mut Sketch, rule: ConstraintRule) {
    sketch.constraints.push(SketchConstraint::new(rule));
}
