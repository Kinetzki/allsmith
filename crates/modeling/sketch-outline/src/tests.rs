mod corners;
mod crossing;
mod cutting;
mod large;
mod made;
mod outline;
mod path;
mod profile;

use allsmith_doc_model::{EntityId, PlaneRef, Point2, Sketch, SketchEntity, SketchGeometry};

use crate::{Curve, Loop, Segment, inside::signed_area};

/// A sketch drawn curve by curve, each with points of its own.
#[derive(Default)]
struct Drawing(Vec<SketchEntity>);

impl Drawing {
    fn add(&mut self, geometry: SketchGeometry) -> EntityId {
        let id = EntityId::new();
        self.0.push(SketchEntity { id, construction: false, geometry });
        id
    }

    fn point(&mut self, x: f64, y: f64) -> EntityId {
        self.add(SketchGeometry::Point { at: [x, y] })
    }

    fn line(&mut self, from: Point2, to: Point2) -> EntityId {
        let (start, end) = (self.point(from[0], from[1]), self.point(to[0], to[1]));
        self.add(SketchGeometry::Line { start, end })
    }

    fn arc(&mut self, center: Point2, from: Point2, to: Point2) -> EntityId {
        let [center, start, end] = [center, from, to].map(|at| self.point(at[0], at[1]));
        self.add(SketchGeometry::Arc { center, start, end })
    }

    fn circle(&mut self, center: Point2, radius: f64) -> EntityId {
        let center = self.point(center[0], center[1]);
        self.add(SketchGeometry::Circle { center, radius })
    }

    /// Lines from corner to corner and back to the first.
    fn polygon(&mut self, corners: &[Point2]) -> Vec<EntityId> {
        let ends = corners.iter().zip(corners.iter().cycle().skip(1));
        ends.map(|(from, to)| self.line(*from, *to)).collect()
    }

    fn done(self) -> Sketch {
        Sketch { plane: PlaneRef::Xy { offset: 0.0 }, entities: self.0, constraints: vec![] }
    }
}

/// Draws one case of a table.
type Draw<T = ()> = fn(&mut Drawing) -> T;

fn round(value: f64) -> f64 {
    (value * 1e6).round() / 1e6
}

/// A loop without a sketch.
fn of(segments: impl IntoIterator<Item = Segment>) -> Loop {
    Loop { curves: segments.into_iter().map(|segment| Curve { entity: EntityId::new(), segment }).collect() }
}

fn area(line: &Loop) -> f64 {
    round(signed_area(line.segments()))
}

fn entities<'a>(loops: impl IntoIterator<Item = &'a Loop>) -> Vec<EntityId> {
    loops.into_iter().flat_map(|line| &line.curves).map(|curve| curve.entity).collect()
}
