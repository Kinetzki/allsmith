use std::collections::BTreeSet;

use allsmith_doc_model::{
    ConstraintId, ConstraintRule, EntityId, Point2, Sketch, SketchConstraint, SketchEntity, SketchGeometry,
};
use allsmith_sketch_outline::{SAME_POINT, Segment, SegmentKind};

use crate::{Drawn, plane::distance};

/// A sketch while a tool works on it.
pub struct Draft {
    pub sketch: Sketch,
}

impl Draft {
    pub fn of(sketch: &Sketch) -> Self {
        Self { sketch: sketch.clone() }
    }

    pub fn finished(self, before: &Sketch) -> Drawn {
        let left: BTreeSet<ConstraintId> = self.sketch.constraints.iter().map(|constraint| constraint.id).collect();
        let is_dropped =
            |constraint: &&SketchConstraint| !left.contains(&constraint.id) && !self.says_nothing(&constraint.rule);
        let dropped = before.constraints.iter().filter(is_dropped).map(|constraint| constraint.id).collect();
        Drawn { sketch: self.sketch, dropped }
    }

    /// Whether a point has to be on a curve that ends in it anyway.
    fn says_nothing(&self, rule: &ConstraintRule) -> bool {
        matches!(rule, ConstraintRule::PointOn { point, curve } if self.ends(*curve).contains(&Some(*point)))
    }

    pub fn add(&mut self, geometry: SketchGeometry) -> EntityId {
        let id = EntityId::new();
        self.sketch.entities.push(SketchEntity { id, ..SketchEntity::new(geometry) });
        id
    }

    pub fn point(&mut self, at: Point2) -> EntityId {
        self.add(SketchGeometry::Point { at })
    }

    pub fn line(&mut self, start: EntityId, end: EntityId) -> EntityId {
        self.add(SketchGeometry::Line { start, end })
    }

    pub fn arc(&mut self, center: EntityId, start: EntityId, end: EntityId) -> EntityId {
        self.add(SketchGeometry::Arc { center, start, end })
    }

    /// A circle that only holds other things in place.
    pub fn guide(&mut self, center: EntityId, radius: f64) -> EntityId {
        let id = self.add(SketchGeometry::Circle { center, radius });
        self.set_construction(id);
        id
    }

    pub fn rule(&mut self, rule: ConstraintRule) -> ConstraintId {
        let id = ConstraintId::new();
        self.sketch.constraints.push(SketchConstraint { id, rule, formula: None });
        id
    }

    pub fn entity(&self, id: EntityId) -> Option<&SketchEntity> {
        self.sketch.entities.iter().find(|entity| entity.id == id)
    }

    /// Whether the body decides where the curve lies.
    pub fn follows_edge(&self, curve: EntityId) -> bool {
        self.entity(curve).is_some_and(|curve| curve.follows.is_some())
    }

    fn entity_mut(&mut self, id: EntityId) -> Option<&mut SketchEntity> {
        self.sketch.entities.iter_mut().find(|entity| entity.id == id)
    }

    pub fn set_construction(&mut self, id: EntityId) {
        if let Some(entity) = self.entity_mut(id) {
            entity.construction = true;
        }
    }

    /// Holds a line that lies level or upright that way, and says whether it does.
    pub fn keep_level(&mut self, line: EntityId) -> bool {
        let [Some(start), Some(end)] = self.ends(line).map(|end| self.at(end?)) else { return false };
        let is_same = |axis: usize| (start[axis] - end[axis]).abs() < SAME_POINT;
        let rule = match [is_same(1), is_same(0)] {
            [true, _] => ConstraintRule::Horizontal { line },
            [_, true] => ConstraintRule::Vertical { line },
            _ => return false,
        };
        self.rule(rule);
        true
    }

    pub fn at(&self, point: EntityId) -> Option<Point2> {
        match self.entity(point)?.geometry {
            SketchGeometry::Point { at } => Some(at),
            _ => None,
        }
    }

    pub fn is_line(&self, id: EntityId) -> bool {
        self.entity(id).is_some_and(|entity| matches!(entity.geometry, SketchGeometry::Line { .. }))
    }

