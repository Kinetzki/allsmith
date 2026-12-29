//! Turns built bodies into what the renderer draws.

use std::{fmt::Display, sync::Arc};

use allsmith_board_solid::{BoardSolid, Body, ComponentSolid};
use allsmith_doc_model::{InstanceId, Transform};
use allsmith_mesh_data::{SceneBody, SceneShape};
use allsmith_rebuilder::ShownBody;
use glam::{DMat4, DQuat, DVec3};

use crate::bodies::within;

const PART: [f32; 4] = [0.42, 0.46, 0.52, 1.0];
const PLATE: [f32; 4] = [0.05, 0.24, 0.12, 1.0];
/// Of a 3D shape whose file names no colours.
const COMPONENT: [f32; 4] = [0.18, 0.19, 0.21, 1.0];
/// Of a box as high as somebody entered.
const BOX: [f32; 4] = [0.48, 0.55, 0.72, 1.0];
/// Of a box that says nothing about how high the component is.
const GUESS: [f32; 4] = [0.85, 0.45, 0.10, 1.0];

/// Its id is `<feature>:<index>`, in an assembly `<instance>/<feature>:<index>`.
pub(super) fn of_part(instance: Option<InstanceId>, shown: &ShownBody, placement: &Transform) -> SceneBody {
    body(id_of(instance, shown.body.feature, shown.body.index), &shown.shape, PART, placement)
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
            bodies.push(body(id, &solid.shape, color(component), &within(placement, transform)));
        }
    }
    bodies
}

fn id_of(instance: Option<InstanceId>, item: impl Display, index: impl Display) -> String {
    let id = format!("{item}:{index}");
    instance.map_or(id.clone(), |instance| format!("{instance}/{id}"))
}

fn color(component: &ComponentSolid) -> [f32; 4] {
    match &component.stand_in {
        None => COMPONENT,
        Some(stand_in) if stand_in.is_height_known => BOX,
        Some(_) => GUESS,
    }
}

fn body(id: String, shape: &Arc<SceneShape>, color: [f32; 4], placement: &Transform) -> SceneBody {
    SceneBody { id, transform: matrix(placement), color, shape: Arc::clone(shape) }
}

fn matrix(placement: &Transform) -> [f32; 16] {
    let rotation = DQuat::from_array(placement.rotation).normalize();
    DMat4::from_rotation_translation(rotation, DVec3::from_array(placement.translation)).as_mat4().to_cols_array()
}
