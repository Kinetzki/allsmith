//! Where things stand on a board.

use allsmith_doc_model::{Point3, Transform};
use allsmith_electronics_model::{Angle, ComponentModel, Length, Point, Side};
use allsmith_mesh_data::Mesh;
use glam::{DQuat, DVec3};

/// KiCad holds shapes this far away from the board when it exports STEP, in millimetres.
const GAP: f64 = 0.05;

/// First turned, then moved. Lengths are in millimetres.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Place {
    rotation: DQuat,
    translation: DVec3,
}

impl Place {
    /// Of a footprint: its x and y lie on the surface of the board, and its z leads away from it.
    ///
    /// The underside of the board is at z = 0. On the back the footprint is turned over around its x.
    pub fn on_board(at: Point, angle: Angle, side: Side, thickness: Length) -> Self {
        let [x, y] = at.mm();
        let turned = DQuat::from_rotation_z(radians(angle));
        match side {
            Side::Front => Self { rotation: turned, translation: DVec3::new(x, y, thickness.mm()) },
            Side::Back => Self { rotation: turned * turned_over(), translation: DVec3::new(x, y, 0.0) },
        }
    }

    /// Of a 3D shape on the footprint that has this place, as in `STEP_PCB_MODEL::getModelLocation` of KiCad.
    pub fn of_shape(&self, model: &ComponentModel) -> Self {
        let [x, y, z] = model.offset.map(Length::mm);
        let [around_x, around_y, around_z] = model.rotation.map(|angle| -radians(angle));
        let rotation =
            DQuat::from_rotation_z(around_z) * DQuat::from_rotation_y(around_y) * DQuat::from_rotation_x(around_x);
        self.then(Self { rotation, translation: DVec3::new(x, y, z + GAP) })
    }

    /// Of something that stands this far from the origin of what has this place.
    pub fn moved(&self, by: Point3) -> Self {
        self.then(Self { rotation: DQuat::IDENTITY, translation: DVec3::from_array(by) })
    }

    /// Where a point ends up that is given as seen from what has this place.
    fn point(&self, at: Point3) -> DVec3 {
        self.translation + self.rotation * DVec3::from_array(at)
    }

    fn then(&self, inner: Self) -> Self {
        Self {
            rotation: self.rotation * inner.rotation,
            translation: self.translation + self.rotation * inner.translation,
        }
    }
}

/// How far a 3D shape stands out from the side of the board that its footprint is on, to a whole micrometre.
pub fn height_of(shape: &ComponentModel, mesh: &Mesh) -> Length {
    let place = Place { rotation: DQuat::IDENTITY, translation: DVec3::new(0.0, 0.0, -GAP) }.of_shape(shape);
    let corners = mesh.positions.as_chunks::<3>().0.iter();
    let highest = corners.map(|at| place.point(at.map(f64::from)).z).fold(0.0, f64::max);
    Length::from_um((highest * 1e3).round() as i64)
}

impl From<Place> for Transform {
    fn from(place: Place) -> Self {
        Self { translation: place.translation.to_array(), rotation: place.rotation.normalize().to_array() }
    }
}

fn radians(angle: Angle) -> f64 {
    angle.degrees().to_radians()
}

/// Half a turn around x, without the rounding of its cosine.
fn turned_over() -> DQuat {
    DQuat::from_xyzw(1.0, 0.0, 0.0, 0.0)
}
