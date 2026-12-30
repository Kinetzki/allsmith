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
    error::{Attempt, Result},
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
        let found = self.state.find(reference)?;
        let edges = self.edges_of(found.body)?;
        // An edge that has the face on both sides does not bound it.
        let bounds = |edge: &EdgeData| edge.sides.len() > 1 && edge.sides.contains(&(found.shape as u32));
        let around = edges.iter().enumerate().filter(|(_, edge)| bounds(edge));
        let rings = rings(around.map(|(index, edge)| (index, [edge.start, edge.end].map(DVec3::from_array))).collect());
        let drawn = |ring: Vec<usize>| ring.into_iter().map(|edge| self.drawn(found.body, edge)).collect();
        rings.into_iter().map(drawn).collect()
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
}

fn curve(frame: &Frame, edge: &EdgeData, names: &[String]) -> std::result::Result<OutlineCurve, NotDrawn> {
    let at = |point: Point3| in_plane(frame, point).map(rounded);
    let end = |in_space: Point3| OutlineEnd { at: at(in_space), in_space };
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
            let center = at(edge.origin);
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
fn rings(mut left: Vec<(usize, [DVec3; 2])>) -> Vec<Vec<usize>> {
    let mut rings = Vec::new();
    while !left.is_empty() {
        let (first, [start, mut at]) = left.remove(0);
        let mut ring = vec![first];
        // Where edges meet depends on how exactly the part was made, so the nearest end counts and no tolerance.
        let gap = |ends: &[DVec3; 2], at: DVec3| ends[0].distance(at).min(ends[1].distance(at));
        while let Some((next, away)) = left
            .iter()
            .map(|(_, ends)| gap(ends, at))
            .enumerate()
            .min_by(|(_, a), (_, b)| a.total_cmp(b))
            .filter(|(_, away)| *away < at.distance(start))
        {
            let (index, [one, other]) = left.remove(next);
            at = if one.distance(at) <= away { other } else { one };
            ring.push(index);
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
        rings(edges.into_iter().enumerate().collect())
    }

    #[test]
    fn edges_are_sorted_into_rings_whichever_way_they_run() {
        let (bottom, top) = ([at(0.0, 0.0), at(9.0, 0.0)], [at(0.0, 9.0), at(9.0, 9.0)]);
        let (right, left) = ([at(9.0, 0.0), at(9.0, 9.0)], [at(0.0, 0.0), at(0.0, 9.0)]);
        let hole = [at(5.0, 5.0), at(5.0, 5.0)];
        assert_eq!(sorted([bottom, hole, top, right, left]), [vec![0, 3, 2, 4], vec![1]]);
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
