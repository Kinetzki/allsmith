use super::{
    structure::section,
    tables::{layer_name, text_style},
    tags::{Handle, Tags},
};
use crate::page::{Anchor, Layer, Page, Primitive, Text};

/// Lets dashes run on across the points of a polyline. Without it they start anew at each one, and
/// the short pieces of a curve come out solid.
const DASHES_RUN_ON: u8 = 128;

/// Puts the page into model space, one drawing unit per millimetre of paper.
pub fn write(tags: &mut Tags, page: &Page, space: Handle) {
    section(tags, "ENTITIES");
    for item in &page.items {
        match item {
            Primitive::Line { layer, points, is_closed: false } if points.len() == 2 => {
                entity(tags, "LINE", space, *layer, "AcDbLine");
                tags.point(10, points[0]);
                tags.point(11, points[1]);
            }
            Primitive::Line { layer, points, is_closed } => {
                entity(tags, "LWPOLYLINE", space, *layer, "AcDbPolyline");
                tags.tag(90, points.len());
                let dashes = if layer.pen().dashes.is_empty() { 0 } else { DASHES_RUN_ON };
                tags.tag(70, u8::from(*is_closed) | dashes);
                for [x, y] in points {
                    tags.number(10, *x);
                    tags.number(20, *y);
                }
            }
            Primitive::Triangle { layer, corners: [a, b, c] } => {
                entity(tags, "SOLID", space, *layer, "AcDbTrace");
                for (code, corner) in [(10, a), (11, b), (12, c), (13, c)] {
                    tags.point(code, *corner);
                }
            }
            Primitive::Text(text) => write_text(tags, text, space),
        }
    }
    tags.tag(0, "ENDSEC");
}

fn write_text(tags: &mut Tags, text: &Text, space: Handle) {
    entity(tags, "TEXT", space, text.layer, "AcDbText");
    tags.point(10, text.at);
    tags.number(40, text.height);
    tags.user_text(1, &text.content);
    tags.tag(7, text_style(text.layer));
    if text.anchor == Anchor::Middle {
        tags.tag(72, 1);
        tags.point(11, text.at);
    }
    tags.tag(100, "AcDbText");
}

fn entity(tags: &mut Tags, kind: &str, space: Handle, layer: Layer, class: &str) {
    tags.object(kind, space, &["AcDbEntity"]);
    tags.tag(8, layer_name(layer));
    tags.tag(100, class);
}
