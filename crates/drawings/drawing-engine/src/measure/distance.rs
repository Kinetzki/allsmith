use allsmith_kernel_proto::{CurveKind, SurfaceKind};
use allsmith_shape_refs::ResolvedShape;
use glam::DVec3;

use super::{PARALLEL, circle, outline::outline, target::Located};
use crate::view_frame::ROUNDED_VIEW;

/// Shorter distances read 0 on the sheet.
const READS_ZERO: f64 = 0.005;

/// One end of a measured distance.
#[derive(Debug, Clone)]
pub struct Anchor {
    /// The two feet of a distance are exactly as far apart as its value.
    pub foot: DVec3,
    /// Other points of the same shape, where a helper line may start.
    pub reach: Vec<DVec3>,
}

/// What a shape amounts to when a distance to it is taken.
#[derive(Clone, Copy)]
enum Form {
    Point,
    Line { along: DVec3 },
    Plane { normal: DVec3 },
}

struct Site {
    form: Form,
    at: DVec3,
    reach: Vec<DVec3>,
}

/// The length of a straight edge, without what lies along `depth`.
pub fn length(located: &Located<'_>, depth: Option<DVec3>) -> Result<(f64, [Anchor; 2]), String> {
    match located.shape {
        ResolvedShape::Edge(edge) if edge.curve == CurveKind::Line => {
            let ends = [edge.start, edge.end].map(|point| located.placed.point(point));
            let seen = depth.map_or(ends, |depth| ends.map(|end| end.reject_from_normalized(depth)));
            Ok((shown_length(ends, seen)?, seen.map(|foot| Anchor { foot, reach: vec![foot] })))
        }
        ResolvedShape::Edge(_) => Err("a length needs a straight edge".to_owned()),
        ResolvedShape::Face(_) => Err("a length needs a straight edge, or a second shape to measure to".to_owned()),
    }
}

/// The distance between two shapes, square to the straight or flat ones and without what lies
/// along `depth`.
pub fn between(a: &Located<'_>, b: &Located<'_>, depth: Option<DVec3>) -> Result<(f64, [Anchor; 2]), String> {
    let (mut a, mut b) = (site(a)?, site(b)?);
    let slant = match (a.form, b.form) {
        (Form::Point, _) | (_, Form::Point) => 0.0,
        (Form::Line { along: a }, Form::Line { along: b }) | (Form::Plane { normal: a }, Form::Plane { normal: b }) => {
            a.cross(b).length()
        }
        (Form::Line { along }, Form::Plane { normal }) | (Form::Plane { normal }, Form::Line { along }) => {
            along.dot(normal).abs()
        }
    };
    if slant > PARALLEL {
        return Err("the two shapes are not parallel, so there is no single distance between them".to_owned());
    }
    let ends = feet(&a, &b);
    if let Some(depth) = depth {
        if let (Form::Plane { normal }, _) | (_, Form::Plane { normal }) = (a.form, b.form) {
            must_show_to_scale(normal, depth)?;
        } else {
            a.flatten(depth);
            b.flatten(depth);
        }
    }
    let seen = feet(&a, &b);
    let value = shown_length(ends, seen)?;
    let [foot_a, foot_b] = seen;
    Ok((value, [Anchor { foot: foot_a, reach: a.reach }, Anchor { foot: foot_b, reach: b.reach }]))
}

fn feet(a: &Site, b: &Site) -> [DVec3; 2] {
    if b.form.extent() < a.form.extent() { [a.nearest_to(b.at), b.at] } else { [a.at, b.nearest_to(a.at)] }
}

/// The distance to a flat face runs along its normal. A view along the face shows all of it, and
/// one from straight ahead shows it as a note with an arrow. Any other view would draw it too short.
fn must_show_to_scale(normal: DVec3, depth: DVec3) -> Result<(), String> {
    let (along, across) = (normal.dot(depth).abs(), normal.cross(depth).length());
    if along.min(across) > ROUNDED_VIEW {
        return Err("this view shows the flat face at an angle; a view along the face shows the distance".to_owned());
    }
    Ok(())
}

/// How far apart the feet are in the view, or why the view shows nothing of the distance.
fn shown_length(ends: [DVec3; 2], seen: [DVec3; 2]) -> Result<f64, String> {
    let [real, value] = [ends, seen].map(|[from, to]| from.distance(to));
    if value < READS_ZERO && real >= READS_ZERO {
        return Err("this view looks straight along the measured distance; a view from the side shows it".to_owned());
    }
    Ok(value)
}

impl Form {
    fn extent(self) -> u8 {
        match self {
            Self::Point => 0,
            Self::Line { .. } => 1,
            Self::Plane { .. } => 2,
        }
    }
}

impl Site {
    /// Leaves out what lies along `depth`. A line that runs that way becomes a point.
    fn flatten(&mut self, depth: DVec3) {
        self.at = self.at.reject_from_normalized(depth);
        if let Form::Line { along } = self.form {
            let flat = along.reject_from_normalized(depth);
            self.form = if flat.length() > ROUNDED_VIEW { Form::Line { along: flat.normalize() } } else { Form::Point };
        }
    }

    fn nearest_to(&self, point: DVec3) -> DVec3 {
        match self.form {
            Form::Point => self.at,
            Form::Line { along } => self.at + along * (point - self.at).dot(along),
            Form::Plane { normal } => point - normal * (point - self.at).dot(normal),
        }
    }
}

/// Round edges count as their centre and round faces as their axis.
fn site(located: &Located<'_>) -> Result<Site, String> {
    let placed = &located.placed;
    match located.shape {
        ResolvedShape::Edge(edge) => {
            let at = placed.point(edge.origin);
            match edge.curve {
                CurveKind::Line => {
                    let reach = vec![placed.point(edge.start), placed.point(edge.end)];
                    Ok(Site { form: Form::Line { along: placed.direction(edge.direction)? }, at, reach })
                }
                CurveKind::Circle => Ok(Site { form: Form::Point, at, reach: vec![at] }),
                CurveKind::Other => Err("a distance needs straight, flat or round shapes".to_owned()),
            }
        }
        ResolvedShape::Face(face) => {
            let at = placed.point(face.origin);
            match face.surface {
                SurfaceKind::Plane => {
                    let normal = placed.direction(face.direction)?;
                    Ok(Site { form: Form::Plane { normal }, at, reach: outline(located, at) })
                }
                SurfaceKind::Cylinder | SurfaceKind::Cone | SurfaceKind::Torus => {
                    let rims = located.face_edges().into_iter().filter_map(|edge| circle::of_edge(edge, placed).ok());
                    let reach = std::iter::once(at).chain(rims.map(|rim| rim.centre)).collect();
                    Ok(Site { form: Form::Line { along: placed.direction(face.direction)? }, at, reach })
                }
                SurfaceKind::Sphere => Ok(Site { form: Form::Point, at, reach: vec![at] }),
                SurfaceKind::Other => Err("a distance needs straight, flat or round shapes".to_owned()),
            }
        }
    }
}
