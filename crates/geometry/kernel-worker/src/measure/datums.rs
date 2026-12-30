//! The planes, axes, lines and centres of faces and edges, and how they lie to each other.

use allsmith_doc_model::Point3;
use allsmith_kernel_proto::{CurveKind, Datum, DatumDistance, EdgeInfo, FaceInfo, SurfaceKind};
use glam::{DAffine3, DVec3};

/// Directions that differ by less than this many radians are parallel. Files round theirs more than OCCT does.
const PARALLEL: f64 = 1e-5;

/// Distances that differ by less than this many millimetres are the same.
const ALIKE: f64 = 1e-6;

/// `direction` is that of an axis or a line, the normal of a plane, or for a centre the axis it lies on.
#[derive(Debug, Clone, Copy)]
pub struct Place {
    datum: Datum,
    origin: DVec3,
    direction: DVec3,
}

impl Place {
    fn new(datum: Datum, origin: Point3, direction: Point3) -> Self {
        Self { datum, origin: DVec3::from_array(origin), direction: DVec3::from_array(direction) }
    }

    pub fn moved(self, placement: &DAffine3) -> Self {
        let (origin, direction) =
            (placement.transform_point3(self.origin), placement.transform_vector3(self.direction));
        Self { origin, direction, ..self }
    }
}

pub fn of_face(face: &FaceInfo) -> Vec<Place> {
    let place = |datum| vec![Place::new(datum, face.origin, face.direction)];
    match face.surface {
        SurfaceKind::Plane => place(Datum::Plane),
        SurfaceKind::Cylinder | SurfaceKind::Cone | SurfaceKind::Torus => place(Datum::Axis),
        SurfaceKind::Sphere => place(Datum::Center),
        SurfaceKind::Other => Vec::new(),
    }
}

pub fn of_edge(edge: &EdgeInfo) -> Vec<Place> {
    let place = |datum| Place::new(datum, edge.origin, edge.direction);
    match edge.curve {
        CurveKind::Line => vec![place(Datum::Line)],
        CurveKind::Circle => vec![place(Datum::Center), place(Datum::Axis)],
        CurveKind::Other => Vec::new(),
    }
}

/// Between 0 and 90 degrees. A hole that goes straight into a face is at 90 degrees to it.
pub fn angle(first: &[Place], second: &[Place]) -> Option<f64> {
    let directed = |places: &[Place]| places.iter().copied().find(|place| place.datum != Datum::Center);
    let (a, b) = (directed(first)?, directed(second)?);
    let between = a.direction.cross(b.direction).length().atan2(a.direction.dot(b.direction).abs()).to_degrees();
    let one_is_a_plane = (a.datum == Datum::Plane) != (b.datum == Datum::Plane);
    Some(if one_is_a_plane { 90.0 - between } else { between })
}

/// Of what both have, such as the axes of a hole and of its edge. If they have nothing in common, of the first that
/// can be told, such as the centre of a round edge and a plane.
pub fn distances(first: &[Place], second: &[Place]) -> Vec<DatumDistance> {
    let pairs = || first.iter().flat_map(|a| second.iter().map(move |b| (a, b)));
    let apart =
        |(a, b): (&Place, &Place)| Some(DatumDistance { from: a.datum, to: b.datum, distance: distance(a, b)? });
    let mut found: Vec<DatumDistance> = pairs().filter(|(a, b)| a.datum == b.datum).filter_map(apart).collect();
    // The axes of round edges at the same height are as far apart as their centres.
    found.dedup_by(|axes, centers| (axes.distance - centers.distance).abs() < ALIKE);
    if found.is_empty() {
        found.extend(pairs().find_map(apart));
    }
    found
}

