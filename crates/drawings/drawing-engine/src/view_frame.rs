use allsmith_doc_model::{ProjectionAngle, ViewDirection, ViewSide};
use allsmith_sheet_model::ViewAxes;
use glam::{DVec2, DVec3, dvec3};

/// A view along a direction typed with three decimals is up to this far off, in radians.
pub const ROUNDED_VIEW: f64 = 1e-3;

/// How a view is turned. `right`, `up` and `toward_viewer` form a right-handed frame, which is
/// the convention of `ViewRequest`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ViewFrame {
    pub toward_viewer: DVec3,
    pub up: DVec3,
}

impl ViewFrame {
    pub fn right(&self) -> DVec3 {
        self.up.cross(self.toward_viewer)
    }

    pub fn axes(&self) -> ViewAxes {
        ViewAxes { right: self.right().to_array(), up: self.up.to_array() }
    }

    pub fn project(&self, vector: DVec3) -> DVec2 {
        DVec2::new(vector.dot(self.right()), vector.dot(self.up))
    }

    /// Z is up and the front view looks along +Y. The top and bottom views keep +X on the right,
    /// as they do when unfolded from the front view.
    pub fn looking(direction: ViewDirection) -> Self {
        let (toward_viewer, up) = match direction {
            ViewDirection::Front => (DVec3::NEG_Y, DVec3::Z),
            ViewDirection::Back => (DVec3::Y, DVec3::Z),
            ViewDirection::Left => (DVec3::NEG_X, DVec3::Z),
            ViewDirection::Right => (DVec3::X, DVec3::Z),
            ViewDirection::Top => (DVec3::Z, DVec3::Y),
            ViewDirection::Bottom => (DVec3::NEG_Z, DVec3::NEG_Y),
            ViewDirection::Isometric => (dvec3(1.0, -1.0, 1.0).normalize(), dvec3(-1.0, 1.0, 2.0).normalize()),
        };
        Self { toward_viewer, up }
    }

    /// The view that belongs at `side` of this one on the sheet.
    pub fn beside(&self, side: ViewSide, angle: ProjectionAngle) -> Self {
        let seen_from = match angle {
            ProjectionAngle::Third => side,
            ProjectionAngle::First => opposite(side),
        };
        let (toward_viewer, up) = match seen_from {
            ViewSide::Right => (self.right(), self.up),
            ViewSide::Left => (-self.right(), self.up),
            ViewSide::Above => (self.up, -self.toward_viewer),
            ViewSide::Below => (-self.up, self.toward_viewer),
        };
        Self { toward_viewer, up }
    }

    /// The view against `normal`, turned as little as possible from this one.
    /// `None` when `normal` has no direction.
    pub fn facing(&self, normal: DVec3) -> Option<Self> {
        let toward_viewer = normal.try_normalize()?;
        let kept_up = self.up.reject_from_normalized(toward_viewer);
        let up = kept_up.try_normalize().filter(|_| kept_up.length() > 1e-6).or_else(|| {
            let unfolded = -self.toward_viewer * self.up.dot(toward_viewer).signum();
            unfolded.reject_from_normalized(toward_viewer).try_normalize()
        })?;
        Some(Self { toward_viewer, up })
    }
}

fn opposite(side: ViewSide) -> ViewSide {
    match side {
        ViewSide::Left => ViewSide::Right,
        ViewSide::Right => ViewSide::Left,
        ViewSide::Above => ViewSide::Below,
        ViewSide::Below => ViewSide::Above,
    }
}
