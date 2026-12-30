use std::collections::HashSet;

use allsmith_kernel_proto::SectionPlane;
use allsmith_occt_bridge::{
    BooleanKind, Frame, Loop, Origin, Region, Relation, Segment, SegmentKind, Shape, boolean, extrude, profile,
};
use glam::{DAffine3, DVec3};

use super::Cut;
use crate::error::{Attempt, Rejection, Result, rejected};

/// A plane this close to a body's end does not cut it.
const TOUCHING: f64 = 1e-6;

pub struct Plane {
    origin: DVec3,
    normal: DVec3,
}

/// Where a box lies. A section takes away what is in front of its plane.
#[derive(Debug, PartialEq, Eq)]
pub enum Side {
    Behind,
    Through,
    InFront,
}

impl Plane {
    /// Its normal, and how far it is from the origin along that.
    pub fn normal_form(&self) -> (DVec3, f64) {
        (self.normal, self.origin.dot(self.normal))
    }

    /// The plane in the coordinates of a part that stands at `placement`.
    pub fn seen_from(&self, placement: &DAffine3) -> Self {
        let back = placement.inverse();
        Self { origin: back.transform_point3(self.origin), normal: back.transform_vector3(self.normal) }
    }

    /// Of the box between two corners.
    pub fn side(&self, low: DVec3, high: DVec3) -> Side {
        let height = (low.midpoint(high) - self.origin).dot(self.normal);
        let reach = ((high - low) / 2.0).dot(self.normal.abs());
        if height + reach <= TOUCHING {
            Side::Behind
        } else if height - reach >= -TOUCHING {
            Side::InFront
        } else {
            Side::Through
        }
    }
}

pub fn plane(section: &SectionPlane) -> Result<Plane> {
    let origin = DVec3::from_array(section.origin);
    let normal = DVec3::from_array(section.normal).try_normalize();
    match normal {
        Some(normal) if origin.is_finite() => Ok(Plane { origin, normal }),
        _ => Err(rejected("the section plane needs a position and a direction")),
    }
}

/// What is left of a body behind the plane, or `None` when all of it is in front.
pub fn cut(shape: &Shape, plane: &Plane) -> Result<Option<Cut>> {
    let measures = shape.measure().map_err(Rejection::from)?;
    let (low, high) = (DVec3::from_array(measures.bounds_min), DVec3::from_array(measures.bounds_max));
    match plane.side(low, high) {
        Side::Behind => return Ok(Some(Cut { shape: shape.clone(), faces: vec![] })),
        Side::InFront => return Ok(None),
        Side::Through => {}
    }

    // A block in front of the plane, larger than the body in every direction.
    let center = low.midpoint(high);
    let height = (center - plane.origin).dot(plane.normal);
    let size = low.distance(high) * 2.0 + 1.0;
    let frame = Frame {
        origin: (center - plane.normal * height).to_array(),
        x_direction: plane.normal.any_orthonormal_vector().to_array(),
        normal: plane.normal.to_array(),
    };
    let base = profile(&frame, &[square(size)]).map_err(Rejection::from)?;
    let block = extrude(&base.shape, (plane.normal * size).to_array()).map_err(Rejection::from)?;
    let Some(built) =
        boolean(shape, std::slice::from_ref(&block.shape), BooleanKind::Cut).attempt("the section could not be cut")?
    else {
        return Ok(None);
    };
    let base = block.origins.iter().find(|origin| origin.relation == Relation::Start).map(|origin| origin.face);
    let is_kept_from = |operand: u32, origin: &Origin| origin.operand == operand && origin.relation == Relation::Kept;
    // A face of the body that lies in the plane is seen, not cut.
    let seen = built.origins.iter().filter(|origin| is_kept_from(0, origin)).map(|origin| origin.face);
    let seen: HashSet<u32> = seen.collect();
    let is_cut =
        |origin: &&Origin| is_kept_from(1, origin) && Some(origin.source) == base && !seen.contains(&origin.face);
    let mut faces: Vec<u32> = built.origins.iter().filter(is_cut).map(|origin| origin.face).collect();
    faces.sort_unstable();
    faces.dedup();
    Ok(Some(Cut { shape: built.shape, faces }))
}

fn square(half: f64) -> Region {
    let corners = [[-half, -half], [half, -half], [half, half], [-half, half]];
    let side = |i: usize| Segment {
        kind: SegmentKind::Line,
        start: corners[i],
        end: corners[(i + 1) % 4],
        center: [0.0; 2],
        radius: 0.0,
        clockwise: false,
    };
    Region { loops: vec![Loop { segments: (0..4).map(side).collect() }] }
}
