//! Footprints of all sizes.

use allsmith_copper_geometry::testing::{
    footprint, layers, long, mm, pad, polygon, rectangle, round, size, surface_pad,
};
use allsmith_electronics_model::{
    Footprint, Layer, LayerDrawing, LayerSet, LibraryRef, Pad, PadKind, PadShape, Shape, Side,
};

const ALL_LAYERS: [&str; 4] = ["F.Cu", "B.Cu", "F.Mask", "B.Mask"];

fn drawing(layer: Layer, shape: Shape) -> LayerDrawing {
    LayerDrawing { layer, shape, width: long(0.05), filled: false }
}

pub fn drawn(layer: Layer, low: [f64; 2], high: [f64; 2]) -> LayerDrawing {
    drawing(layer, polygon(&rectangle(low, high)))
}

/// Around the origin.
pub fn courtyard([width, height]: [f64; 2]) -> LayerDrawing {
    drawn(Layer::Courtyard(Side::Front), [-width / 2.0, -height / 2.0], [width / 2.0, height / 2.0])
}

fn box_shape(width: f64, height: f64) -> PadShape {
    PadShape::Rectangle { size: size(width, height) }
}

fn numbered(mut pads: Vec<Pad>) -> Vec<Pad> {
    for (index, pad) in pads.iter_mut().enumerate() {
        pad.number = (index + 1).to_string();
    }
    pads
}

/// Two pads beside each other, so far from middle to middle.
pub fn two_pads(apart: f64, [width, height]: [f64; 2], room: [f64; 2]) -> Footprint {
    let at = |x| Pad { at: mm(x, 0.0), ..surface_pad(box_shape(width, height)) };
    Footprint { drawings: vec![courtyard(room)], ..footprint(numbered(vec![at(-apart / 2.0), at(apart / 2.0)])) }
}

pub fn small() -> Footprint {
    two_pads(1.65, [0.8, 0.95], [2.96, 1.46])
}

/// With wires through the board.
pub fn wired() -> Footprint {
    let at = |x| pad(PadKind::Through, mm(x, 0.0), round(1.6), &ALL_LAYERS);
    Footprint { drawings: vec![courtyard([12.26, 3.0])], ..footprint(numbered(vec![at(-5.08), at(5.08)])) }
}

/// Two rows, counted around like those of every chip.
pub fn two_rows(pins: usize, pitch: f64, apart: f64) -> Footprint {
    let half = pins / 2;
    let length = (half - 1) as f64 * pitch;
    let pads = (0..pins).map(|index| {
        let (x, step) = if index < half { (-apart / 2.0, index) } else { (apart / 2.0, pins - 1 - index) };
        Pad { at: mm(x, length / 2.0 - step as f64 * pitch), ..surface_pad(box_shape(1.6, pitch * 0.5)) }
    });
    let room = [apart + 2.1, length + pitch + 1.0];
    Footprint { drawings: vec![courtyard(room)], ..footprint(numbered(pads.collect())) }
}

/// Four rows.
pub fn four_rows(pins: usize, pitch: f64) -> Footprint {
    let side = pins / 4;
    let length = (side - 1) as f64 * pitch;
    let out = length / 2.0 + 1.9;
    let pads = (0..pins).map(|index| {
        let along = length / 2.0 - (index % side) as f64 * pitch;
        let (x, y) = [(-out, along), (-along, -out), (out, -along), (along, out)][index / side];
        let shape = if (index / side).is_multiple_of(2) { box_shape(1.5, 0.3) } else { box_shape(0.3, 1.5) };
        Pad { at: mm(x, y), ..surface_pad(shape) }
    });
    let room = 2.0 * out + 2.0;
    Footprint { drawings: vec![courtyard([room, room])], ..footprint(numbered(pads.collect())) }
}

/// A row of pins with holes. It has no courtyard of its own.
pub fn header(pins: usize) -> Footprint {
    let at = |index| pad(PadKind::Through, mm(0.0, index as f64 * -2.54), round(1.7), &ALL_LAYERS);
    let source = Some(LibraryRef::new("Connector_PinHeader_2.54mm", "PinHeader_Vertical"));
    Footprint { source, ..footprint(numbered((0..pins).map(at).collect())) }
}

/// A socket whose body reaches 6 mm downwards from its pins. The edge of the board belongs 2 mm above its front, where
/// the print ends.
pub fn socket(pins: usize) -> Footprint {
    let width = pins as f64 * 2.0;
    let at = |index| Pad { at: mm(index as f64 * 2.0 - width / 2.0 + 1.0, 0.0), ..surface_pad(box_shape(1.0, 1.5)) };
    let [low, high] = [[-width / 2.0, -6.0], [width / 2.0, 0.5]];
    let drawings = vec![
        drawn(Layer::Body(Side::Front), low, high),
        drawn(Layer::Print(Side::Front), [low[0], -4.0], high),
        drawn(Layer::Courtyard(Side::Front), [low[0] - 0.5, low[1] - 0.5], [high[0] + 0.5, 1.5]),
    ];
    let source = Some(LibraryRef::new("Connector_USB", "Socket_Horizontal"));
    Footprint { source, drawings, ..footprint(numbered((0..pins).map(at).collect())) }
}

pub fn mounting_hole() -> Footprint {
    let hole = pad(PadKind::Hole, mm(0.0, 0.0), round(3.2), &["F.Cu", "B.Cu"]);
    let hole = Pad { number: String::new(), hole: Some(size(3.2, 3.2)), ..hole };
    let round = Shape::Circle { center: mm(0.0, 0.0), radius: long(3.45) };
    let source = Some(LibraryRef::new("MountingHole", "MountingHole_3.2mm_M3"));
    let drawings = vec![drawing(Layer::Courtyard(Side::Front), round)];
    Footprint { source, drawings, ..footprint(vec![hole]) }
}

/// An L, which leaves room for others in its corner.
pub fn angle_shaped() -> Footprint {
    let corners = [[0.0, 0.0], [20.0, 0.0], [20.0, 4.0], [4.0, 4.0], [4.0, 20.0], [0.0, 20.0]];
    let at = |x, y| Pad { at: mm(x, y), ..surface_pad(box_shape(1.0, 1.0)) };
    let drawings = vec![drawing(Layer::Courtyard(Side::Front), polygon(&corners))];
    Footprint { drawings, ..footprint(numbered(vec![at(2.0, 18.0), at(18.0, 2.0)])) }
}

/// Layers by their names in KiCad.
pub fn on(names: &[&str]) -> LayerSet {
    layers(names)
}