    /// Where a line or arc starts and ends.
    pub fn ends(&self, curve: EntityId) -> [Option<EntityId>; 2] {
        match self.entity(curve).map(|entity| &entity.geometry) {
            Some(SketchGeometry::Line { start, end } | SketchGeometry::Arc { start, end, .. }) => {
                [Some(*start), Some(*end)]
            }
            _ => [None; 2],
        }
    }

    /// The curve as numbers. Nothing for points, and for curves without a length, which construction lines may be.
    pub fn segment(&self, id: EntityId) -> Option<Segment> {
        let (segment, size) = match self.entity(id)?.geometry {
            SketchGeometry::Point { .. } => return None,
            SketchGeometry::Line { start, end } => {
                let (start, end) = (self.at(start)?, self.at(end)?);
                (Segment::line(start, end), distance(start, end))
            }
            SketchGeometry::Arc { center, start, end } => {
                let (center, start, end) = (self.at(center)?, self.at(start)?, self.at(end)?);
                let radius = distance(center, start);
                let arc = Segment { kind: SegmentKind::Arc, start, end, center, radius, clockwise: false };
                (arc, radius.min(distance(start, end)))
            }
            SketchGeometry::Circle { center, radius } => (Segment::circle(self.at(center)?, radius), radius),
        };
        (size >= SAME_POINT).then_some(segment)
    }

    /// The lines, arcs and circles that use a point as an end or centre.
    pub fn users(&self, point: EntityId) -> impl Iterator<Item = &SketchEntity> {
        self.sketch.entities.iter().filter(move |entity| entity.geometry.points().contains(&point))
    }

    /// Lets a line or arc end in another point. Rules about the length of a line go, because it is another one now.
    pub fn move_end(&mut self, curve: EntityId, from: EntityId, to: EntityId) {
        let is_line = self.is_line(curve);
        let Some(entity) = self.entity_mut(curve) else { return };
        if let SketchGeometry::Line { start, end } | SketchGeometry::Arc { start, end, .. } = &mut entity.geometry {
            for own in [start, end] {
                if *own == from {
                    *own = to;
                }
            }
        }
        self.sketch.constraints.retain(|constraint| match constraint.rule {
            ConstraintRule::PointOn { point, curve: on } => on != curve || point != to,
            ConstraintRule::Equal { a, b } => !is_line || ![a, b].contains(&curve),
            ConstraintRule::Midpoint { line, .. } => line != curve,
            _ => true,
        });
    }

    /// Keeps a point on a curve, unless that is so already.
    pub fn hold_on(&mut self, point: EntityId, curve: EntityId) {
        let rule = ConstraintRule::PointOn { point, curve };
        if !self.says_nothing(&rule) && self.sketch.constraints.iter().all(|constraint| constraint.rule != rule) {
            self.rule(rule);
        }
    }

    /// Lets the rules about a circle hold for the arc that takes its place.
    pub fn hand_rules_on(&mut self, circle: EntityId, arc: EntityId) {
        let hand_on = |id: &mut EntityId| {
            if *id == circle {
                *id = arc;
            }
        };
        for constraint in &mut self.sketch.constraints {
            match &mut constraint.rule {
                ConstraintRule::Tangent { a, b } | ConstraintRule::Equal { a, b } => {
                    [a, b].into_iter().for_each(hand_on)
                }
                ConstraintRule::PointOn { curve, .. }
                | ConstraintRule::Radius { curve, .. }
                | ConstraintRule::Diameter { curve, .. } => hand_on(curve),
                _ => {}
            }
        }
        let ends = self.ends(arc);
        self.sketch.constraints.retain(|constraint| {
            !matches!(constraint.rule, ConstraintRule::PointOn { point, curve } if curve == arc && ends.contains(&Some(point)))
        });
    }

    /// Removes an entity with the rules about it. Its points stay.
    pub fn remove(&mut self, id: EntityId) {
        self.sketch.entities.retain(|entity| entity.id != id);
        self.sketch.constraints.retain(|constraint| !constraint.rule.entities().contains(&id));
    }
}
