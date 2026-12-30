use allsmith_doc_model::{BodyId, FeatureId, Point3, ShapeKind, ShapeRef};
use allsmith_kernel_proto::{BodyTopology, CurveKind, EdgeInfo, FaceInfo, SurfaceKind, Topology};
use allsmith_shape_refs::names::edge_name;
use glam::DVec3;
use uuid::Uuid;

pub fn face_ref(name: &str, neighbors: &[&str]) -> ShapeRef {
    reference(ShapeKind::Face, name, neighbors)
}

pub fn edge_ref(name: &str, neighbors: &[&str]) -> ShapeRef {
    reference(ShapeKind::Edge, name, neighbors)
}

fn reference(kind: ShapeKind, name: &str, neighbors: &[&str]) -> ShapeRef {
    ShapeRef { kind, name: name.to_owned(), neighbors: neighbors.iter().map(|name| (*name).to_owned()).collect() }
}

/// Gives every edge the neighbours that the worker gives it: the faces beside it and those that
/// it only touches with an end.
pub fn topology(faces: Vec<FaceInfo>, mut edges: Vec<EdgeInfo>) -> Topology {
    let named: Vec<([Point3; 2], Vec<String>)> =
        edges.iter().map(|edge| ([edge.start, edge.end], edge.reference.neighbors.clone())).collect();
    for edge in &mut edges {
        let meets = |ends: &[Point3; 2]| ends.contains(&edge.start) || ends.contains(&edge.end);
        let mut around: Vec<String> =
            named.iter().filter(|(ends, _)| meets(ends)).flat_map(|(_, sides)| sides.clone()).collect();
        around.sort_unstable();
        around.dedup();
        edge.reference.neighbors = around;
    }
    let body = BodyId { feature: FeatureId(Uuid::nil()), index: 0 };
    let bounds = [0.0; 3];
    Topology {
        bodies: vec![BodyTopology {
            body,
            volume: 1.0,
            area: 1.0,
            center: bounds,
            bounds_min: bounds,
            bounds_max: bounds,
            faces,
            edges,
        }],
    }
}

pub fn plane(name: &str, origin: Point3, normal: Point3) -> FaceInfo {
    face(name, SurfaceKind::Plane, origin, normal, None)
}

pub fn cylinder(name: &str, origin: Point3, axis: Point3, radius: f64) -> FaceInfo {
    face(name, SurfaceKind::Cylinder, origin, axis, Some(radius))
}

pub fn face(name: &str, surface: SurfaceKind, origin: Point3, direction: Point3, radius: Option<f64>) -> FaceInfo {
    let axis = DVec3::from_array(direction).normalize();
    FaceInfo {
        reference: face_ref(name, &[]),
        surface,
        origin,
        direction: axis.to_array(),
        x_direction: axis.any_orthonormal_vector().to_array(),
        area: 1.0,
        radius,
    }
}

/// `between` names the two faces that meet in the edge.
pub fn line(start: Point3, end: Point3, between: [&str; 2]) -> EdgeInfo {
    let (from, to) = (DVec3::from_array(start), DVec3::from_array(end));
    let direction = (to - from).normalize();
    EdgeInfo {
        reference: edge_ref(&edge_name(between[0], between[1]), &between),
        curve: CurveKind::Line,
        start,
        end,
        origin: ((from + to) / 2.0).to_array(),
        direction: direction.to_array(),
        x_direction: direction.any_orthonormal_vector().to_array(),
        length: from.distance(to),
        radius: None,
    }
}

/// An arc around +Z from `from` to `to` degrees, measured from +X.
pub fn arc(centre: Point3, radius: f64, [from, to]: [f64; 2], between: [&str; 2]) -> EdgeInfo {
    let at = |degrees: f64| {
        let (sin, cos) = degrees.to_radians().sin_cos();
        [centre[0] + radius * cos, centre[1] + radius * sin, centre[2]]
    };
    EdgeInfo {
        reference: edge_ref(&edge_name(between[0], between[1]), &between),
        curve: CurveKind::Circle,
        start: at(from),
        end: at(to),
        origin: centre,
        direction: [0.0, 0.0, 1.0],
        x_direction: [1.0, 0.0, 0.0],
        length: radius * (to - from).to_radians(),
        radius: Some(radius),
    }
}
