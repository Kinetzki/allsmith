//! Texts, surface marks, the numbers of parts, and the table of parts.

use std::f64::consts::TAU;

use allsmith_doc_model::Point2;
use allsmith_lettering::Font;
use allsmith_sheet_model::{
    ARROW_LENGTH, DIMENSION_TEXT_HEIGHT, Leader, LeaderEnd, PART_NUMBER_RADIUS, PartNumbers, RenderedNote,
    RenderedPartsList,
};

use super::{
    Anchor, Layer, Page, Primitive,
    text::{fit, one_line},
};

/// ISO 128 makes the dot at the end of a leader five times as wide as its line.
const DOT_RADIUS: f64 = 0.625;
const DOT_CORNERS: u32 = 12;
/// Between the text of a cell and its left side, as a share of the cell's height.
const PADDING: f64 = 0.3;

pub fn draw_note(page: &mut Page, note: &RenderedNote) {
    for stroke in &note.strokes {
        page.line(Layer::Notes, *stroke);
    }
    if let Some(circle) = &note.circle {
        page.circle(Layer::Notes, circle.center, circle.radius);
    }
    for row in &note.rows {
        page.text(Layer::Notes, row.at, Anchor::Left, DIMENSION_TEXT_HEIGHT, one_line(&row.text));
    }
    if let Some(leader) = &note.leader {
        draw_leader(page, leader);
    }
}

pub fn draw_part_numbers(page: &mut Page, PartNumbers { numbers, .. }: &PartNumbers) {
    for number in numbers {
        page.circle(Layer::Notes, number.at, PART_NUMBER_RADIUS);
        let baseline = [number.at[0], number.at[1] - number.text_height / 2.0];
        page.text(Layer::Notes, baseline, Anchor::Middle, number.text_height, number.number.to_string());
        if let Some(ends) = number.leader {
            page.line(Layer::Notes, ends);
            draw_dot(page, ends[1]);
        }
    }
}

pub fn draw_parts_list(page: &mut Page, list: &RenderedPartsList, font: &Font) {
    for cell in &list.cells {
        page.rectangle(Layer::TitleBlock, cell.at, cell.size);
        let [width, height] = cell.size;
        let (text, text_height) = fit(&cell.text, cell.text_height, width - 2.0 * PADDING * height, font);
        let baseline = [cell.at[0] + PADDING * height, cell.at[1] + (height - cell.text_height) / 2.0];
        page.text(Layer::TitleBlock, baseline, Anchor::Left, text_height, text);
    }
}

fn draw_leader(page: &mut Page, Leader { line, end }: &Leader) {
    page.line(Layer::Notes, line.as_slice());
    let [.., from, to] = line.as_slice() else { return };
    match end {
        LeaderEnd::Arrow => {
            let way = [to[0] - from[0], to[1] - from[1]];
            let length = way[0].hypot(way[1]);
            if length > 0.0 {
                page.arrowhead(Layer::Notes, *to, way.map(|part| part / length), ARROW_LENGTH);
            }
        }
        LeaderEnd::Dot => draw_dot(page, *to),
        LeaderEnd::Lost { mark_at: [x, y] } => {
            let baseline = [*x, y - DIMENSION_TEXT_HEIGHT / 2.0];
            page.text(Layer::Notes, baseline, Anchor::Middle, DIMENSION_TEXT_HEIGHT, "?".to_owned());
        }
    }
}

fn draw_dot(page: &mut Page, [x, y]: Point2) {
    let corner = |step: u32| {
        let (sin, cos) = (TAU * f64::from(step) / f64::from(DOT_CORNERS)).sin_cos();
        [x + DOT_RADIUS * cos, y + DOT_RADIUS * sin]
    };
    let slices = (1..DOT_CORNERS - 1).map(|step| [corner(0), corner(step), corner(step + 1)]);
    page.items.extend(slices.map(|corners| Primitive::Triangle { layer: Layer::Notes, corners }));
}
