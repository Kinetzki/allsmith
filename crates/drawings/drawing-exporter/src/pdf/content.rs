use allsmith_lettering::Font;
use pdf_writer::{
    Content, Name, Str,
    types::{LineCapStyle, LineJoinStyle},
};

use super::{POINTS_PER_MM, font::SubsetFont};
use crate::page::{Anchor, Layer, Page, Primitive, Text};

pub const FONT: &[u8] = b"F1";

pub fn write(page: &Page, font: &Font, subset: &SubsetFont) -> Vec<u8> {
    let mut content = Content::new();
    let scale = POINTS_PER_MM as f32;
    content.transform([scale, 0.0, 0.0, scale, 0.0, 0.0]);
    content.set_line_join(LineJoinStyle::RoundJoin);
    let mut pen = None;
    for item in &page.items {
        match item {
            Primitive::Line { layer, points, is_closed } => {
                if pen != Some(*layer) {
                    set_pen(&mut content, *layer);
                    pen = Some(*layer);
                }
                trace(&mut content, points);
                if *is_closed {
                    content.close_and_stroke()
                } else {
                    content.stroke()
                };
            }
            Primitive::Triangle { corners, .. } => {
                trace(&mut content, corners);
                content.fill_nonzero();
            }
            Primitive::Text(text) => show(&mut content, text, font, subset),
        }
    }
    content.finish().to_vec()
}

fn set_pen(content: &mut Content, layer: Layer) {
    let pen = layer.pen();
    content.set_line_width(pen.width as f32);
    content.set_line_cap(if pen.dashes.is_empty() { LineCapStyle::RoundCap } else { LineCapStyle::ButtCap });
    content.set_dash_pattern(pen.dashes.iter().map(|length| *length as f32), 0.0);
}

fn trace(content: &mut Content, points: &[[f64; 2]]) {
    for (index, [x, y]) in points.iter().map(|point| point.map(|value| value as f32)).enumerate() {
        if index == 0 {
            content.move_to(x, y)
        } else {
            content.line_to(x, y)
        };
    }
}

fn show(content: &mut Content, text: &Text, font: &Font, subset: &SubsetFont) {
    let start = match text.anchor {
        Anchor::Left => 0.0,
        Anchor::Middle => font.width(&text.content, text.height) / 2.0,
    };
    content.begin_text();
    content.set_font(Name(FONT), font.size_for(text.height) as f32);
    content.next_line((text.at[0] - start) as f32, text.at[1] as f32);
    content.show(Str(&subset.encode(&text.content)));
    content.end_text();
}
