//! A rotation followed by a move.

use std::ops::Mul;

use allsmith_doc_model::Transform;
use glam::{DQuat, DVec3};

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Pose {
    pub rotation: DQuat,
    pub translation: DVec3,
}

impl Pose {
    pub const IDENTITY: Self = Self { rotation: DQuat::IDENTITY, translation: DVec3::ZERO };

    pub fn inverse(self) -> Self {
        let rotation = self.rotation.inverse();
        Self { rotation, translation: -(rotation * self.translation) }
    }
}

impl Mul for Pose {
    type Output = Self;

    fn mul(self, inner: Self) -> Self {
        Self {
            rotation: (self.rotation * inner.rotation).normalize(),
            translation: self.translation + self.rotation * inner.translation,
        }
    }
}

impl From<&Transform> for Pose {
    fn from(transform: &Transform) -> Self {
        Self {
            rotation: DQuat::from_array(transform.rotation).normalize(),
            translation: DVec3::from_array(transform.translation),
        }
    }
}

impl From<Pose> for Transform {
    /// Of the two quaternions for each rotation, takes the one with a positive `w`.
    fn from(pose: Pose) -> Self {
        let rotation = if pose.rotation.w < 0.0 { -pose.rotation } else { pose.rotation };
        Self { translation: pose.translation.to_array(), rotation: rotation.to_array() }
    }
}
