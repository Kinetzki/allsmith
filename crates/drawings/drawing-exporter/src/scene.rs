//! A page as a flat scene, for pictures. It shows what the PDF shows, black on white.

use allsmith_flat_scene::{Color, FlatScene, Pen, View};
use allsmith_lettering::Font;
use allsmith_stroke_font::{Horizontal, Layout, Vertical, strokes};

use crate::page::{Anchor, Page, Primitive, Text};

const PAPER: Color = [255, 255, 255, 255];
const INK: Color = [0, 0, 0, 255];
/// Of the height of a capital. About as heavy as the letters in the PDF.
const TEXT_PEN: f64 = 1.0 / 8.0;
/// The letters of the PDF are narrower than those that a pen draws.
const NARROWER: f64 = 0.85;
/// In a line with more than these, dashes would run together in the largest picture.
const MOST_DASHES: f64 = 4096.0;

pub fn draw(page: &Page, font: &Font) -> FlatScene {
    let mut pen = Pen::new("sheet", INK);
    for item in &page.items {
        match item {
            Primitive::Line { layer, points, is_closed } => {
                let style = layer.pen();
                let end = points.first().filter(|_| *is_closed);
                let points: Vec<_> = points.iter().chain(end).copied().collect();
                for [from, to] in dashed(&points, style.dashes, style.width) {
                    pen.stroke(from, to, style.width);
                }
            }
            Primitive::Triangle { corners, .. } => {
                pen.surface(corners, [[0, 1, 2]]);
            }
            Primitive::Text(text) => write(&mut pen, text, font),
        }
    }
    let view = View { min: [0.0, 0.0], max: [page.width, page.height] };
    FlatScene { background: PAPER, view, pieces: pen.finish().into_iter().collect() }
}

/// Each letter stands in the middle of the room that it has in the PDF.
fn write(pen: &mut Pen, text: &Text, font: &Font) {
    let width = text.height * TEXT_PEN;
    let size = text.height - width;
    let mut x = match text.anchor {
        Anchor::Left => text.at[0],
        Anchor::Middle => text.at[0] - font.width(&text.content, text.height) / 2.0,
    };
    let layout = Layout {
        width: size * NARROWER,
        height: size,
        pen: 0.0,
        italic: false,
        horizontal: Horizontal::Center,
        vertical: Vertical::Top,
    };
    // The feet of a capital stand on the line. The font's own line lies a little higher.
    let feet = strokes("H", &layout).iter().flatten().map(|point| point[1]).fold(f64::INFINITY, f64::min);
    let hung_at = text.at[1] + width / 2.0 - feet;
    for letter in text.content.chars() {
        let mut shown = [0; 4];
        let letter: &str = letter.encode_utf8(&mut shown);
        let room = font.width(letter, text.height);
        for line in strokes(letter, &layout) {
            let line: Vec<_> = line.into_iter().map(|[dx, dy]| [x + room / 2.0 + dx, hung_at + dy]).collect();
            for [from, to] in solid(&line) {
                pen.stroke(from, to, width);
            }
        }
        x += room;
    }
}

/// The strokes along `points`. A single point is a dot.
fn solid(points: &[[f64; 2]]) -> Vec<[[f64; 2]; 2]> {
    match points {
        [dot] => vec![[*dot, *dot]],
        _ => points.windows(2).map(|ends| [ends[0], ends[1]]).collect(),
    }
}

/// The strokes along `points`, with lengths of dashes and spaces in turn. The round ends of a stroke are a part of its
/// dash.
fn dashed(points: &[[f64; 2]], dashes: &[f64], width: f64) -> Vec<[[f64; 2]; 2]> {
    let length: f64 = points.windows(2).map(|ends| distance(ends[0], ends[1])).sum();
    let period: f64 = dashes.iter().sum();
    if dashes.is_empty() || length / period * dashes.len() as f64 > MOST_DASHES {
        return solid(points);
    }
    let mut found = Vec::new();
    let mut lengths = dashes.iter().copied().cycle();
    let (mut start, mut is_dash) = (0.0, true);
    while start < length {
        let end = start + lengths.next().unwrap_or(period);
        if is_dash {
            let inset = (width / 2.0).min((end.min(length) - start) / 2.0);
            found.extend(solid(&between(points, start + inset, end.min(length) - inset)));
        }
        (start, is_dash) = (end, !is_dash);
    }
    found
}

/// The part of the line from one length along it to another.
fn between(points: &[[f64; 2]], from: f64, to: f64) -> Vec<[f64; 2]> {
    let mut part = Vec::new();
    let mut passed = 0.0;
    for ends in points.windows(2) {
        let (a, b) = (ends[0], ends[1]);
        let next = passed + distance(a, b);
        let at = |length: f64| {
            let share = (length - passed) / (next - passed);
            [a[0] + (b[0] - a[0]) * share, a[1] + (b[1] - a[1]) * share]
        };
        if next > passed && next >= from && passed <= to {
            if part.is_empty() {
                part.push(at(from.max(passed)));
            }
            part.push(at(to.min(next)));
        }
        passed = next;
    }
    part
}

fn distance(a: [f64; 2], b: [f64; 2]) -> f64 {
    (b[0] - a[0]).hypot(b[1] - a[1])
}
