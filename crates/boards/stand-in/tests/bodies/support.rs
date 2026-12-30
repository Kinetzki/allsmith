//! Footprints that are drawn for one test. Places are in micrometres.

use allsmith_doc_model::Point2;
use allsmith_electronics_model::{
    Angle, Footprint, Layer, LayerDrawing, LayerSet, Length, LibraryRef, Pad, PadKind, PadRules, PadShape, Point,
    Shape, Side, Size, testing::header,
};
use allsmith_sketch_outline::Segment;
use allsmith_stand_in::{SimpleBody, body};

pub const BODY: Layer = Layer::Body(Side::Front);
pub const COURTYARD: Layer = Layer::Courtyard(Side::Front);

/// Nothing is drawn of it, and it has no pads.
pub fn part(library: &str, name: &str) -> Footprint {
    let source = Some(LibraryRef::new(library, name));
    Footprint { source, pads: Vec::new(), drawings: Vec::new(), ..header(name) }
}

pub fn drawn(layer: Layer, shapes: impl IntoIterator<Item = Shape>) -> Vec<LayerDrawing> {
    let drawing = |shape| LayerDrawing { layer, shape, width: Length::from_um(100), filled: false };
    shapes.into_iter().map(drawing).collect()
}

pub fn line(from: [i64; 2], to: [i64; 2]) -> Shape {
    Shape::Lines { points: vec![at(from), at(to)] }
}

/// Straight lines from place to place that do not lead back to the first one.
pub fn path(places: &[[i64; 2]]) -> Shape {
    Shape::Lines { points: places.iter().copied().map(at).collect() }
}

pub fn arc(start: [i64; 2], middle: [i64; 2], end: [i64; 2]) -> Shape {
    Shape::Arc { start: at(start), middle: at(middle), end: at(end) }
}

pub fn circle(center: [i64; 2], radius: i64) -> Shape {
    Shape::Circle { center: at(center), radius: Length::from_um(radius) }
}

pub fn rectangle(from: [i64; 2], to: [i64; 2]) -> Shape {
    Shape::Rectangle { from: at(from), to: at(to) }
}

pub fn at([x, y]: [i64; 2]) -> Point {
    Point::um(x, y)
}

/// Rectangular copper on the front.
pub fn surface(number: &str, place: [i64; 2], [width, height]: [i64; 2]) -> Pad {
    Pad {
        number: number.into(),
        kind: PadKind::Surface,
        at: at(place),
        angle: Angle::ZERO,
        shape: PadShape::Rectangle { size: Size::new(Length::from_um(width), Length::from_um(height)) },
        offset: Point::ORIGIN,
        hole: None,
        layers: LayerSet::from_names(["F.Cu", "F.Paste", "F.Mask"]).unwrap(),
        rules: PadRules::default(),
    }
}

/// A plated hole with 0.4 mm of copper around it.
pub fn plated(number: &str, place: [i64; 2], [width, height]: [i64; 2]) -> Pad {
    Pad {
        kind: PadKind::Through,
        hole: Some(Size::new(Length::from_um(width), Length::from_um(height))),
        layers: LayerSet::from_names(["*.Cu", "*.Mask"]).unwrap(),
        ..surface(number, place, [width + 800, height + 800])
    }
}

pub fn shown(footprint: &Footprint) -> SimpleBody {
    body(footprint).expect("the part has a body")
}

/// What an outline encloses, in square millimetres. It is negative if the outline runs clockwise.
pub fn area(outline: &[Segment]) -> f64 {
    let corners: Vec<Point2> = outline.iter().flat_map(Segment::corners).collect();
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|(a, b)| (a[0] * b[1] - a[1] * b[0]) / 2.0).sum()
}

/// The lowest and the highest corner of the rectangle around an outline, in micrometres.
pub fn extent(outline: &[Segment]) -> [[i64; 2]; 2] {
    let corners = || outline.iter().flat_map(Segment::corners);
    let side = |axis: usize, larger: fn(f64, f64) -> f64| {
        let side = corners().map(|corner| corner[axis]).reduce(larger).expect("the outline has corners");
        (side * 1e3).round() as i64
    };
    [f64::min, f64::max].map(|larger| [side(0, larger), side(1, larger)])
}
