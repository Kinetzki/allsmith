use allsmith_doc_model::{Dimension, DimensionKind, DisplayUnits};
use allsmith_sheet_model::{DimensionOutcome, RenderedDimension};
use glam::DVec2;

use crate::{
    annotate::{PaperView, annotate},
    measure::{Measurement, measure},
    render::PlacedPart,
    text::in_one_line,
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
    let outcome = match shown(dimension, units, parts, view) {
        Ok(measurement) => {
            let drawn = annotate(&measurement, view, text_at);
            let on_paper = |lines: Vec<[DVec2; 2]>| lines.iter().map(|line| line.map(|p| p.to_array())).collect();
            DimensionOutcome::Value {
                value: measurement.value,
                text: in_one_line(&measurement.rows),
                rows: measurement.rows.into_iter().map(|row| row.0).collect(),
                lines: on_paper(drawn.lines),
                arrows: on_paper(drawn.arrows),
            }
        }
        Err(reason) => DimensionOutcome::Dangling { reason },
    };
    RenderedDimension { id: dimension.id, text_at: text_at.to_array(), outcome }
}

/// Parts that are pulled apart keep their sizes and are not turned. Only the distances between them are not those of the
/// model, not even when two of them have gone the same way (D94).
fn shown(
    dimension: &Dimension,
    units: DisplayUnits,
    parts: &[PlacedPart<'_>],
    view: &PaperView,
) -> Result<Measurement, String> {
    let measurement = measure(dimension, units, parts, view.depth)?;
    let is_between_parts =
        matches!(&dimension.kind, DimensionKind::Linear { a, b: Some(b) } if a.instance != b.instance);
    if view.is_exploded && is_between_parts {
        let reason =
            "this view shows the parts pulled apart; a view that is not exploded shows the distance between them";
        return Err(reason.to_owned());
    }
    Ok(measurement)
}
