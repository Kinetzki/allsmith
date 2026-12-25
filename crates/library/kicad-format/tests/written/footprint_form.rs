//! Footprints as values that can be compared: without ids, and with one form for what can be said in several ways.

use allsmith_electronics_model::{
    Footprint, Frame, Keepout, LayerDrawing, LayerText, Length, Pad, PadDrawing, PadKind, PadRules, PadShape, Point,
    Ratio, Shape, TextPlace, TextStyle,
};
use serde::Serialize;
use serde_json::{Value, json};

/// Reference and value have their places on each copy, and so are not part of this.
pub fn footprint(footprint: &Footprint) -> Value {
    let keepouts = footprint.keepouts.iter().filter(|keepout| forbids_something(keepout));
    let models = footprint.models.iter().filter(|model| model.copy.is_none());
    let texts = footprint.texts.iter().filter(|text| !text.text.is_empty());
    json!({
        "name": footprint.name,
        "source": footprint.source,
        "description": footprint.description,
        "mount": footprint.mount,
        "models": models.collect::<Vec<_>>(),
        "reference_layer": footprint.reference_text.layer,
        "value_layer": footprint.value_text.layer,
        "pads": footprint.pads.iter().map(pad).collect::<Vec<_>>(),
        "drawings": sorted(footprint.drawings.iter().flat_map(pieces)),
        "texts": sorted(texts.map(|text| LayerText { place: place(&text.place), ..text.clone() })),
        "keepouts": keepouts.collect::<Vec<_>>(),
        "net_ties": footprint.net_ties,
    })
}

fn forbids_something(keepout: &Keepout) -> bool {
    keepout.forbids != Default::default()
}

pub fn sorted<T: Serialize>(items: impl Iterator<Item = T>) -> Vec<Value> {
    let mut values: Vec<Value> = items.map(|item| json!(item)).collect();
    values.sort_by_cached_key(Value::to_string);
    values
}

/// Every text covers the same area in two ways, of which KiCad knows only the one that is not on its head.
pub fn place(place: &TextPlace) -> TextPlace {
    let place = if place.angle.degrees() >= 180.0 { place.turned_around() } else { *place };
    TextPlace { style: style(&place.style), ..place }
}

/// With a pen that KiCad has.
pub fn style(style: &TextStyle) -> TextStyle {
    let thinnest = Length::from_nm(2);
    let widest = Length::from_nm((style.size.smaller().nm() as f64 / 4.0).round() as i64);
    TextStyle { pen: style.pen.clamp(thinnest, widest.max(thinnest)), ..*style }
}

fn pad(pad: &Pad) -> Pad {
    let has_copper = pad.layers.iter().any(|layer| layer.copper().is_some());
    let mut pad = pad.clone();
    if !has_copper || pad.kind == PadKind::Hole {
        pad.number.clear();
    }
    if !has_copper {
        pad.rules = PadRules {
            mask_margin: Some(Length::ZERO),
            paste_margin: Some(Length::ZERO),
            paste_ratio: Some(Ratio::ZERO),
            ..PadRules::default()
        };
    }
    if pad.hole.is_none() {
        pad.at = Frame::new(pad.at, pad.angle).point(pad.offset);
        pad.offset = Point::ORIGIN;
    }
    pad.shape = match pad.shape {
        PadShape::Rounded { size, radius: Length::ZERO } => PadShape::Rectangle { size },
        PadShape::Custom { base, size, drawings } => {
            let drawings = drawings.iter().flat_map(pad_pieces).collect();
            PadShape::Custom { base, size, drawings }
        }
        shape => shape,
    };
    pad
}

fn pad_pieces(drawing: &PadDrawing) -> Vec<PadDrawing> {
    split(&drawing.shape, drawing.width, drawing.filled)
        .into_iter()
        .map(|(shape, width, filled)| PadDrawing { shape, width, filled })
        .collect()
}

pub fn pieces(drawing: &LayerDrawing) -> Vec<LayerDrawing> {
    split(&drawing.shape, drawing.width, drawing.filled)
        .into_iter()
        .map(|(shape, width, filled)| LayerDrawing { layer: drawing.layer, shape, width, filled })
        .collect()
}

/// KiCad fills only what is closed, and each of its lines has two ends.
fn split(shape: &Shape, width: Length, is_filled: bool) -> Vec<(Shape, Length, bool)> {
    let is_visible = width > Length::ZERO;
    if shape.is_closed() {
        return if is_visible || is_filled { vec![(shape.clone(), width, is_filled)] } else { Vec::new() };
    }
    let mut pieces = Vec::new();
    let points = shape.path();
    if is_filled && points.len() > 2 {
        pieces.push((Shape::Polygon { points }, Length::ZERO, true));
    }
    match shape {
        _ if !is_visible => {}
        Shape::Lines { points } => {
            let lines = points.windows(2).map(|ends| Shape::Lines { points: ends.to_vec() });
            pieces.extend(lines.map(|line| (line, width, false)));
        }
        _ => pieces.push((shape.clone(), width, false)),
    }
    pieces
}

/// Of a text that keeps its angle.
pub fn standing(text: &LayerText) -> LayerText {
    LayerText { place: TextPlace { style: style(&text.place.style), ..text.place }, ..text.clone() }
}
