//! Draws edges of a part in a plane.

use std::{
    collections::{BTreeMap, btree_map::Entry},
    f64::consts::PI,
};

use allsmith_doc_model::{PlaneRef, Point3, ShapeKind, ShapeRef};
use allsmith_kernel_proto::{KernelError, NotDrawn, OutlineCurve, OutlineEnd, OutlinedEdge};
use allsmith_occt_bridge::{CurveType, EdgeData, Frame};
use allsmith_sketch_outline::SAME_POINT;
use glam::DVec3;

use crate::{
    datum,
    error::{Attempt, Result, positive},
    placement::in_plane,
    state::PartState,
};

/// The sine of the angle between a round edge and the plane that still counts as parallel.
const PARALLEL: f64 = 1e-6;
/// Without rounding, a change that moves nothing would still leave traces in the last digits.
const STEPS_PER_MM: f64 = 1e9;

/// A face stands for all of its edges, which come ring by ring.
pub fn outline(state: &PartState, plane: &PlaneRef, shapes: &[ShapeRef]) -> Result<Vec<Vec<OutlinedEdge>>> {
    let mut paper = Paper { state, frame: datum::plane(state, plane)?, edges: BTreeMap::new() };
    let mut rings = Vec::new();
    for shape in shapes {
        match shape.kind {
            ShapeKind::Edge => rings.push(vec![paper.edge(shape)?]),
            ShapeKind::Face => rings.extend(paper.face(shape)?),
        }
    }
    Ok(rings)
}

/// What surrounds a flat face, in its own plane.
pub fn borders(state: &PartState, face: &ShapeRef, within: f64) -> Result<Vec<Vec<OutlineCurve>>> {
    positive("the distance from the edges", within)?;
    let frame = datum::flat_face(state, face, "only a flat face can be cut out")?;
    let mut paper = Paper { state, frame, edges: BTreeMap::new() };
    let (body, rings) = paper.around(face)?;
    let border = |ring: Vec<Step>| {
        let curves = ring.iter().map(|step| paper.curves(body, step, within)).collect::<Result<Vec<_>>>()?;
        Ok(curves.concat())
    };
    rings.into_iter().map(border).collect()
}

struct Paper<'a> {
    state: &'a PartState,
    frame: Frame,
    /// Those of each body that was asked for.
    edges: BTreeMap<usize, Vec<EdgeData>>,
}

impl Paper<'_> {
    fn edge(&mut self, reference: &ShapeRef) -> Result<OutlinedEdge> {
        let missing = |reason| Ok(OutlinedEdge { edge: reference.clone(), curve: Err(reason) });
        let found = match self.state.find(reference) {
            Ok(found) => found,
            Err(KernelError::RefLost { .. }) => return missing(NotDrawn::Lost),
            Err(KernelError::RefAmbiguous { .. }) => return missing(NotDrawn::Ambiguous),
            Err(error) => return Err(error),
        };
        self.edges_of(found.body)?;
        self.drawn(found.body, found.shape)
    }

    fn face(&mut self, reference: &ShapeRef) -> Result<Vec<Vec<OutlinedEdge>>> {
        let (body, rings) = self.around(reference)?;
        let drawn = |ring: Vec<Step>| ring.iter().map(|step| self.drawn(body, step.edge)).collect();
        rings.into_iter().map(drawn).collect()
    }

    /// The body of a face, and the edges that bound the face, ring by ring.
    fn around(&mut self, face: &ShapeRef) -> Result<(usize, Vec<Vec<Step>>)> {
        let found = self.state.find(face)?;
        let edges = self.edges_of(found.body)?;
        // An edge that has the face on both sides does not bound it.
        let bounds = |edge: &EdgeData| edge.sides.len() > 1 && edge.sides.contains(&(found.shape as u32));
        let around = edges.iter().enumerate().filter(|(_, edge)| bounds(edge));
        let ends = |edge: &EdgeData| [edge.start, edge.end].map(DVec3::from_array);
        Ok((found.body, rings(around.map(|(index, edge)| (index, ends(edge))).collect())))
    }

    fn edges_of(&mut self, body: usize) -> Result<&[EdgeData]> {
        Ok(match self.edges.entry(body) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(place) => {
                let edges = self.state.bodies[body].solid.shape.edges();
                place.insert(edges.attempt("the edges could not be read")?)
            }
        })
    }

    /// `edges_of` has to come first.
    fn drawn(&self, body: usize, index: usize) -> Result<OutlinedEdge> {
        let edge = self.state.topology()?.bodies[body].edges[index].reference.clone();
        let names = &self.state.bodies[body].solid.names;
        Ok(OutlinedEdge { edge, curve: curve(&self.frame, &self.edges[&body][index], names) })
    }

    /// An edge as curves that lead on from the step before it. None if it is too short to be drawn.
    fn curves(&self, body: usize, step: &Step, within: f64) -> Result<Vec<OutlineCurve>> {
        let solid = &self.state.bodies[body].solid;
        let edge = &self.edges[&body][step.edge];
        match curve(&self.frame, edge, &solid.names) {
            Ok(curve) => return Ok(vec![curve]),
            Err(NotDrawn::Point) => return Ok(Vec::new()),
            Err(_) => {}
        }
        let mut points = solid.shape.points_along(step.edge, within).attempt("an edge could not be followed")?;
        let from_start = |point: Option<&Point3>| {
            point.map_or(0.0, |point| DVec3::from_array(*point).distance(DVec3::from_array(edge.start)))
        };
        let runs_backwards = from_start(points.last()) < from_start(points.first());
        if runs_backwards != step.is_backwards {
            points.reverse();
        }
        let ends: Vec<_> = points.into_iter().map(|point| end(&self.frame, point)).collect();
        Ok(ends.windows(2).map(|pair| OutlineCurve::Line { start: pair[0], end: pair[1] }).collect())
    }
}

