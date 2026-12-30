use std::collections::{BTreeMap, BTreeSet};

use allsmith_doc_model::{InstanceId, ViewLines};
use allsmith_kernel_proto::{
    CurveKind, EdgeInfo, Kernel, KernelRequest, KernelResponse, PlacedState, ProjectedView, ViewRequest,
};
use glam::{DVec2, DVec3};

use crate::{render::PlacedPart, view_plan::ViewPlan};

/// Along their surfaces, the lines of more bodies than this take too long (D154).
const MOST_EXACT_BODIES: usize = 60;
/// A curve that is this many times as long as its ends are apart winds around something.
const WINDING: f64 = 5.0;
const UNEXPECTED: &str = "the geometry worker gave an unexpected answer";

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
    let items = parts.iter().map(placed_state).collect();
    let view = ViewRequest { lines, from_triangles: is_costly(parts), ..request(plan) };
    let response = kernel.call(KernelRequest::ProjectView { items, view }).map_err(|error| error.to_string())?;
    let KernelResponse::View(mut drawn) = response else {
        return Err(UNEXPECTED.to_owned());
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

/// Where each instance can be seen. Hidden ones have no points.
pub type Spots = BTreeMap<InstanceId, Vec<DVec2>>;

/// In the coordinates of the view.
pub fn sightings(plan: &ViewPlan, parts: &[PlacedPart<'_>], kernel: &dyn Kernel) -> Result<Spots, String> {
    let instances: BTreeSet<InstanceId> = parts.iter().filter_map(|part| part.instance).collect();
    let instances: Vec<InstanceId> = instances.into_iter().collect();
    // A board brings its plate and every component, all as one instance.
    let group = |part: &PlacedPart<'_>| instances.binary_search(&part.instance?).ok();
    let grouped = parts.iter().filter_map(|part| Some((placed_state(part), group(part)? as u32)));
    let (items, groups) = grouped.unzip();
    let response = kernel.call(KernelRequest::Sightings { items, groups, view: request(plan) });
    let KernelResponse::Sightings(found) = response.map_err(|error| error.to_string())? else {
        return Err(UNEXPECTED.to_owned());
    };
    let is_usable = found.len() == instances.len() && found.iter().flatten().flatten().all(|value| value.is_finite());
    let points = found.iter().map(|points| points.iter().copied().map(DVec2::from_array).collect());
    if is_usable { Ok(instances.into_iter().zip(points).collect()) } else { Err(UNEXPECTED.to_owned()) }
}

fn placed_state(part: &PlacedPart<'_>) -> PlacedState {
    PlacedState { name: part.name.to_owned(), state: part.state, transform: part.transform }
}

fn request(plan: &ViewPlan) -> ViewRequest {
    let (toward_viewer, up) = (plan.frame.toward_viewer.to_array(), plan.frame.up.to_array());
    ViewRequest { section: plan.section, ..ViewRequest::new(toward_viewer, up) }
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
