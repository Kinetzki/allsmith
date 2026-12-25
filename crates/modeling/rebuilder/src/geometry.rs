//! Fetches what the finished part looks like.

use std::sync::Arc;

use allsmith_kernel_proto::{BodyMesh, KernelRequest, KernelResponse, Tolerance};
use allsmith_mesh_data::SceneShape;

use crate::{
    failure::{from_kernel, unexpected},
    status::{BuiltPart, FeatureFailure, ShownBody},
    worker::{Step, Worker},
};

/// Fills in the final state, bodies and topology for the last of `steps`, or changes nothing.
pub(crate) fn show(
    worker: &Worker<'_>,
    steps: &[Step],
    previous: Option<&BuiltPart>,
    built: &mut BuiltPart,
) -> Result<(), FeatureFailure> {
    let Some(last) = steps.last() else { return Ok(()) };
    let (id, state) = (last.feature.id, last.output);
    if let Some(previous) = previous.filter(|previous| previous.reuse.shown == Some(state)) {
        built.reuse.shown = Some(state);
        built.final_state = previous.final_state;
        built.topology = previous.topology.clone();
        built.bodies = previous.bodies.clone();
        return Ok(());
    }
    let topology = match worker.ask(&KernelRequest::Topology { state }, steps, id)? {
        KernelResponse::Topology(topology) => topology,
        other => return Err(from_kernel(id, &unexpected(&other, state))),
    };
    let has_bodies = !topology.bodies.is_empty();
    let mut meshes = Vec::new();
    if has_bodies {
        let tessellate = KernelRequest::Tessellate { state, tolerance: Tolerance::default() };
        meshes = match worker.ask(&tessellate, steps, id)? {
            KernelResponse::Meshes(meshes) => meshes,
            other => return Err(from_kernel(id, &unexpected(&other, state))),
        };
    }
    built.reuse.shown = Some(state);
    built.final_state = has_bodies.then_some(state);
    built.topology = Arc::new(topology);
    built.bodies = Arc::new(meshes.into_iter().map(shown).collect());
    Ok(())
}

fn shown(BodyMesh { body, mesh }: BodyMesh) -> ShownBody {
    ShownBody { body, shape: Arc::new(SceneShape::new(mesh, Vec::new())) }
}
