use allsmith_kernel_proto::{Kernel, KernelRequest, KernelResponse, PlacedState, ProjectedView, ViewRequest};

use crate::{render::PlacedPart, view_plan::ViewPlan};

/// Asks the kernel for a view's lines and refuses an answer that cannot be drawn.
pub fn project(plan: &ViewPlan, parts: &[PlacedPart<'_>], kernel: &dyn Kernel) -> Result<ProjectedView, String> {
    if parts.is_empty() {
        return Err("the model is empty".to_owned());
    }
    let items = parts
        .iter()
        .map(|part| PlacedState { name: part.name.to_owned(), state: part.state, transform: part.transform })
        .collect();
    let view = ViewRequest {
        toward_viewer: plan.frame.toward_viewer.to_array(),
        up: plan.frame.up.to_array(),
        section: plan.section,
    };
    let response = kernel.call(KernelRequest::ProjectView { items, view }).map_err(|error| error.to_string())?;
    let KernelResponse::View(mut drawn) = response else {
        return Err("the geometry worker gave an unexpected answer".to_owned());
    };

    let cut_loops = drawn.cut_faces.iter().flatten();
    if !drawn.visible.iter().chain(&drawn.hidden).chain(cut_loops).flatten().flatten().all(|value| value.is_finite()) {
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
