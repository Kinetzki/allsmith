use allsmith_doc_model::DrawingView;
use allsmith_kernel_proto::{ProjectedView, SectionPlane};
use allsmith_sheet_model::{CUTTING_LABEL_HEIGHT, CuttingLine, CuttingLineEnd};
use glam::{DVec2, DVec3};

use crate::{
    annotate::{PaperView, TextBox},
    view_frame::ROUNDED_VIEW,
};

/// How far the line reaches past everything the view shows.
const OVERHANG: f64 = 8.0;
/// Shorter than the overhang, because the wide ends must not touch the outline.
const WIDE_END: f64 = 6.0;
const ARROW: f64 = 10.0;
const HEAD: f64 = 5.0;

/// The line along which `section` cuts what `view` shows, or `None` when the view does not see the plane edge-on.
pub fn cutting_line(
    section: &DrawingView,
    plane: &SectionPlane,
    view: &PaperView,
    drawn: &ProjectedView,
) -> Option<CuttingLine> {
    let normal = DVec3::from_array(plane.normal);
    if normal.dot(view.frame.toward_viewer).abs() > ROUNDED_VIEW {
        return None;
    }
    // A section looks against its normal, so the arrows come from the side that the normal points to.
    let toward_tail = view.frame.project(normal).try_normalize()?;
    let along = toward_tail.perp();
    let on_line = view.point(DVec3::from_array(plane.origin));

    let lines = drawn.visible.iter().chain(&drawn.hidden).chain(drawn.cut_faces.iter().flatten());
    let reached = lines.flatten().map(|point| (view.map.point(DVec2::from_array(*point)) - on_line).dot(along));
    let (low, high) = reached.fold((f64::INFINITY, f64::NEG_INFINITY), |(low, high), at| (low.min(at), high.max(at)));
    let tips = [low - OVERHANG, high + OVERHANG].map(|at| on_line + along * at);

    let label = label_of(&section.name);
    let to_label = ARROW + TextBox::around(DVec2::ZERO, label, CUTTING_LABEL_HEIGHT).reach(toward_tail);
    let end = |tip: DVec2, inwards: DVec2| {
        let neck = tip + toward_tail * HEAD;
        let half_width = along * (HEAD / 6.0);
        CuttingLineEnd {
            stroke: [tip, tip + inwards * WIDE_END].map(|point| point.to_array()),
            shaft: [tip + toward_tail * ARROW, neck].map(|point| point.to_array()),
            head: [tip, neck + half_width, neck - half_width].map(|point| point.to_array()),
            label_at: (tip + toward_tail * to_label).to_array(),
        }
    };
    Some(CuttingLine {
        section: section.id,
        label: label.to_owned(),
        line: tips.map(|tip| tip.to_array()),
        ends: [end(tips[0], along), end(tips[1], -along)],
    })
}

/// `A` for a section whose name ends in A-A, or else the whole name.
fn label_of(name: &str) -> &str {
    let name = name.trim();
    let last_word = name.split_whitespace().next_back().unwrap_or_default();
    match last_word.split_once(['-', '\u{2013}']) {
        Some((letter, same)) if letter == same && !letter.is_empty() => letter,
        _ => name,
    }
}
