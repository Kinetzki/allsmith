//! Turns built bodies into what the renderer draws.

use allsmith_doc_model::{InstanceId, Transform};
use allsmith_kernel_proto::BodyMesh;
use allsmith_mesh_data::SceneBody;
use glam::{DMat4, DQuat, DVec3};

const BODY_COLOR: [f32; 4] = [0.42, 0.46, 0.52, 1.0];

pub(crate) fn body(instance: Option<InstanceId>, body: &BodyMesh, placement: &Transform) -> SceneBody {
    let id = format!("{}:{}", body.body.feature, body.body.index);
    SceneBody {
        id: instance.map_or(id.clone(), |instance| format!("{instance}/{id}")),
        transform: matrix(placement),
        color: BODY_COLOR,
        mesh: body.mesh.clone(),
    }
}

fn matrix(placement: &Transform) -> [f32; 16] {
    let rotation = DQuat::from_array(placement.rotation).normalize();
    DMat4::from_rotation_translation(rotation, DVec3::from_array(placement.translation)).as_mat4().to_cols_array()
}