/// An edge on the way around a face.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Step {
    edge: usize,
    /// Whether the way leads from the end of the edge to its start.
    is_backwards: bool,
}

/// A place on the plane, for one in space.
fn end(frame: &Frame, in_space: Point3) -> OutlineEnd {
    OutlineEnd { at: in_plane(frame, in_space).map(rounded), in_space }
}

fn curve(frame: &Frame, edge: &EdgeData, names: &[String]) -> std::result::Result<OutlineCurve, NotDrawn> {
    let end = |in_space| end(frame, in_space);
    match edge.curve {
        CurveType::Line => {
            // The bridge goes by the axes of the part, which changes when a line turns past one of them. The faces
            // beside it keep their names and their sides.
            let is_turned = matches!(edge.sides[..], [left, right] if names[left as usize] > names[right as usize]);
            let (start, end) = (end(edge.start), end(edge.end));
            if (end.at[0] - start.at[0]).hypot(end.at[1] - start.at[1]) < SAME_POINT {
                return Err(NotDrawn::Point);
            }
            let (start, end) = if is_turned { (end, start) } else { (start, end) };
            Ok(OutlineCurve::Line { start, end })
        }
        CurveType::Circle => {
            let (axis, normal) = (DVec3::from_array(edge.direction), DVec3::from_array(frame.normal));
            if axis.cross(normal).length() > PARALLEL {
                return Err(NotDrawn::Tilted);
            }
            let center = end(edge.origin).at;
            let is_closed = DVec3::from_array(edge.start).distance(DVec3::from_array(edge.end)) < SAME_POINT;
            if is_closed && edge.length > PI * edge.radius {
                return Ok(OutlineCurve::Circle { center, radius: rounded(edge.radius) });
            }
            let (start, end) = (end(edge.start), end(edge.end));
            // Counter-clockwise around its own axis, which can point away from who looks at the plane.
            let (start, end) = if axis.dot(normal) > 0.0 { (start, end) } else { (end, start) };
            Ok(OutlineCurve::Arc { center, start, end })
        }
        _ => Err(NotDrawn::Free),
    }
}

/// Adding zero turns -0 into 0.
fn rounded(value: f64) -> f64 {
    (value * STEPS_PER_MM).round() / STEPS_PER_MM + 0.0
}

/// Sorts edges, each with its two ends, into closed rings in which one follows the other.
fn rings(mut left: Vec<(usize, [DVec3; 2])>) -> Vec<Vec<Step>> {
    let mut rings = Vec::new();
    while !left.is_empty() {
        let (first, [start, mut at]) = left.remove(0);
        let mut ring = vec![Step { edge: first, is_backwards: false }];
        // Where edges meet depends on how exactly the part was made, so the nearest end counts and no tolerance.
        let gap = |ends: &[DVec3; 2], at: DVec3| ends[0].distance(at).min(ends[1].distance(at));
        while let Some((next, away)) = left
            .iter()
            .map(|(_, ends)| gap(ends, at))
            .enumerate()
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .filter(|(_, away)| *away < at.distance(start))
        {
            let (edge, [one, other]) = left.remove(next);
            let is_backwards = one.distance(at) > away;
            at = if is_backwards { one } else { other };
            ring.push(Step { edge, is_backwards });
        }
        rings.push(ring);
    }
    rings
}

#[cfg(test)]
mod tests {
    use super::*;

    const fn at(x: f64, y: f64) -> DVec3 {
        DVec3::new(x, y, 0.0)
    }

    fn sorted<const N: usize>(edges: [[DVec3; 2]; N]) -> Vec<Vec<usize>> {
        let rings = rings(edges.into_iter().enumerate().collect());
        rings.into_iter().map(|ring| ring.into_iter().map(|step| step.edge).collect()).collect()
    }

    #[test]
    fn edges_are_sorted_into_rings_whichever_way_they_run() {
        let (bottom, top) = ([at(0.0, 0.0), at(9.0, 0.0)], [at(0.0, 9.0), at(9.0, 9.0)]);
        let (right, left) = ([at(9.0, 0.0), at(9.0, 9.0)], [at(0.0, 0.0), at(0.0, 9.0)]);
        let hole = [at(5.0, 5.0), at(5.0, 5.0)];
        assert_eq!(sorted([bottom, hole, top, right, left]), [vec![0, 3, 2, 4], vec![1]]);
        let around = rings([bottom, top, right, left].into_iter().enumerate().collect());
        assert_eq!(around[0].iter().map(|step| step.is_backwards).collect::<Vec<_>>(), [false, false, true, true]);
    }

    /// As where two pockets meet in one point.
    #[test]
    fn rings_that_share_a_corner_stay_apart() {
        let shared = at(5.0, 5.0);
        let triangle = |x: f64| [[shared, at(x, 0.0)], [at(x, 0.0), at(x, 9.0)], [at(x, 9.0), shared]];
        let ([a, b, c], [d, e, f]) = (triangle(0.0), triangle(10.0));
        assert_eq!(sorted([a, b, c, d, e, f]), [[0, 1, 2], [3, 4, 5]]);
    }

    #[test]
    fn a_gap_between_two_edges_does_not_open_the_ring() {
        let square = [
            [at(0.0, 0.0), at(9.0, 0.0)],
            [at(9.004, 0.0), at(9.0, 9.0)],
            [at(9.0, 9.003), at(0.0, 9.0)],
            [at(0.0, 9.0), at(0.0, 0.002)],
        ];
        assert_eq!(sorted(square), [[0, 1, 2, 3]]);
    }
}
