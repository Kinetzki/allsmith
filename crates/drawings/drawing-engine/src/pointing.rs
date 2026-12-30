//! Where a leader ends on the edge or face that it points to.

use allsmith_doc_model::DimensionTarget;
use allsmith_kernel_proto::{CurveKind, EdgeInfo, FaceInfo, SurfaceKind};
use allsmith_shape_refs::ResolvedShape;
use allsmith_sheet_model::LeaderEnd;
use glam::{DVec2, DVec3, dvec2};

use crate::{
    annotate::PaperView,
    area::{Area, distance_to_line},
    measure::{
        circle,
        target::{Located, Placed, locate},
    },
    render::PlacedPart,
    view_frame::ROUNDED_VIEW,
};

/// Near its ends an edge meets others, so leaders stay this far away from them.
const CORNER: f64 = 2.0;
/// A dot in a face keeps this far from its border, where there is room for that.
const COMFORTABLE: f64 = 3.0;
/// A face is searched for a place in this many rows and columns.
const GRID: usize = 32;

/// What a leader can point to, on the paper.
#[derive(Debug)]
pub enum Aim {
    /// An edge or an outline, in pieces.
    Lines(Vec<Vec<DVec2>>),
    /// A flat face, by the lines around it.
    Face(Vec<Vec<DVec2>>),
    /// The middle of a round face.
    Spot(DVec2),
}

