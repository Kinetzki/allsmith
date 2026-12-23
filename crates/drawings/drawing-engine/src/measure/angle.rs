use allsmith_kernel_proto::{CurveKind, SurfaceKind};
use allsmith_shape_refs::ResolvedShape;
use glam::DVec3;

use super::{PARALLEL, SAME_POINT, outline::outline, target::Located};

/// Where the two shapes of an angle meet.
#[derive(Debug, Clone)]
pub struct Corner {
    /// `None` when the shapes are parallel and never meet.
    pub arms: Option<[Arm; 2]>,
    /// A point on each shape.
    pub points: [DVec3; 2],
}

/// One side of an angle.
#[derive(Debug, Clone)]
pub struct Arm {
    pub apex: DVec3,
    /// Points from the apex into the shape.
    pub along: DVec3,
    /// Points of the shape, where a helper line may start.
    pub reach: Vec<DVec3>,
}

enum Form {
    Line(DVec3),
    Plane(DVec3),
}

struct Side {
    form: Form,
    at: DVec3,
    reach: Vec<DVec3>,
}

/// Degrees between two straight edges or flat faces, on the side where the shapes lie.
///
/// Faces enclose the angle a protractor would show between them, inside a convex corner and
/// outside a concave one. Parallel edges are 0° apart.
pub fn between(a: &Located<'_>, b: &Located<'_>) -> Result<(f64, Corner), String> {
    let (a, b) = (side(a)?, side(b)?);
    let points = [a.at, b.at];
    let (degrees, rays) = match (&a.form, &b.form) {
        (Form::Line(d1), Form::Line(d2)) => lines(a.at, *d1, b.at, *d2),
        (Form::Plane(n1), Form::Plane(n2)) => planes(a.at, *n1, b.at, *n2),
        (Form::Line(d), Form::Plane(n)) => line_and_plane(a.at, *d, b.at, *n),
        (Form::Plane(n), Form::Line(d)) => {
            let (degrees, rays) = line_and_plane(b.at, *d, a.at, *n);
            (degrees, rays.map(|[line, plane]| [plane, line]))
        }
    };
    let arms = rays.map(|[(apex_a, along_a), (apex_b, along_b)]| {
        [Arm { apex: apex_a, along: along_a, reach: a.reach }, Arm { apex: apex_b, along: along_b, reach: b.reach }]
    });
    Ok((degrees, Corner { arms, points }))
}

type Ray = (DVec3, DVec3);

fn lines(p1: DVec3, d1: DVec3, p2: DVec3, d2: DVec3) -> (f64, Option<[Ray; 2]>) {
    if d1.cross(d2).length() < PARALLEL {
        return (0.0, None);
    }
    let across = d1.cross(d2);
    let between = p2 - p1;
    let apex1 = p1 + d1 * (between.cross(d2).dot(across) / across.length_squared());
    let apex2 = p2 + d2 * (between.cross(d1).dot(across) / across.length_squared());
    let (toward1, toward2) = ((p1 - apex1).dot(d1), (p2 - apex2).dot(d2));
    let mut ray1 = if toward1 < 0.0 { -d1 } else { d1 };
    let mut ray2 = if toward2 < 0.0 { -d2 } else { d2 };
    // An edge that crosses the other at its own middle lies on both sides, so take the sharp angle.
    if ray1.dot(ray2) < 0.0 {
        if toward1.abs() < SAME_POINT {
            ray1 = -ray1;
        } else if toward2.abs() < SAME_POINT {
            ray2 = -ray2;
        }
    }
    (degrees_between(ray1, ray2), Some([(apex1, ray1), (apex2, ray2)]))
}

fn planes(p1: DVec3, n1: DVec3, p2: DVec3, n2: DVec3) -> (f64, Option<[Ray; 2]>) {
    let degrees = 180.0 - degrees_between(n1, n2);
    let crease = n1.cross(n2);
    if crease.length() < PARALLEL {
        return (degrees, None);
    }
    let crease = crease.normalize();
    let middle = (p1 + p2) / 2.0;
    let cos = n1.dot(n2);
    let (h1, h2) = ((p1 - middle).dot(n1), (p2 - middle).dot(n2));
    let apex = middle + (n1 * (h1 - cos * h2) + n2 * (h2 - cos * h1)) / (1.0 - cos * cos);
    let is_in_front = (p1 - p2).dot(n2) > 0.0;
    let toward = |ray: DVec3, other: DVec3| if (ray.dot(other) > 0.0) == is_in_front { ray } else { -ray };
    let rays = [(apex, toward(crease.cross(n1), n2)), (apex, toward(crease.cross(n2), n1))];
    (degrees, Some(rays))
}

fn line_and_plane(p: DVec3, d: DVec3, on_plane: DVec3, n: DVec3) -> (f64, Option<[Ray; 2]>) {
    let steepness = d.dot(n);
    if steepness.abs() < PARALLEL {
        return (0.0, None);
    }
    let apex = p + d * ((on_plane - p).dot(n) / steepness);
    let ray = if (p - apex).dot(d) < 0.0 { -d } else { d };
    let shadow = ray.reject_from_normalized(n);
    let in_plane = if shadow.length() > PARALLEL { shadow } else { (on_plane - apex).reject_from_normalized(n) };
    let in_plane = in_plane.try_normalize().unwrap_or_else(|| n.any_orthonormal_vector());
    (degrees_between(ray, in_plane), Some([(apex, ray), (apex, in_plane)]))
}

/// Unlike an arc cosine, this stays exact near 0° and 180°.
fn degrees_between(a: DVec3, b: DVec3) -> f64 {
    a.cross(b).length().atan2(a.dot(b)).to_degrees()
}

fn side(located: &Located<'_>) -> Result<Side, String> {
    let placed = &located.placed;
    match located.shape {
        ResolvedShape::Edge(edge) if edge.curve == CurveKind::Line => Ok(Side {
            form: Form::Line(placed.direction(edge.direction)?),
            at: placed.point(edge.origin),
            reach: vec![placed.point(edge.start), placed.point(edge.end)],
        }),
        ResolvedShape::Face(face) if face.surface == SurfaceKind::Plane => {
            let at = placed.point(face.origin);
            Ok(Side { form: Form::Plane(placed.direction(face.direction)?), at, reach: outline(located, at) })
        }
        _ => Err("an angle needs straight edges or flat faces".to_owned()),
    }
}
