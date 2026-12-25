//! Draws patches as the lines and surfaces of a PDF.

use allsmith_electronics_model::{Length, Patch, Point};
use pdf_writer::Content;

/// Lines of the same width that follow each other become one path, which keeps the file small.
pub fn draw(content: &mut Content, patches: &[Patch]) {
    for alike in patches.chunk_by(|a, b| is_line(a) && is_line(b) && a.radius == b.radius) {
        let [first, ..] = alike else { continue };
        content.set_line_width(Length::from_nm(2 * first.radius.max(0)).mm() as f32);
        if is_line(first) {
            draw_lines(content, alike);
        } else {
            draw_surface(content, first);
        }
    }
}

fn is_line(patch: &Patch) -> bool {
    patch.core.len() <= 2
}

/// A line without a length shows its round ends, so it is a dot.
fn draw_lines(content: &mut Content, lines: &[Patch]) {
    let mut end = None;
    for line in lines {
        let (Some(from), Some(to)) = (line.core.first(), line.core.last()) else { continue };
        if end != Some(from) {
            let [x, y] = place(from);
            content.move_to(x, y);
        }
        let [x, y] = place(to);
        content.line_to(x, y);
        end = Some(to);
    }
    if end.is_some() {
        content.stroke();
    }
}

fn draw_surface(content: &mut Content, surface: &Patch) {
    for (index, corner) in surface.core.iter().enumerate() {
        let [x, y] = place(corner);
        if index == 0 {
            content.move_to(x, y);
        } else {
            content.line_to(x, y);
        }
    }
    if surface.radius > 0 {
        content.close_fill_nonzero_and_stroke();
    } else {
        content.fill_nonzero();
    }
}

fn place(point: &Point) -> [f32; 2] {
    point.mm().map(|value| value as f32)
}
