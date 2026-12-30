use std::f64::consts::TAU;

use allsmith_kernel_proto::{CurveKind, EdgeInfo, FaceInfo, SurfaceKind};
use allsmith_shape_refs::ResolvedShape;
use glam::DVec3;

use super::{
    SAME_POINT,
    target::{Located, Placed},
};

/// A circle or arc in space, or the outline of a sphere.
#[derive(Debug, Clone)]
pub struct Circle {
    pub centre: DVec3,
    pub radius: f64,
    /// `None` for a sphere, whose outline faces every viewer.
    pub plane: Option<CirclePlane>,
    /// Centres of all circles that bound the same round face.
    pub rims: Vec<DVec3>,
}

/// Angles run from `x` towards `y`, in radians.
#[derive(Debug, Clone, Copy)]
pub struct CirclePlane {
    pub x: DVec3,
    pub y: DVec3,
    pub start: f64,
    pub sweep: f64,
}

impl CirclePlane {
    pub fn is_closed(&self) -> bool {
        self.sweep >= TAU - 1e-6
    }
}

impl Circle {
    /// Points along the curve, close enough together to find its extremes.
    pub fn samples(&self) -> Vec<DVec3> {
        const STEPS: u32 = 72;
        let Some(plane) = self.plane else { return vec![self.centre] };
        let at = |step: u32| {
            let (sin, cos) = (plane.start + plane.sweep * f64::from(step) / f64::from(STEPS)).sin_cos();
            self.centre + (plane.x * cos + plane.y * sin) * self.radius
        };
        (0..=STEPS).map(at).collect()
    }

    /// The centre of a full circle, or the middle of an arc.
    pub fn middle(&self) -> DVec3 {
        let arc = self.plane.filter(|plane| !plane.is_closed());
        arc.map_or(self.centre, |CirclePlane { x, y, start, sweep }| {
            let (sin, cos) = (start + sweep / 2.0).sin_cos();
            self.centre + (x * cos + y * sin) * self.radius
        })
    }
}

/// The circle behind a round edge or face.
pub fn of(located: &Located<'_>) -> Result<Circle, String> {
    match located.shape {
        ResolvedShape::Edge(edge) => of_edge(edge, &located.placed),
        ResolvedShape::Face(face) => of_face(face, located),
    }
}

/// The circle of an edge, or why it has none.
pub fn of_edge(edge: &EdgeInfo, placed: &Placed) -> Result<Circle, String> {
    let (CurveKind::Circle, Some(radius)) = (edge.curve, edge.radius) else {
        return Err("a radius or diameter needs a circular edge or a round face".to_owned());
    };
    let axis = placed.direction(edge.direction)?;
    let x = placed.direction(edge.x_direction)?;
    let centre = placed.point(edge.origin);
    let y = axis.cross(x);
    let angle_of = |point: [f64; 3]| {
        let arm = placed.point(point) - centre;
        arm.dot(y).atan2(arm.dot(x))
    };
    let turn = edge.length / radius;
    let (start, sweep) = if turn >= TAU - 1e-6 || placed.point(edge.start).distance(placed.point(edge.end)) < SAME_POINT
    {
        (0.0, TAU)
    } else {
        // The edge may run either way around its axis. Its length tells which of the two arcs
        // between the end points it is.
        let (from, to) = (angle_of(edge.start), angle_of(edge.end));
        let forward = (to - from).rem_euclid(TAU);
        let backward = TAU - forward;
        if (forward - turn).abs() <= (backward - turn).abs() { (from, forward) } else { (to, backward) }
    };
    Ok(Circle { centre, radius, plane: Some(CirclePlane { x, y, start, sweep }), rims: vec![centre] })
}

fn of_face(face: &FaceInfo, located: &Located<'_>) -> Result<Circle, String> {
    let placed = &located.placed;
    let centre = placed.point(face.origin);
    match (face.surface, face.radius) {
        (SurfaceKind::Sphere, Some(radius)) => Ok(Circle { centre, radius, plane: None, rims: vec![centre] }),
        (SurfaceKind::Cylinder, Some(radius)) => {
            let axis = placed.direction(face.direction)?;
            let mut rims: Vec<Circle> = located
                .face_edges()
                .into_iter()
                .filter_map(|edge| of_edge(edge, placed).ok())
                .filter(|rim| (rim.radius - radius).abs() < SAME_POINT * radius.max(1.0))
                .filter(|rim| (rim.centre - centre).cross(axis).length() < 1e-4 * radius.max(1.0))
                .collect();
            let centres: Vec<DVec3> = rims.iter().map(|rim| rim.centre).collect();
            if rims.is_empty() {
                let x = placed.direction(face.x_direction)?;
                let plane = CirclePlane { x, y: axis.cross(x), start: 0.0, sweep: TAU };
                return Ok(Circle { centre, radius, plane: Some(plane), rims: vec![centre] });
            }
            Ok(Circle { rims: centres, ..rims.swap_remove(0) })
        }
        (SurfaceKind::Cone | SurfaceKind::Torus, _) => {
            Err("this face has no single radius; dimension one of its circular edges instead".to_owned())
        }
        _ => Err("a radius or diameter needs a circular edge or a round face".to_owned()),
    }
}
