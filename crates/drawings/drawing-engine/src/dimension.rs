use allsmith_doc_model::{Dimension, DisplayUnits};
use allsmith_sheet_model::{DimensionOutcome, RenderedDimension};
use glam::DVec2;

use crate::{
    annotate::{PaperView, annotate},
    measure::measure,
    render::PlacedPart,
};

/// Measures one dimension on the model and draws it. Without a measurement there is no number.
pub fn render_dimension(
    dimension: &Dimension,
    units: DisplayUnits,
    parts: &[PlacedPart<'_>],
    view: &PaperView,
    centre: DVec2,
) -> RenderedDimension {
    let text_at = centre + DVec2::from_array(dimension.text_at);
    let outcome = match measure(&dimension.kind, units, parts, view.depth) {
        Ok(measurement) => {
            let drawn = annotate(&measurement, view, text_at);
            let on_paper = |lines: Vec<[DVec2; 2]>| lines.iter().map(|line| line.map(|p| p.to_array())).collect();
            DimensionOutcome::Value {
                value: measurement.value,
                text: measurement.text,
                lines: on_paper(drawn.lines),
                arrows: on_paper(drawn.arrows),
            }
        }
        Err(reason) => DimensionOutcome::Dangling { reason },
    };
    RenderedDimension { id: dimension.id, text_at: text_at.to_array(), outcome }
}
