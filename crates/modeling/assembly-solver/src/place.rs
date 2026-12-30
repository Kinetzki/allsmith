//! Faces and edges as places where something can be held.

use allsmith_doc_model::ShapeRef;
use allsmith_kernel_proto::Topology;
use allsmith_shape_refs::{ResolvedShape, resolve_in};
use glam::DVec3;

use crate::{frame::frame_of, pose::Pose};

/// How far apart two places may be to count as the same one, in millimetres (A756). It is also how much their radii
/// may differ.
const NEAR: f64 = 0.01;
/// The same for their directions, in degrees.
const ALIGNED: f64 = 0.1;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Place<'a> {
    shape: ResolvedShape<'a>,
    pub frame: Pose,
}

impl<'a> Place<'a> {
    fn new(shape: ResolvedShape<'a>) -> Result<Self, String> {
        Ok(Self { shape, frame: frame_of(shape)? })
    }

    pub fn find(reference: &ShapeRef, topology: &'a Topology) -> Result<Self, String> {
        Self::new(resolve_in(reference, topology).map_err(|error| error.to_string())?)
    }

    pub fn all(topology: &'a Topology) -> impl Iterator<Item = Self> {
        let faces = topology.bodies.iter().flat_map(|body| &body.faces).map(ResolvedShape::Face);
        let edges = topology.bodies.iter().flat_map(|body| &body.edges).map(ResolvedShape::Edge);
        faces.chain(edges).filter_map(|shape| Self::new(shape).ok())
    }

    pub fn reference(&self) -> &'a ShapeRef {
        match self.shape {
            ResolvedShape::Face(face) => &face.reference,
            ResolvedShape::Edge(edge) => &edge.reference,
        }
    }

    /// Only of what is round.
    pub fn radius(&self) -> Option<f64> {
        match self.shape {
            ResolvedShape::Face(face) => face.radius,
            ResolvedShape::Edge(edge) => edge.radius,
        }
    }

    pub fn is_same_kind(&self, other: &Self) -> bool {
        match (self.shape, other.shape) {
            (ResolvedShape::Face(face), ResolvedShape::Face(other)) => face.surface == other.surface,
            (ResolvedShape::Edge(edge), ResolvedShape::Edge(other)) => edge.curve == other.curve,
            _ => false,
        }
    }

    pub fn has_same_radius(&self, other: &Self) -> bool {
        match (self.radius(), other.radius()) {
            (Some(radius), Some(other)) => (radius - other).abs() <= NEAR,
            (radius, other) => radius.is_none() && other.is_none(),
        }
    }

    /// Whether the areas or the lengths are the same, to one in a hundred.
    pub fn is_as_large(&self, other: &Self) -> bool {
        let [size, other] = [self, other].map(|place| match place.shape {
            ResolvedShape::Face(face) => face.area,
            ResolvedShape::Edge(edge) => edge.length,
        });
        (size - other).abs() <= 0.01 * size.max(other)
    }
}

pub(crate) fn is_same_place(a: Pose, b: Pose) -> bool {
    a.translation.distance(b.translation) <= NEAR && a.rotation.angle_between(b.rotation) <= ALIGNED.to_radians()
}

/// The same for what is round, where a turn about the axis changes nothing.
pub(crate) fn is_same_round_place(a: Pose, b: Pose) -> bool {
    a.translation.distance(b.translation) <= NEAR && is_parallel(a, b)
}

pub(crate) fn is_level(a: Pose, b: Pose) -> bool {
    (b.translation - a.translation).dot(axis(a)).abs() <= NEAR
}

pub(crate) fn is_parallel(a: Pose, b: Pose) -> bool {
    axis(a).angle_between(axis(b)) <= ALIGNED.to_radians()
}

fn axis(pose: Pose) -> DVec3 {
    pose.rotation * DVec3::Z
}
