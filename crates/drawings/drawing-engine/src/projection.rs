use allsmith_doc_model::ViewLines;
use allsmith_kernel_proto::{
    CurveKind, EdgeInfo, Kernel, KernelRequest, KernelResponse, PlacedState, ProjectedView, ViewRequest,
};
use glam::DVec3;

use crate::{render::PlacedPart, view_plan::ViewPlan};

/// Along their surfaces, the lines of more bodies than this take too long (D154).
const MOST_EXACT_BODIES: usize = 60;
/// A curve that is this many times as long as its ends are apart winds around something.
const WINDING: f64 = 5.0;

/// Asks the kernel for a view's lines and refuses an answer that cannot be drawn.
pub fn project(
    plan: &ViewPlan,
    lines: ViewLines,
    parts: &[PlacedPart<'_>],
    kernel: &dyn Kernel,
) -> Result<ProjectedView, String> {
    if parts.is_empty() {
        return Err("the model is empty".to_owned());
    }
    let items = parts
        .iter()
        .map(|part| PlacedState { name: part.name.to_owned(), state: part.state, transform: part.transform })
        .collect();
    let view = ViewRequest {
        section: plan.section,
        lines,
        from_triangles: is_costly(parts),
        ..ViewRequest::new(plan.frame.toward_viewer.to_array(), plan.frame.up.to_array())
    };
    let response = kernel.call(KernelRequest::ProjectView { items, view }).map_err(|error| error.to_string())?;
    let KernelResponse::View(mut drawn) = response else {
        return Err("the geometry worker gave an unexpected answer".to_owned());
    };

    let cut_loops = drawn.cut_faces.iter().flatten();
    let mut polylines = drawn.visible.iter().chain(&drawn.hidden).chain(&drawn.smooth).chain(cut_loops);
    if !polylines.all(|line| line.iter().flatten().all(|value| value.is_finite())) {
        return Err("the geometry worker gave invalid coordinates".to_owned());
    }
    if plan.section.is_some() && drawn.cut_faces.iter().flatten().flatten().next().is_none() {
        return Err("the section plane does not cut the model".to_owned());
    }
    for outline in drawn.cut_faces.iter_mut().flatten() {
        if let (Some(first), Some(last)) = (outline.first().copied(), outline.last())
            && first != *last
        {
            outline.push(first);
        }
    }
    Ok(drawn)
}

/// Whether the exact lines would take seconds or minutes: of many bodies, or of a real thread.
fn is_costly(parts: &[PlacedPart<'_>]) -> bool {
    // The box of a component has no shapes to measure, and still is a body.
    let bodies: usize = parts.iter().map(|part| part.topology.bodies.len().max(1)).sum();
    let mut edges = parts.iter().flat_map(|part| &part.topology.bodies).flat_map(|body| &body.edges);
    bodies > MOST_EXACT_BODIES || edges.any(is_winding)
}

fn is_winding(edge: &EdgeInfo) -> bool {
    let apart = DVec3::from_array(edge.start).distance(DVec3::from_array(edge.end));
    let is_open = apart > 1e-6;
    edge.curve == CurveKind::Other && is_open && edge.length > WINDING * apart
}