/// Nothing for planes and lines that are not parallel, because they meet somewhere or pass each other. Only for axes
/// it is still of interest how closely they do.
fn distance(a: &Place, b: &Place) -> Option<f64> {
    use Datum::{Axis, Center, Line, Plane};
    let (a, b) = if a.datum <= b.datum { (a, b) } else { (b, a) };
    let across = b.origin - a.origin;
    let normal = a.direction.cross(b.direction);
    let is_parallel = normal.length() < PARALLEL;
    let lies_along = a.direction.dot(b.direction).abs() < PARALLEL;
    let to_the_side = across.reject_from_normalized(a.direction).length();
    match (a.datum, b.datum) {
        (Plane, Plane) if is_parallel => Some(across.dot(a.direction).abs()),
        (Plane, Axis | Line) if lies_along => Some(across.dot(a.direction).abs()),
        (Plane, Center) => Some(across.dot(a.direction).abs()),
        (Axis | Line, Axis | Line) if is_parallel => Some(to_the_side),
        (Axis, Axis) => Some(across.dot(normal.normalize()).abs()),
        (Axis | Line, Center) => Some(to_the_side),
        (Center, Center) => Some(across.length()),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place(datum: Datum, origin: Point3, direction: Point3) -> Place {
        Place::new(datum, origin, DVec3::from_array(direction).normalize().to_array())
    }

    fn told(first: &[Place], second: &[Place]) -> Vec<(Datum, Datum, f64)> {
        let forth = distances(first, second);
        let back = distances(second, first);
        assert!(forth.iter().zip(&back).all(|(a, b)| (a.distance - b.distance).abs() < 1e-9), "{forth:?}, {back:?}");
        let rounded = |found: DatumDistance| (found.from, found.to, (found.distance * 1e6).round() / 1e6);
        forth.into_iter().map(rounded).collect()
    }

    const UP: Point3 = [0.0, 0.0, 1.0];
    const ALONG: Point3 = [1.0, 0.0, 0.0];

    #[test]
    fn t_worker_32_datums_tell_their_distance_where_there_is_one() {
        use Datum::{Axis, Center, Line, Plane};
        let floor = [place(Plane, [5.0, 5.0, 0.0], UP)];
        let round_edge = |origin: Point3, axis: Point3| [place(Center, origin, axis), place(Axis, origin, axis)];
        for (name, first, second, expected) in [
            (
                "two planes",
                vec![place(Plane, [9.0, 0.0, 4.0], [0.0, 0.0, -1.0])],
                floor.to_vec(),
                vec![(Plane, Plane, 4.0)],
            ),
            ("two planes that meet", vec![place(Plane, [0.0; 3], ALONG)], floor.to_vec(), vec![]),
            (
                "an axis along a plane",
                vec![place(Axis, [0.0, 0.0, 3.0], ALONG)],
                floor.to_vec(),
                vec![(Axis, Plane, 3.0)],
            ),
            ("an axis into a plane", vec![place(Axis, [0.0, 0.0, 3.0], UP)], floor.to_vec(), vec![]),
            (
                "a line along a plane",
                vec![place(Line, [0.0, 0.0, 3.0], ALONG)],
                floor.to_vec(),
                vec![(Line, Plane, 3.0)],
            ),
            (
                "a ball and a plane",
                vec![place(Center, [0.0, 0.0, -2.0], UP)],
                floor.to_vec(),
                vec![(Center, Plane, 2.0)],
            ),
            (
                "parallel axes",
                vec![place(Axis, [3.0, 4.0, 9.0], UP)],
                vec![place(Axis, [0.0, 0.0, -9.0], [0.0, 0.0, -1.0])],
                vec![(Axis, Axis, 5.0)],
            ),
            (
                "crossed axes",
                vec![place(Axis, [1.0, 2.0, 7.0], ALONG)],
                vec![place(Axis, [8.0, 0.0, 1.0], [0.0, 1.0, 0.0])],
                vec![(Axis, Axis, 6.0)],
            ),
            (
                "an axis along a line",
                vec![place(Axis, [0.0, 2.0, 0.0], ALONG)],
                vec![place(Line, [7.0, 0.0, 0.0], ALONG)],
                vec![(Axis, Line, 2.0)],
            ),
            (
                "crossed lines",
                vec![place(Line, [0.0; 3], ALONG)],
                vec![place(Line, [0.0, 0.0, 1.0], [0.0, 1.0, 0.0])],
                vec![],
            ),
            (
                "two balls",
                vec![place(Center, [0.0; 3], UP)],
                vec![place(Center, [2.0, 3.0, 6.0], ALONG)],
                vec![(Center, Center, 7.0)],
            ),
            (
                "a ball and an axis",
                vec![place(Center, [0.0, 4.0, 0.0], UP)],
                vec![place(Axis, [9.0, 0.0, 3.0], ALONG)],
                vec![(Center, Axis, 5.0)],
            ),
        ] {
            assert_eq!(told(&first, &second), expected, "{name}");
        }
        for (name, first, second, expected) in [
            ("at one height", round_edge([0.0; 3], UP), round_edge([3.0, 4.0, 0.0], UP), vec![(Center, Center, 5.0)]),
            (
                "at two heights",
                round_edge([0.0; 3], UP),
                round_edge([3.0, 0.0, 4.0], UP),
                vec![(Center, Center, 5.0), (Axis, Axis, 3.0)],
            ),
        ] {
            assert_eq!(told(&first, &second), expected, "round edges {name}");
        }
        let edge = round_edge([0.0, 0.0, 6.0], UP);
        assert_eq!(told(&edge, &floor), [(Center, Plane, 6.0)]);
        assert_eq!(told(&edge, &[place(Axis, [2.0, 0.0, 0.0], UP)]), [(Axis, Axis, 2.0)]);
        assert_eq!(told(&edge, &[]), []);
    }

    #[test]
    fn t_worker_32_angles_go_from_0_to_90_degrees() {
        use Datum::{Axis, Center, Line, Plane};
        let slanted = [1.0, 0.0, 3.0_f64.sqrt()];
        for (first, second, expected) in [
            ((Plane, UP), (Plane, [0.0, 0.0, -1.0]), Some(0.0)),
            ((Plane, UP), (Plane, slanted), Some(30.0)),
            ((Plane, UP), (Axis, UP), Some(90.0)),
            ((Plane, UP), (Axis, ALONG), Some(0.0)),
            ((Line, slanted), (Plane, UP), Some(60.0)),
            ((Axis, ALONG), (Line, slanted.map(|part| -part)), Some(60.0)),
            ((Center, UP), (Plane, UP), None),
        ] {
            let [a, b] = [first, second].map(|(datum, direction)| [place(datum, [1.0, 2.0, 3.0], direction)]);
            match (angle(&a, &b), expected) {
                (Some(angle), Some(expected)) => assert!((angle - expected).abs() < 1e-9, "{angle}, not {expected}"),
                (angle, expected) => assert_eq!(angle, expected),
            }
        }
        let edge = [place(Center, [0.0; 3], UP), place(Axis, [0.0; 3], UP)];
        assert_eq!(angle(&edge, &[place(Plane, [0.0; 3], UP)]), Some(90.0));
    }
}
