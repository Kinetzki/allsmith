//! A sketch as the fake kernel sees it: a rectangle around everything drawn.

use allsmith_doc_model::{BasePlane, PlaneRef, ShapeRef, Sketch, SketchGeometry};
use glam::{DQuat, DVec2, DVec3};

use super::fake_part::FakePart;
use crate::{KernelError, SketchPlane};

#[derive(Debug, Clone)]
pub(super) struct Footprint {
    pub origin: DVec3,
    x: DVec3,
    y: DVec3,
    pub normal: DVec3,
    /// `None` when no curve encloses anything.
    area: Option<(DVec2, DVec2)>,
    /// Points that no curve uses, which is where holes go.
    pub free_points: usize,
}

/// Where a sketch on this plane has its origin, and its x and y directions.
pub(super) fn frame(plane: &PlaneRef, part: &FakePart) -> Result<[DVec3; 3], KernelError> {
    let (xy, xz, yz) = ([DVec3::X, DVec3::Y], [DVec3::X, DVec3::Z], [DVec3::Y, DVec3::Z]);
    let on = |face: &ShapeRef| {
        let lost = || KernelError::RefLost { reference: face.clone() };
        let (origin, normal, across) = part.face_frame(&face.name).ok_or_else(lost)?;
        Ok((origin, [across, normal.cross(across)]))
    };
    let (origin, [x, y], offset) = match plane {
        PlaneRef::Xy { offset } => (DVec3::ZERO, xy, offset),
        PlaneRef::Xz { offset } => (DVec3::ZERO, xz, offset),
        PlaneRef::Yz { offset } => (DVec3::ZERO, yz, offset),
        PlaneRef::Face { face, offset } => {
            let (origin, directions) = on(face)?;
            (origin, directions, offset)
        }
        PlaneRef::Middle { first, second, offset } => {
            let ((origin, [x, y]), (other, _)) = (on(first)?, on(second)?);
            let normal = x.cross(y);
            (origin + normal * (other - origin).dot(normal) / 2.0, [x, y], offset)
        }
        PlaneRef::Turned { from, around, angle, offset } => {
            let (origin, [x, y]) = match from {
                BasePlane::Xy {} => (DVec3::ZERO, xy),
                BasePlane::Xz {} => (DVec3::ZERO, xz),
                BasePlane::Yz {} => (DVec3::ZERO, yz),
                BasePlane::Face { face } => on(face)?,
            };
            let ((at, along), normal) = (part.axis(around)?, x.cross(y));
            let turn = DQuat::from_axis_angle(along, angle.to_radians());
            let on_axis = if normal.dot(along) == 0.0 { normal * (at - origin).dot(normal) } else { DVec3::ZERO };
            (at + turn * (origin + on_axis - at), [turn * x, turn * y], offset)
        }
    };
    Ok([origin + x.cross(y) * *offset, x, y])
}

impl Footprint {
    pub fn plane(&self) -> SketchPlane {
        SketchPlane { origin: self.origin.to_array(), x_direction: self.x.to_array(), normal: self.normal.to_array() }
    }

    pub fn new(sketch: &Sketch, part: &FakePart) -> Result<Self, KernelError> {
        let [origin, x, y] = frame(&sketch.plane, part)?;
        let position = |id| {
            sketch.entities.iter().find(|entity| entity.id == id).and_then(|entity| match entity.geometry {
                SketchGeometry::Point { at } => Some(DVec2::from_array(at)),
                _ => None,
            })
        };
        let mut drawn = Vec::new();
        let mut used = Vec::new();
        for entity in &sketch.entities {
            let points = match entity.geometry {
                SketchGeometry::Point { .. } => continue,
                SketchGeometry::Line { start, end } => vec![start, end],
                SketchGeometry::Arc { center, start, end } => vec![center, start, end],
                SketchGeometry::Circle { center, radius } => {
                    let center = position(center).filter(|_| !entity.construction);
                    drawn.extend(center.into_iter().flat_map(|at| [at - radius, at + radius]));
                    vec![]
                }
            };
            if !entity.construction {
                drawn.extend(points.iter().filter_map(|id| position(*id)));
            }
            used.extend(points);
        }
        let min = drawn.iter().copied().reduce(DVec2::min);
        let area =
            min.zip(drawn.iter().copied().reduce(DVec2::max)).filter(|(min, max)| (max - min).min_element() > 0.0);
        let is_free = |entity: &&allsmith_doc_model::SketchEntity| {
            matches!(entity.geometry, SketchGeometry::Point { .. })
                && !entity.construction
                && !used.contains(&entity.id)
        };
        let free_points = sketch.entities.iter().filter(is_free).count();
        Ok(Self { origin, x, y, normal: x.cross(y), area, free_points })
    }

    /// The corners of the area, moved `along` the normal.
    pub fn corners(&self, along: f64) -> Result<Vec<DVec3>, KernelError> {
        let no_profile = || KernelError::Rejected { reason: "the sketch has no closed profile".to_owned() };
        let (min, max) = self.area.ok_or_else(no_profile)?;
        let at = |x, y| self.origin + self.x * x + self.y * y + self.normal * along;
        Ok(vec![at(min.x, min.y), at(max.x, min.y), at(max.x, max.y), at(min.x, max.y)])
    }

    pub fn larger_side(&self) -> f64 {
        self.area.map_or(0.0, |(min, max)| (max - min).max_element())
    }
}
