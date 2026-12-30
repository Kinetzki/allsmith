//! The sketch as drawn, indexed for solving.

use std::collections::BTreeMap;

use allsmith_doc_model::{EntityId, Point2, Sketch, SketchGeometry};

use crate::{
    Edges, SketchError,
    rules::{Line, Round},
};

/// Point positions, and the radius of every circle and arc.
#[derive(Debug, Clone, Default)]
pub(crate) struct Shape {
    pub points: BTreeMap<EntityId, Point2>,
    pub radii: BTreeMap<EntityId, f64>,
}

pub(crate) struct DrawnRound {
    pub center: EntityId,
    /// Start and end, for arcs only.
    pub ends: Option<[EntityId; 2]>,
}

/// Every id in here is known to exist.
pub(crate) struct Drawn {
    pub shape: Shape,
    pub lines: BTreeMap<EntityId, Line>,
    pub rounds: BTreeMap<EntityId, DrawnRound>,
    /// Where everything is now that follows edges of the body. It cannot be anywhere else.
    pub given: Shape,
}

impl Drawn {
    pub fn read(sketch: &Sketch, edges: &Edges) -> Result<Self, SketchError> {
        let points = sketch.entities.iter().filter_map(|entity| match entity.geometry {
            SketchGeometry::Point { at } => Some((entity.id, at)),
            _ => None,
        });
        let mut drawn = Self {
            shape: Shape { points: points.collect(), radii: BTreeMap::new() },
            lines: BTreeMap::new(),
            rounds: BTreeMap::new(),
            given: Shape::default(),
        };
        for entity in &sketch.entities {
            match entity.geometry {
                SketchGeometry::Point { .. } => {}
                SketchGeometry::Line { start, end } => {
                    drawn.point(start)?;
                    drawn.point(end)?;
                    drawn.lines.insert(entity.id, [start, end]);
                }
                SketchGeometry::Circle { center, radius } => {
                    drawn.point(center)?;
                    drawn.shape.radii.insert(entity.id, radius);
                    drawn.rounds.insert(entity.id, DrawnRound { center, ends: None });
                }
                SketchGeometry::Arc { center, start, end } => {
                    for point in [center, start, end] {
                        drawn.point(point)?;
                    }
                    drawn.shape.radii.insert(entity.id, arc_radius(&drawn.shape.points, center, [start, end]));
                    drawn.rounds.insert(entity.id, DrawnRound { center, ends: Some([start, end]) });
                }
            }
        }
        drawn.given = drawn.on_edges(sketch, edges);
        Ok(drawn)
    }

    fn on_edges(&self, sketch: &Sketch, edges: &Edges) -> Shape {
        let given = sketch.given();
        let points = self.shape.points.iter().filter(|(id, _)| given.contains(id));
        let points = points.map(|(id, at)| (*id, edges.points.get(id).copied().unwrap_or(*at))).collect();
        let rounds = self.rounds.iter().filter(|(id, _)| given.contains(id));
        let radii = rounds.map(|(id, round)| {
            let radius = match round.ends {
                Some(ends) => arc_radius(&points, round.center, ends),
                None => edges.circle_radii.get(id).copied().unwrap_or(self.shape.radii[id]),
            };
            (*id, radius)
        });
        Shape { radii: radii.collect(), points }
    }

    pub fn is_given(&self, id: EntityId) -> bool {
        self.given.points.contains_key(&id) || self.given.radii.contains_key(&id)
    }

    /// The shape as it will be read next time. Arcs are stored by their points alone, and what is given lies on its
    /// edge.
    pub fn reread(&self, mut shape: Shape) -> Shape {
        let Shape { points, radii } = &mut shape;
        for (id, at) in points.iter_mut() {
            *at = self.given.points.get(id).copied().unwrap_or(*at);
        }
        for (id, radius) in radii {
            let round = &self.rounds[id];
            if let Some(given) = self.given.radii.get(id) {
                *radius = *given;
            } else if let Some(ends) = round.ends {
                *radius = arc_radius(points, round.center, ends);
            }
        }
        shape
    }

    pub fn point(&self, id: EntityId) -> Result<Point2, SketchError> {
        self.shape.points.get(&id).copied().ok_or_else(|| misused(id, "a point"))
    }

    pub fn line(&self, id: EntityId) -> Result<Line, SketchError> {
        self.lines.get(&id).copied().ok_or_else(|| misused(id, "a line"))
    }

    pub fn round(&self, id: EntityId) -> Result<Round, SketchError> {
        let round = self.rounds.get(&id).ok_or_else(|| misused(id, "an arc or circle"))?;
        Ok(Round { id, center: round.center })
    }
}

fn misused(id: EntityId, need: &str) -> SketchError {
    SketchError::Unsolvable { reason: format!("sketch entity {id} is not {need}") }
}

fn arc_radius(points: &BTreeMap<EntityId, Point2>, center: EntityId, ends: [EntityId; 2]) -> f64 {
    let [start, end] = ends.map(|end| distance(points[&center], points[&end]));
    (start + end) / 2.0
}

pub(crate) fn distance(a: Point2, b: Point2) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}
