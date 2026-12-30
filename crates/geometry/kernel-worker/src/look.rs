//! A quick look at the triangles of parts, to find the bodies that may share volume, and where they are closest.

use allsmith_occt_bridge::{BodyPair, Bounds, Distance, Meshed, OcctError, Shape, bounds, near_bodies, nearest};
use glam::{DAffine3, DVec3};

use crate::{placement::rows, state::Body};

/// How far triangles may stray from their surface in millimetres, and the largest angle between
/// neighbouring ones in radians. Fine enough to show a component from close by.
pub const LINEAR: f64 = 0.05;
const ANGULAR: f64 = 0.5;

/// Where two surfaces meet, their triangles can be twice `LINEAR` apart. OCCT takes that for a
/// guide rather than a limit, so it is doubled once more.
const TOLERANCE: f64 = 4.0 * LINEAR;

pub fn meshed(shape: &Shape) -> Result<Meshed, OcctError> {
    Meshed::new(shape, LINEAR, ANGULAR.to_degrees())
}

/// The bodies of a part with their triangles.
pub struct Look {
    bodies: Vec<Meshed>,
    /// `None` for a part without bodies.
    bounds: Option<Bounds>,
}

impl Look {
    pub fn new(bodies: Vec<Meshed>) -> Result<Self, OcctError> {
        let bounds = if bodies.is_empty() { None } else { Some(bounds(&bodies)?) };
        Ok(Self { bodies, bounds })
    }

    pub fn at(bodies: &[Body]) -> Result<Self, OcctError> {
        Self::new(bodies.iter().map(|body| meshed(&body.solid.shape)).collect::<Result<_, _>>()?)
    }

    /// In the order of the part's own bodies.
    pub fn bodies(&self) -> &[Meshed] {
        &self.bodies
    }

    /// Whether the boxes around both parts meet, or have no more than `gap` between them. `placement` is that of the
    /// other part as seen from this one.
    pub fn is_near(&self, other: &Self, placement: &DAffine3, gap: f64) -> bool {
        let boxes = self.bounds.as_ref().zip(other.bounds.as_ref());
        boxes.is_some_and(|(a, b)| shared_width([a.min, a.max], [b.min, b.max], placement) > -(TOLERANCE + gap))
    }

    /// Every pair of bodies that shares volume is among them, but also pairs that only touch.
    pub fn near_bodies(&self, other: &Self, placement: &DAffine3) -> Result<Vec<BodyPair>, OcctError> {
        near_bodies(&self.bodies, &other.bodies, &rows(placement), TOLERANCE)
    }

    /// Where both are closest, as seen from this one. Nothing if that is further than `limit`, or if one of them has
    /// no bodies. They must not share volume.
    pub fn nearest(&self, other: &Self, placement: &DAffine3, limit: f64) -> Result<Option<Distance>, OcctError> {
        if self.bodies.is_empty() || other.bodies.is_empty() {
            return Ok(None);
        }
        nearest(&self.bodies, &other.bodies, &rows(placement), limit, TOLERANCE)
    }
}

/// The smallest side of what two boxes have in common, below 0 where they are apart. `placement`
/// moves the second one, and the box around it then stands for it.
pub fn shared_width(first: [[f64; 3]; 2], second: [[f64; 3]; 2], placement: &DAffine3) -> f64 {
    let ([min, max], [low, high]) = (first.map(DVec3::from_array), second.map(DVec3::from_array));
    let (center, half) = (placement.transform_point3((low + high) / 2.0), (high - low) / 2.0);
    let axes = placement.matrix3;
    let reach = axes.x_axis.abs() * half.x + axes.y_axis.abs() * half.y + axes.z_axis.abs() * half.z;
    (max.min(center + reach) - min.max(center - reach)).min_element()
}
