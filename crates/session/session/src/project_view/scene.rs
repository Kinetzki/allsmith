//! Turns built bodies into what the renderer draws.

use std::{fmt::Display, sync::Arc};

use allsmith_board_solid::{BoardSolid, Body};
use allsmith_doc_model::{Color, InstanceId, Transform};
use allsmith_mesh_data::{SceneBody, SceneShape};
use allsmith_rebuilder::ShownBody;
use glam::{DMat4, DQuat, DVec3};

use crate::bodies::within;

/// Of a part without a colour (A744).
const PART: [f32; 4] = [0.42, 0.46, 0.52, 1.0];
const PLATE: [f32; 4] = [0.05, 0.24, 0.12, 1.0];
/// Of a 3D shape whose file names no colours.
const COMPONENT: [f32; 4] = [0.18, 0.19, 0.21, 1.0];

/// Its id is `<feature>:<index>`, in an assembly `<instance>/<feature>:<index>`.
pub(super) fn of_part(
    instance: Option<InstanceId>,
    shown: &ShownBody,
    color: Option<Color>,
    placement: &Transform,
) -> SceneBody {
    let id = id_of(instance, shown.body.feature, shown.body.index);
    body(id, &shown.shape, color.map_or(PART, linear), placement)
}

/// Ids are `<board>:0` for the plate, and like `component:<id>:<index>` for the bodies of what lies on the board. In an
/// assembly `<instance>/` comes before them. The plate looks like `painted`.
pub(super) fn of_board(
    instance: Option<InstanceId>,
    board: &BoardSolid,
    painted: &Arc<SceneShape>,
    placement: &Transform,
) -> Vec<SceneBody> {
    let plates = &board.plate.topology.bodies;
    let names = plates.iter().map(|body| id_of(instance, body.body.feature, body.body.index));
    let mut bodies: Vec<SceneBody> = names.map(|id| body(id, painted, PLATE, placement)).collect();
    for component in &board.components {
        for (index, Body { solid, transform }) in component.bodies().iter().enumerate() {
            let id = id_of(instance, component.owner, index);
            bodies.push(body(id, &solid.shape, COMPONENT, &within(placement, transform)));
        }
    }
    bodies
}

/// The renderer adds up light, which sRGB does not.
fn linear(Color(srgb): Color) -> [f32; 4] {
    let [red, green, blue] = srgb.map(|part| {
        let part = f32::from(part) / 255.0;
        if part <= 0.04045 { part / 12.92 } else { ((part + 0.055) / 1.055).powf(2.4) }
    });
    [red, green, blue, 1.0]
}

fn id_of(instance: Option<InstanceId>, item: impl Display, index: impl Display) -> String {
    let id = format!("{item}:{index}");
    instance.map_or(id.clone(), |instance| format!("{instance}/{id}"))
}

fn body(id: String, shape: &Arc<SceneShape>, color: [f32; 4], placement: &Transform) -> SceneBody {
    SceneBody { id, transform: matrix(placement), color, shape: Arc::clone(shape) }
}

fn matrix(placement: &Transform) -> [f32; 16] {
    let rotation = DQuat::from_array(placement.rotation).normalize();
    DMat4::from_rotation_translation(rotation, DVec3::from_array(placement.translation)).as_mat4().to_cols_array()
}
