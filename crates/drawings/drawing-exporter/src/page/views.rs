use allsmith_doc_model::Point2;
use allsmith_lettering::Font;
use allsmith_sheet_model::{
    ARROW_LENGTH, CUTTING_LABEL_HEIGHT, CuttingLine, DIMENSION_TEXT_HEIGHT, DimensionOutcome, PIECE_GAP, ROW_PITCH,
    RenderedDimension, RenderedView, SMALL_TEXT_HEIGHT, STACK_GAP, TextPiece, ViewOutcome,
};

use super::{
    Anchor, Layer, Page, Primitive, notes,
    text::{one_line, wrap},
};

const CAPTION_HEIGHT: f64 = 3.5;
const CAPTION_GAP: f64 = 5.0;
const NOTE_WIDTH: f64 = 80.0;
const NOTE_PADDING: f64 = 3.0;
const NOTE_HEIGHT: f64 = 2.5;
const NOTE_LINE_PITCH: f64 = 4.5;
const NOTE_LINES: usize = 6;
/// Length of the leader of a dimension that has lost its shape.
const LOOSE_LEADER: f64 = 10.0;

pub fn draw(page: &mut Page, view: &RenderedView, font: &Font) {
    let first = page.items.len();
    match &view.outcome {
        ViewOutcome::Drawn {
            visible,
            hidden,
            smooth,
            cut_faces,
            hatch,
            dimensions,
            cutting_lines,
            notes,
            part_numbers,
            ..
        } => {
            for segment in hatch {
                page.line(Layer::Hatch, *segment);
            }
            for line in hidden.iter().filter(|line| line.len() > 1) {
                page.line(Layer::Hidden, line.as_slice());
            }
            for line in smooth.iter().filter(|line| line.len() > 1) {
                page.line(Layer::Smooth, line.as_slice());
            }
            for outline in cut_faces.iter().flatten().filter(|outline| outline.len() > 1) {
                page.outline(Layer::Visible, without_repeated_end(outline));
            }
            for line in visible.iter().filter(|line| line.len() > 1) {
                page.line(Layer::Visible, line.as_slice());
            }
            for dimension in dimensions {
                draw_dimension(page, dimension, view.position, font);
            }
            for cutting_line in cutting_lines {
                draw_cutting_line(page, cutting_line);
            }
            if let Some(part_numbers) = part_numbers {
                notes::draw_part_numbers(page, part_numbers);
            }
            if let Some(bottom) = lowest(&page.items[first..]) {
                let at = [view.position[0], bottom - CAPTION_GAP - CAPTION_HEIGHT];
                page.text(Layer::Notes, at, Anchor::Middle, CAPTION_HEIGHT, one_line(&view.name));
            }
            // The name stays where it is, however far away somebody puts a note.
            for note in notes {
                notes::draw_note(page, note);
            }
        }
        ViewOutcome::Failed { reason } => draw_failure(page, view, reason, font),
    }
}

fn without_repeated_end(outline: &[Point2]) -> &[Point2] {
    match outline {
        [first, rest @ .., last] if first == last && !rest.is_empty() => &outline[..outline.len() - 1],
        _ => outline,
    }
}

fn draw_dimension(page: &mut Page, dimension: &RenderedDimension, view_centre: Point2, font: &Font) {
    match &dimension.outcome {
        DimensionOutcome::Value { rows, lines, arrows, .. } => {
            for line in lines {
                page.line(Layer::Dimensions, *line);
            }
            for [tip, direction] in arrows {
                page.arrowhead(Layer::Dimensions, *tip, *direction, ARROW_LENGTH);
            }
            draw_rows(page, dimension.text_at, rows, font);
        }
        DimensionOutcome::Dangling { .. } => {
            page.items.extend(loose_leader(dimension.text_at, view_centre));
            draw_plain(page, dimension.text_at, "?".to_owned());
        }
    }
}

/// Rows stand below each other, and the pieces of a row beside each other. `x` and `y` are in the middle of all.
fn draw_rows(page: &mut Page, [x, y]: Point2, rows: &[Vec<TextPiece>], font: &Font) {
    let first = y + ROW_PITCH * rows.len().saturating_sub(1) as f64 / 2.0;
    for (index, row) in rows.iter().enumerate() {
        let level = first - ROW_PITCH * index as f64;
        let widths: Vec<f64> = row.iter().map(|piece| width_of(piece, font)).collect();
        let width = widths.iter().sum::<f64>() + PIECE_GAP * row.len().saturating_sub(1) as f64;
        let mut left = x - width / 2.0;
        for (piece, width) in row.iter().zip(widths) {
            match piece {
                TextPiece::Plain { text } => draw_plain(page, [left + width / 2.0, level], one_line(text)),
                TextPiece::Stacked { upper, lower } => {
                    let below = level - STACK_GAP / 2.0 - SMALL_TEXT_HEIGHT;
                    for (number, baseline) in [(upper, level + STACK_GAP / 2.0), (lower, below)] {
                        let at = [left + indent_of(number, font), baseline];
                        page.text(Layer::Dimensions, at, Anchor::Left, SMALL_TEXT_HEIGHT, number.clone());
                    }
                }
            }
            left += width + PIECE_GAP;
        }
    }
}

