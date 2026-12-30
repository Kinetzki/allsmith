use std::{collections::BTreeMap, time::Instant};

use allsmith_doc_model::{
    DisplayUnits, Drawing, DrawingView, Feature, InstanceId, ModelRef, Transform, ViewDirection, ViewKind,
};
use allsmith_kernel_proto::{Kernel, ProjectedView, SectionPlane, StateId, Topology};
use allsmith_sheet_model::{RenderedDimension, RenderedSheet, RenderedView, ViewOutcome};
use glam::DVec2;

use crate::{
    annotate::PaperView,
    cutting_line::cutting_line,
    dimension::render_dimension,
    hatch::hatch,
    placement::{Placement, place},
    projection::project,
    view_plan::{ViewPlan, parent_id, plan_views},
};

/// One part as it stands in the model being drawn.
#[derive(Debug, Clone, Copy)]
pub struct PlacedPart<'a> {
    /// `None` when the drawing shows the part itself.
    pub instance: Option<InstanceId>,
    pub name: &'a str,
    pub state: StateId,
    pub topology: &'a Topology,
    /// The steps of the part, which know what its holes are for. A board has none.
    pub features: &'a [Feature],
    pub transform: Transform,
}

/// Where the engine finds current geometry.
pub trait ModelSource {
    /// The parts of a model, or why it cannot be drawn. Those of an assembly are pulled apart as far as `exploded`
    /// says, from 0 to 1.
    fn placed_parts(&self, model: ModelRef, exploded: f64) -> Result<Vec<PlacedPart<'_>>, String>;
}

struct Projection<'a> {
    plan: ViewPlan,
    parts: Vec<PlacedPart<'a>>,
    drawn: ProjectedView,
}

/// A section view that can be drawn, and its plane.
type Cut<'a> = (&'a DrawingView, SectionPlane);

/// Lays out every view. A view that cannot be drawn is marked failed and the others continue.
/// Dimensions show their lengths in `units`.
pub fn render(drawing: &Drawing, units: DisplayUnits, models: &dyn ModelSource, kernel: &dyn Kernel) -> RenderedSheet {
    let views = &drawing.views;
    let plans = plan_views(views, drawing.sheet.projection);
    let (alignments, axes): (Vec<_>, Vec<_>) = plans
        .plans
        .iter()
        .map(|plan| plan.as_ref().map_or((None, None), |plan| (plan.aligned, Some(plan.frame.axes()))))
        .unzip();
    let projections: Vec<Result<Projection<'_>, String>> = views
        .iter()
        .zip(plans.plans)
        .map(|(view, plan)| project_view(view, plan, drawing.sheet.scale, models, kernel))
        .collect();

    let mut placements: Vec<Placement> =
        views.iter().map(|view| Placement { centre: DVec2::from_array(view.position), map: None }).collect();
    for index in plans.parents_first {
        let parent = alignments[index].map(|aligned| (placements[aligned.parent], aligned.shared));
        let drawn = projections[index].as_ref().ok().map(|projection| &projection.drawn);
        placements[index] = place(placements[index].centre, drawn, drawing.sheet.scale, parent);
    }

    let cuts = views.iter().zip(&projections);
    let cuts: Vec<Cut<'_>> =
        cuts.filter_map(|(view, projection)| Some((view, projection.as_ref().ok()?.plan.section?))).collect();
    let laid_out = views.iter().zip(projections).zip(placements).zip(axes);
    let rendered = laid_out.map(|(((view, projection), placement), axes)| RenderedView {
        id: view.id,
        name: view.name.clone(),
        position: placement.centre.to_array(),
        axes,
        outcome: match projection {
            Ok(projection) => lay_out(drawing, units, view, &projection, placement, &cuts),
            Err(reason) => ViewOutcome::Failed { reason },
        },
    });
    RenderedSheet { sheet: drawing.sheet, units, title_block: drawing.title_block.clone(), views: rendered.collect() }
}

fn project_view<'a>(
    view: &DrawingView,
    plan: Result<ViewPlan, String>,
    scale: f64,
    models: &'a dyn ModelSource,
    kernel: &dyn Kernel,
) -> Result<Projection<'a>, String> {
    let started = Instant::now();
    let result = plan.and_then(|plan| {
        if !(scale.is_finite() && scale > 0.0) {
            return Err("the sheet scale must be above 0".to_owned());
        }
        let parts = models.placed_parts(plan.model, plan.exploded)?;
        let drawn = project(&plan, view.lines, &parts, kernel)?;
        Ok(Projection { plan, parts, drawn })
    });
    let milliseconds = started.elapsed().as_millis() as u64;
    match &result {
        Ok(_) => tracing::debug!(view = %view.id, milliseconds, "view projected"),
        Err(reason) => tracing::warn!(view = %view.id, milliseconds, reason, "view failed"),
    }
    result
}

fn lay_out(
    drawing: &Drawing,
    units: DisplayUnits,
    view: &DrawingView,
    projection: &Projection<'_>,
    placement: Placement,
    cuts: &[Cut<'_>],
) -> ViewOutcome {
    let Some(map) = placement.map else {
        return ViewOutcome::Failed { reason: "the model has nothing to draw".to_owned() };
    };
    let frame = projection.plan.frame;
    let is_isometric = matches!(view.kind, ViewKind::Base { direction: ViewDirection::Isometric, .. });
    let depth = (!is_isometric).then_some(frame.toward_viewer);
    let paper = PaperView { frame, map, depth, is_exploded: projection.plan.exploded > 0.0 };
    let dimensions: Vec<RenderedDimension> = drawing
        .dimensions
        .iter()
        .filter(|dimension| dimension.view == view.id)
        .map(|dimension| render_dimension(dimension, units, &projection.parts, &paper, placement.centre))
        .collect();
    let cutting_lines = cuts
        .iter()
        .filter(|(section, _)| parent_id(&section.kind) == Some(view.id))
        .filter_map(|(section, plane)| cutting_line(section, plane, &paper, &projection.drawn))
        .collect();
    let cut_faces: Vec<_> = projection.drawn.cut_faces.iter().map(|loops| map.polylines(loops)).collect();
    // Of a board, the plate comes first. Its components do not count as instances.
    let mut placements = BTreeMap::new();
    for part in &projection.parts {
        if let Some(instance) = part.instance {
            placements.entry(instance).or_insert(part.transform);
        }
    }
    ViewOutcome::Drawn {
        model_origin: map.point(DVec2::ZERO).to_array(),
        placements,
        visible: map.polylines(&projection.drawn.visible),
        hidden: map.polylines(&projection.drawn.hidden),
        smooth: map.polylines(&projection.drawn.smooth),
        hatch: hatch(&cut_faces),
        cut_faces,
        dimensions,
        cutting_lines,
    }
}
