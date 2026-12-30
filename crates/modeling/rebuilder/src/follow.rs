//! Finds out where the curves of a sketch have to be that follow edges of the body.

use allsmith_doc_model::{EntityId, FeatureId, Point2, ShapeRef, Sketch, SketchEntity, SketchGeometry};
use allsmith_kernel_proto::{NotDrawn, OutlineCurve, OutlinedEdge};
use allsmith_sketch_solver::Edges;

use crate::status::FailureCode;

/// Edges that meet in a corner can be this far apart, in millimetres. Imported bodies are not more exact.
pub const SAME_CORNER: f64 = 1e-3;

/// A curve that cannot follow its edge any more.
pub(crate) struct Stray {
    pub curve: EntityId,
    pub edge: ShapeRef,
    pub code: FailureCode,
    /// The end of a sentence about the edge.
    pub reason: String,
}

/// In the order in which `follow` expects them.
pub(crate) fn followed(sketch: &Sketch) -> Vec<ShapeRef> {
    sketch.followers().map(|(_, edge)| edge.clone()).collect()
}

/// Fails with all curves that cannot follow.
pub(crate) fn follow(sketch: &Sketch, outlined: impl IntoIterator<Item = OutlinedEdge>) -> Result<Edges, Vec<Stray>> {
    let mut places = Places::default();
    let mut strays = Vec::new();
    for ((curve, edge), outlined) in sketch.followers().zip(outlined) {
        if let Err((code, reason)) = places.take(curve, outlined.curve) {
            strays.push(Stray { curve: curve.id, edge: edge.clone(), code, reason });
        }
    }
    if strays.is_empty() { Ok(places.0) } else { Err(strays) }
}

/// The curves that follow an edge of a step that is gone.
pub(crate) fn orphans(sketch: &Sketch, is_there: impl Fn(&FeatureId) -> bool) -> Vec<EntityId> {
    let orphans = sketch.followers().filter(|(_, edge)| !edge.features().iter().all(&is_there));
    orphans.map(|(curve, _)| curve.id).collect()
}

#[derive(Default)]
struct Places(Edges);

impl Places {
    fn take(
        &mut self,
        curve: &SketchEntity,
        edge: Result<OutlineCurve, NotDrawn>,
    ) -> Result<(), (FailureCode, String)> {
        let changed = |reason: &str| (FailureCode::BuildFailed, reason.to_owned());
        let edge = edge.map_err(|reason| {
            let code = match reason {
                NotDrawn::Lost => FailureCode::RefLost,
                NotDrawn::Ambiguous => FailureCode::RefAmbiguous,
                NotDrawn::Point | NotDrawn::Tilted | NotDrawn::Free => FailureCode::BuildFailed,
            };
            (code, reason.to_string())
        })?;
        let has_met = match (&curve.geometry, edge) {
            (SketchGeometry::Line { start, end }, OutlineCurve::Line { start: from, end: to }) => {
                self.meet(*start, from.at, false) && self.meet(*end, to.at, false)
            }
            (
                SketchGeometry::Arc { center, start, end },
                OutlineCurve::Arc { center: middle, start: from, end: to },
            ) => self.meet(*center, middle, true) && self.meet(*start, from.at, true) && self.meet(*end, to.at, true),
            (SketchGeometry::Circle { center, .. }, OutlineCurve::Circle { center: middle, radius }) => {
                self.0.circle_radii.insert(curve.id, radius);
                self.meet(*center, middle, true)
            }
            _ => return Err(changed("has another form now")),
        };
        if has_met { Ok(()) } else { Err(changed("no longer meets the edge next to it")) }
    }

    /// Puts a point somewhere, unless another edge wants it in another place. A line can end a little beside its edge,
    /// but an arc cannot leave its circle, so the arc decides.
    fn meet(&mut self, point: EntityId, at: Point2, decides: bool) -> bool {
        let known = self.0.points.get(&point);
        if known.is_some_and(|[x, y]| (at[0] - x).hypot(at[1] - y) > SAME_CORNER) {
            return false;
        }
        if decides || known.is_none() {
            self.0.points.insert(point, at);
        }
        true
    }
}