fn draw_plain(page: &mut Page, [x, y]: Point2, text: String) {
    let baseline = [x, y - DIMENSION_TEXT_HEIGHT / 2.0];
    page.text(Layer::Dimensions, baseline, Anchor::Middle, DIMENSION_TEXT_HEIGHT, text);
}

fn width_of(piece: &TextPiece, font: &Font) -> f64 {
    let small = |number: &str| indent_of(number, font) + font.width(number, SMALL_TEXT_HEIGHT);
    match piece {
        TextPiece::Plain { text } => font.width(&one_line(text), DIMENSION_TEXT_HEIGHT),
        TextPiece::Stacked { upper, lower } => small(upper).max(small(lower)),
    }
}

/// A 0 has no sign, and stands at the digits of the other number.
fn indent_of(number: &str, font: &Font) -> f64 {
    if number.starts_with(['+', '−']) { 0.0 } else { font.width("+", SMALL_TEXT_HEIGHT) }
}

fn draw_cutting_line(page: &mut Page, CuttingLine { label, line, ends, .. }: &CuttingLine) {
    page.line(Layer::CuttingLines, *line);
    for end in ends {
        page.line(Layer::CuttingEnds, end.stroke);
        page.line(Layer::CuttingEnds, end.shaft);
        page.items.push(Primitive::Triangle { layer: Layer::CuttingEnds, corners: end.head });
        let baseline = [end.label_at[0], end.label_at[1] - CUTTING_LABEL_HEIGHT / 2.0];
        page.text(Layer::CuttingEnds, baseline, Anchor::Middle, CUTTING_LABEL_HEIGHT, one_line(label));
    }
}

/// Nothing is left to point at, so a short line leads from the text towards the view.
fn loose_leader([x, y]: Point2, view_centre: Point2) -> Option<Primitive> {
    let (dx, dy) = (view_centre[0] - x, view_centre[1] - y);
    let distance = dx.hypot(dy);
    let start = DIMENSION_TEXT_HEIGHT;
    let end = (start + LOOSE_LEADER).min(distance);
    let point = |at: f64| [x + dx / distance * at, y + dy / distance * at];
    (end > start).then(|| Primitive::Line {
        layer: Layer::Dimensions,
        points: vec![point(start), point(end)],
        is_closed: false,
    })
}

fn draw_failure(page: &mut Page, view: &RenderedView, reason: &str, font: &Font) {
    let name = one_line(&view.name);
    let headline =
        if name.is_empty() { "This view cannot be drawn:".to_owned() } else { format!("{name} cannot be drawn:") };
    let room = NOTE_WIDTH - 2.0 * NOTE_PADDING;
    let mut lines = wrap(&headline, NOTE_HEIGHT, room, 2, font);
    lines.extend(wrap(reason, NOTE_HEIGHT, room, NOTE_LINES, font));

    let height = 2.0 * NOTE_PADDING + NOTE_HEIGHT + NOTE_LINE_PITCH * (lines.len() as f64 - 1.0);
    let [left, bottom] = [view.position[0] - NOTE_WIDTH / 2.0, view.position[1] - height / 2.0];
    page.rectangle(Layer::Notes, [left, bottom], [NOTE_WIDTH, height]);
    for (index, line) in lines.into_iter().enumerate() {
        let baseline = bottom + height - NOTE_PADDING - NOTE_HEIGHT - NOTE_LINE_PITCH * index as f64;
        page.text(Layer::Notes, [left + NOTE_PADDING, baseline], Anchor::Left, NOTE_HEIGHT, line);
    }
}

fn lowest(items: &[Primitive]) -> Option<f64> {
    let heights = items.iter().flat_map(|item| match item {
        Primitive::Line { points, .. } => points.as_slice(),
        Primitive::Triangle { corners, .. } => corners,
        Primitive::Text(text) => std::slice::from_ref(&text.at),
    });
    heights.map(|point| point[1]).reduce(f64::min)
}
