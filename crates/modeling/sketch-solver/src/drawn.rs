//! The sketch as drawn, indexed for solving.

use std::collections::BTreeMap;

use allsmith_doc_model::{EntityId, Point2, Sketch, SketchGeometry};

use crate::{
    SketchError,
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
}

impl Drawn {
    pub fn read(sketch: &Sketch) -> Result<Self, SketchError> {
        let points = sketch.entities.iter().filter_map(|entity| match entity.geometry {
            SketchGeometry::Point { at } => Some((entity.id, at)),
            _ => None,
        });
        let mut drawn = Self {
            shape: Shape { points: points.collect(), radii: BTreeMap::new() },
            lines: BTreeMap::new(),
            rounds: BTreeMap::new(),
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
                    drawn.shape.radii.insert(entity.id, arc_radius(&drawn.shape, center, [start, end]));
                    drawn.rounds.insert(entity.id, DrawnRound { center, ends: Some([start, end]) });
                }
            }
        }
        Ok(drawn)
    }

    /// The shape as it will be read next time. Arcs are stored by their points alone.
    pub fn reread(&self, mut shape: Shape) -> Shape {
        for (id, round) in &self.rounds {
            if let Some(ends) = round.ends.filter(|_| shape.radii.contains_key(id)) {
                let radius = arc_radius(&shape, round.center, ends);
                shape.radii.insert(*id, radius);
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

fn arc_radius(shape: &Shape, center: EntityId, ends: [EntityId; 2]) -> f64 {
    let [start, end] = ends.map(|end| distance(shape.points[&center], shape.points[&end]));
    (start + end) / 2.0
}

pub(crate) fn distance(a: Point2, b: Point2) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}
