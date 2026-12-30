//! The table of parts above the title block.

use allsmith_doc_model::{Drawing, ModelRef, Point2, ViewKind};
use allsmith_sheet_model::{RenderedPartsList, SheetCell, SheetFrame};

use crate::render::{ListedPart, ModelSource};

/// The widths on sheets from A4 up. Together they are as wide as the title block.
const COLUMNS: [(&str, f64); 4] = [("No.", 15.0), ("Qty", 15.0), ("Name", 90.0), ("Material", 60.0)];
const ROW_HEIGHT: f64 = 5.5;
const TEXT_HEIGHT: f64 = 2.5;
const MOST_ROWS: usize = 40;

/// Lists the parts of the assembly that the first view of one shows.
pub fn parts_list(drawing: &Drawing, models: &dyn ModelSource) -> RenderedPartsList {
    let assembly = drawing.views.iter().find_map(|view| match view.kind {
        ViewKind::Base { model: ModelRef::Assembly(assembly), .. } => Some(assembly),
        _ => None,
    });
    let parts = assembly.ok_or("no view shows an assembly".to_owned()).and_then(|id| models.listed_parts(id));
    match parts {
        Ok(parts) if parts.is_empty() => without("the assembly has no parts".to_owned()),
        Ok(parts) => table(&parts, &SheetFrame::of(&drawing.sheet)),
        Err(problem) => without(problem),
    }
}

fn without(problem: String) -> RenderedPartsList {
    RenderedPartsList { cells: Vec::new(), left_out: Vec::new(), problem: Some(problem) }
}

/// Grows upwards, with the heading at the bottom, so that it stays where it is when parts are added.
fn table(parts: &[ListedPart], frame: &SheetFrame) -> RenderedPartsList {
    let (block, border) = (frame.title_block, frame.border);
    let bottom = block.at[1] + block.size[1];
    let height = ROW_HEIGHT * frame.shrink;
    let room = (border.at[1] + border.size[1] - bottom) / height;
    let rows = ((room + 1e-6) as usize).saturating_sub(1);
    let shown = if parts.len() <= rows.min(MOST_ROWS) { parts.len() } else { rows.saturating_sub(1).min(MOST_ROWS) };
    let (listed, left_out) = parts.split_at(shown);

    let cell = |row: usize, left: f64, width: f64, text: String| {
        let at: Point2 = [block.at[0] + left * frame.shrink, bottom + height * row as f64];
        SheetCell { at, size: [width * frame.shrink, height], text, text_height: TEXT_HEIGHT * frame.shrink }
    };
    let line = |row: usize, texts: [String; 4]| {
        let mut left = 0.0;
        let columns = COLUMNS.iter().zip(texts).map(|((_, width), text)| {
            let start = left;
            left += width;
            cell(row, start, *width, text)
        });
        columns.collect::<Vec<_>>()
    };
    let mut cells = line(0, COLUMNS.map(|(heading, _)| heading.to_owned()));
    for (row, part) in (1..).zip(listed) {
        let quantity = part.instances.len().to_string();
        cells.extend(line(row, [row.to_string(), quantity, part.name.clone(), part.material.clone()]));
    }
    if !left_out.is_empty() {
        let text = match left_out.len() {
            1 => "1 more part does not fit here".to_owned(),
            count => format!("{count} more parts do not fit here"),
        };
        cells.push(cell(shown + 1, 0.0, COLUMNS.iter().map(|(_, width)| width).sum(), text));
    }
    let left_out = left_out.iter().map(|part| part.name.clone()).collect();
    RenderedPartsList { cells, left_out, problem: None }
}
