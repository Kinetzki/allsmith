//! Turns footprints over.
//!
//! KiCad stores a footprint on the back as it lies there, seen through the board from the front. Ours are always seen
//! from the front, and are turned over when they are placed.

use allsmith_electronics_model::{
    Angle, Footprint, Keepout, LayerDrawing, LayerText, Pad, PadDrawing, PadShape, Point, Shape, TextPlace,
};

use super::shapes::moved;

const HALF_TURN: Angle = Angle::from_degrees(180);

/// The footprint on the other side of a board with so many copper layers, turned over from top to bottom as KiCad does
/// it. Twice gives the same footprint again. 3D shapes stay, because they always stand on the front of a footprint.
pub fn flipped(footprint: Footprint, copper_layers: u8) -> Footprint {
    let text = |text| flipped_text(text, copper_layers);
    Footprint {
        reference_text: text(footprint.reference_text),
        value_text: text(footprint.value_text),
        pads: footprint.pads.into_iter().map(|pad| flipped_pad(pad, copper_layers)).collect(),
        drawings: footprint.drawings.into_iter().map(|drawing| flipped_drawing(drawing, copper_layers)).collect(),
        texts: footprint.texts.into_iter().map(text).collect(),
        keepouts: footprint.keepouts.into_iter().map(|keepout| flipped_keepout(keepout, copper_layers)).collect(),
        ..footprint
    }
}

fn flipped_point(point: Point) -> Point {
    Point::nm(point.x, -point.y)
}

/// KiCad draws every arc in the same direction, so that its ends change places.
fn flipped_shape(shape: &Shape) -> Shape {
    match moved(shape, flipped_point) {
        Shape::Arc { start, middle, end } => Shape::Arc { start: end, middle, end: start },
        shape => shape,
    }
}

fn flipped_pad(pad: Pad, copper_layers: u8) -> Pad {
    let shape = match pad.shape {
        PadShape::Custom { base, size, drawings } => {
            let drawing = |drawing: PadDrawing| PadDrawing { shape: flipped_shape(&drawing.shape), ..drawing };
            PadShape::Custom { base, size, drawings: drawings.into_iter().map(drawing).collect() }
        }
        symmetrical => symmetrical,
    };
    Pad {
        at: flipped_point(pad.at),
        angle: -pad.angle,
        offset: flipped_point(pad.offset),
        shape,
        layers: pad.layers.flipped(copper_layers),
        ..pad
    }
}

fn flipped_drawing(drawing: LayerDrawing, copper_layers: u8) -> LayerDrawing {
    LayerDrawing { layer: drawing.layer.flipped(copper_layers), shape: flipped_shape(&drawing.shape), ..drawing }
}

/// A text keeps its anchor and reads right from the other side.
fn flipped_text(text: LayerText, copper_layers: u8) -> LayerText {
    let place = TextPlace { at: flipped_point(text.place.at), angle: HALF_TURN - text.place.angle, ..text.place };
    LayerText { layer: text.layer.flipped(copper_layers), place, ..text }
}

fn flipped_keepout(keepout: Keepout, copper_layers: u8) -> Keepout {
    let outline = keepout.outline.into_iter().map(flipped_point).collect();
    Keepout { layers: keepout.layers.flipped(copper_layers), outline, ..keepout }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Source, board, settings::Settings};

    /// A footprint with one part of each kind, on a board with four layers.
    const EVERYTHING: &str = include_str!("../../tests/kicad/boards/files/everything-on-the-front.kicad_pcb");

    #[test]
    fn two_flips_give_back_what_was_there() {
        let source = Source { file: "everything.kicad_pcb", text: EVERYTHING };
        let footprint = board::read(source, &Settings::default()).unwrap().item.footprints.remove(0);
        let turned = flipped(footprint.clone(), 4);
        assert_ne!(turned, footprint);
        assert_eq!(flipped(turned, 4), footprint);
    }
}