impl Aim {
    pub fn at(target: &DimensionTarget, parts: &[PlacedPart<'_>], view: &PaperView) -> Result<Self, String> {
        if parts.iter().all(|part| part.instance != target.instance) {
            return Err("the view no longer shows the part that it points to".to_owned());
        }
        let located = locate(target, parts)?;
        match located.shape {
            ResolvedShape::Edge(edge) => Ok(Self::lines(pieces(edge, &located.placed), view)),
            ResolvedShape::Face(face) => Self::of_face(face, &located, view),
        }
    }

    fn of_face(face: &FaceInfo, located: &Located<'_>, view: &PaperView) -> Result<Self, String> {
        let Located { placed, .. } = located;
        let (direction, toward_viewer) = (placed.direction(face.direction)?, view.frame.toward_viewer);
        let edges = located.face_edges();
        let circles: Vec<_> = edges.iter().filter_map(|edge| circle::of_edge(edge, placed).ok()).collect();
        Ok(match face.surface {
            SurfaceKind::Plane if direction.dot(toward_viewer).abs() > ROUNDED_VIEW => {
                Self::Face(edges.iter().map(|edge| view.points(&whole(edge, placed))).collect())
            }
            SurfaceKind::Plane => {
                let along = view.frame.project(direction).perp();
                let mut points: Vec<DVec2> = edges.iter().flat_map(|edge| view.points(&whole(edge, placed))).collect();
                points.sort_by(|a, b| a.dot(along).total_cmp(&b.dot(along)));
                Self::Lines(vec![points.first().into_iter().chain(points.last()).copied().collect()])
            }
            SurfaceKind::Cylinder | SurfaceKind::Cone if direction.cross(toward_viewer).length() <= ROUNDED_VIEW => {
                Self::lines(circles.iter().map(|circle| circle.samples()).collect(), view)
            }
            SurfaceKind::Cylinder | SurfaceKind::Cone => {
                let middles = circles.iter().map(|circle| circle.middle());
                let sum: DVec3 = middles.sum();
                let is_known = !circles.is_empty();
                let middle = if is_known { sum / circles.len() as f64 } else { placed.point(face.origin) };
                Self::Spot(view.point(middle))
            }
            _ => Self::lines(edges.iter().flat_map(|edge| pieces(edge, placed)).collect(), view),
        }
        .or_at(view.point(placed.point(face.origin))))
    }

    fn lines(pieces: Vec<Vec<DVec3>>, view: &PaperView) -> Self {
        Self::Lines(pieces.iter().map(|piece| view.points(piece)).collect())
    }

    /// Nothing may be known about the lines of a face.
    fn or_at(self, place: DVec2) -> Self {
        match &self {
            Self::Lines(lines) | Self::Face(lines) if lines.iter().all(Vec::is_empty) => Self::Spot(place),
            _ => self,
        }
    }

    /// The place to point to for a leader that comes from here.
    pub fn seen_from(&self, from: DVec2) -> (DVec2, LeaderEnd) {
        match self {
            Self::Spot(spot) => (*spot, LeaderEnd::Dot),
            Self::Lines(lines) => (nearest(lines, from), LeaderEnd::Arrow),
            Self::Face(border) => match inside(border, from) {
                Some(place) => (place, LeaderEnd::Dot),
                None => (nearest(border, from), LeaderEnd::Arrow),
            },
        }
    }

    /// The nearest place on a line, no further away than `reach`.
    pub fn line_near(&self, at: DVec2, reach: f64) -> Option<DVec2> {
        let Self::Lines(lines) = self else { return None };
        let parts = lines.iter().flat_map(|line| line.windows(2)).filter(|ends| ends[0] != ends[1]);
        let places = parts.map(|ends| nearest_between([ends[0], ends[1]], at, [0.0, 1.0]));
        let nearest = places.min_by(|a, b| a.distance(at).total_cmp(&b.distance(at)))?;
        (nearest.distance(at) <= reach).then_some(nearest)
    }
}

/// An edge as far as its course is known. Of a free curve that is only where it ends.
fn pieces(edge: &EdgeInfo, placed: &Placed) -> Vec<Vec<DVec3>> {
    let whole = whole(edge, placed);
    if edge.curve == CurveKind::Other { whole.into_iter().map(|end| vec![end]).collect() } else { vec![whole] }
}

/// A free curve becomes a straight line.
fn whole(edge: &EdgeInfo, placed: &Placed) -> Vec<DVec3> {
    let ends = || vec![placed.point(edge.start), placed.point(edge.end)];
    circle::of_edge(edge, placed).map_or_else(|_| ends(), |circle| circle.samples())
}

fn nearest(lines: &[Vec<DVec2>], from: DVec2) -> DVec2 {
    let places = lines.iter().filter_map(|line| nearest_on(line, from));
    places.min_by(|a, b| a.distance(from).total_cmp(&b.distance(from))).unwrap_or(from)
}

/// Keeps away from the ends of an open line.
fn nearest_on(line: &[DVec2], from: DVec2) -> Option<DVec2> {
    let (first, last) = (*line.first()?, *line.last()?);
    let length: f64 = line.windows(2).map(|ends| ends[0].distance(ends[1])).sum();
    let is_closed = line.len() > 2 && first.distance(last) < 1e-6;
    let margin = if is_closed { 0.0 } else { CORNER.min(length / 4.0) };
    let mut passed = 0.0;
    let mut best: Option<DVec2> = None;
    for ends in line.windows(2) {
        let step = ends[0].distance(ends[1]);
        let part = [margin, length - margin].map(|at| (at - passed) / step);
        if step > 0.0 && part[0] <= 1.0 && part[1] >= 0.0 {
            let place = nearest_between([ends[0], ends[1]], from, part.map(|share| share.clamp(0.0, 1.0)));
            if best.is_none_or(|best| place.distance(from) < best.distance(from)) {
                best = Some(place);
            }
        }
        passed += step;
    }
    best.or(Some(first))
}

/// `part` is what counts of the way from one end to the other.
fn nearest_between([a, b]: [DVec2; 2], from: DVec2, [low, high]: [f64; 2]) -> DVec2 {
    let way = b - a;
    a + way * ((from - a).dot(way) / way.length_squared()).clamp(low, high)
}

/// The nearest place inside of a face with enough room around it.
fn inside(border: &[Vec<DVec2>], from: DVec2) -> Option<DVec2> {
    let sides: Vec<[DVec2; 2]> =
        border.iter().flat_map(|line| line.windows(2)).map(|ends| [ends[0], ends[1]]).collect();
    let Area { low, high } = Area::around(sides.iter().flatten().copied())?;
    let cell = (high - low) / GRID as f64;
    let middles = (0..GRID * GRID).map(|index| dvec2((index % GRID) as f64, (index / GRID) as f64) + 0.5);
    let places: Vec<(DVec2, f64)> = middles
        .map(|at| low + at * cell)
        .filter(|at| is_inside(&sides, *at))
        .map(|at| (at, sides.iter().map(|side| distance_to_line(at, *side)).fold(f64::INFINITY, f64::min)))
        .collect();
    let most = places.iter().map(|(_, room)| *room).fold(0.0, f64::max);
    let roomy = places.into_iter().filter(|(_, room)| *room >= COMFORTABLE.min(most / 2.0));
    roomy.map(|(at, _)| at).min_by(|a, b| a.distance(from).total_cmp(&b.distance(from)))
}

/// An odd number of lines lies to the right of a point inside.
fn is_inside(sides: &[[DVec2; 2]], at: DVec2) -> bool {
    let is_right =
        |[a, b]: &&[DVec2; 2]| (a.y > at.y) != (b.y > at.y) && a.x + (at.y - a.y) / (b.y - a.y) * (b.x - a.x) > at.x;
    sides.iter().filter(is_right).count() % 2 == 1
}
