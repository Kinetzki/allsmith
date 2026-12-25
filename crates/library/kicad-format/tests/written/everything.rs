//! A footprint with every kind of thing in it.

use allsmith_electronics_model::{
    Angle, AreaJoin, ComponentModel, CopperLayer, Footprint, Forbidden, Horizontal, Keepout, Layer, LayerDrawing,
    LayerSet, LayerText, Length, LibraryRef, Mount, Pad, PadBase, PadDrawing, PadKind, PadRules, PadShape, Point,
    Presence, Ratio, Shape, Side, Size, TextPlace, TextStyle, Vertical, testing::chip,
};

/// Nothing in it may end a string, a list or a file, and nothing may become a variable.
pub const HOSTILE: &str = "a\"b\\ (c) ${REFERENCE x} ${KICAD10_3DMODEL_DIR} \\${OTHER} {slash} / ~{d} 東京 \u{202e}ä";

pub fn mm(x: f64, y: f64) -> Point {
    Point::try_from([x, y]).unwrap()
}

pub fn length(mm: f64) -> Length {
    Length::try_from(mm).unwrap()
}

fn size(width: f64, height: f64) -> Size {
    Size::new(length(width), length(height))
}

fn layers(names: &[&str]) -> LayerSet {
    LayerSet::from_names(names.iter().copied()).unwrap()
}

pub fn every_shape() -> Vec<Shape> {
    vec![
        Shape::Lines { points: vec![mm(-1.0, -2.0), mm(0.5, -2.5), mm(1.0, -2.0)] },
        Shape::Polygon { points: vec![mm(0.0, 0.0), mm(1.25, 0.1), mm(0.6, 0.9)] },
        Shape::Rectangle { from: mm(1.0, 1.0), to: mm(-0.000_001, 2.0) },
        Shape::Circle { center: mm(0.3, 0.4), radius: length(0.123_457) },
        Shape::Arc { start: mm(1.0, 0.0), middle: mm(0.0, 1.0), end: mm(-1.0, 0.0) },
        Shape::Curve { points: [mm(0.0, 0.0), mm(1.0, 1.0), mm(2.0, -1.0), mm(3.0, 0.0)] },
    ]
}

fn every_pad_shape() -> Vec<PadShape> {
    let drawings = every_shape().into_iter().map(|shape| {
        let filled = shape.is_closed();
        PadDrawing { shape, width: length(0.15), filled }
    });
    vec![
        PadShape::Circle { diameter: length(1.6) },
        PadShape::Oval { size: size(1.5, 1.7) },
        PadShape::Rectangle { size: size(1.5, 1.600_001) },
        PadShape::Rounded { size: size(1.5, 1.7), radius: length(0.333_333) },
        PadShape::Rounded { size: size(1.55, 1.7), radius: Length::ZERO },
        PadShape::Custom { base: PadBase::Circle, size: size(1.5, 1.5), drawings: drawings.collect() },
        PadShape::Custom { base: PadBase::Rectangle, size: size(1.4, 1.5), drawings: Vec::new() },
    ]
}

fn every_pad() -> Vec<Pad> {
    let kinds = [
        (PadKind::Surface, None, &["F.Cu", "F.Paste", "F.Mask"][..]),
        (PadKind::Contact, None, &["B.Cu", "B.Mask"]),
        (PadKind::Through, Some(size(0.8, 0.8)), &["*.Cu", "*.Mask"]),
        (PadKind::Through, Some(size(0.6, 1.1)), &["*.Cu", "*.Mask", "F.Paste"]),
        (PadKind::Hole, Some(size(1.0, 1.0)), &["*.Cu", "*.Mask"]),
        (PadKind::Surface, None, &["F.Paste"]),
    ];
    let mut pads = Vec::new();
    for (row, (kind, hole, names)) in kinds.into_iter().enumerate() {
        // KiCad takes the numbers off mere holes and openings.
        let has_number = kind != PadKind::Hole && names.iter().any(|name| name.ends_with(".Cu"));
        for (column, shape) in every_pad_shape().into_iter().enumerate() {
            let number = if has_number { format!("{row}{column}") } else { String::new() };
            pads.push(Pad {
                number,
                kind,
                at: mm(5.0 * column as f64 + 0.123_457, 5.0 * row as f64),
                angle: Angle::try_from(37.123_456 * column as f64).unwrap(),
                shape,
                // Without a hole, there is nothing that the copper could lie beside.
                offset: if row == 3 { mm(0.2, -0.1) } else { Point::ORIGIN },
                hole,
                layers: layers(names),
                rules: rules(row + column),
            });
        }
    }
    pads[0].number = HOSTILE.into();
    pads[1].number = String::new();
    pads
}

fn rules(index: usize) -> PadRules {
    let joins =
        [None, Some(AreaJoin::Spokes), Some(AreaJoin::Solid), Some(AreaJoin::SpokesForHoles), Some(AreaJoin::None)];
    let is_set = |every: usize| index % every == 1;
    PadRules {
        clearance: is_set(2).then(|| length(0.25)),
        mask_margin: is_set(3).then_some(Length::ZERO),
        paste_margin: is_set(4).then(|| length(-0.05)),
        paste_ratio: is_set(5).then(|| Ratio::try_from(-0.1).unwrap()),
        area: joins[index % joins.len()],
        spoke_width: is_set(2).then(|| length(0.4)),
        spoke_gap: is_set(3).then(|| length(0.45)),
    }
}

/// At every quarter and beside each of them, with every anchor.
fn every_text() -> Vec<LayerText> {
    let anchors = [
        (Horizontal::Left, Vertical::Top),
        (Horizontal::Center, Vertical::Center),
        (Horizontal::Right, Vertical::Bottom),
    ];
    let layers =
        [Layer::Print(Side::Front), Layer::Copper(CopperLayer::BACK), Layer::Body(Side::Back), Layer::Drawings];
    let words = ["${REFERENCE}", "of ${VALUE}\nand ${REFERENCE}", HOSTILE, "two\nlines"];
    let text = |index: usize| {
        let (horizontal, vertical) = anchors[index % 3];
        let style = TextStyle {
            size: size(1.0, 1.2),
            pen: length(0.153),
            italic: index.is_multiple_of(3),
            horizontal,
            vertical,
        };
        let angle = Angle::try_from(45.0 * index as f64 + if index >= 8 { 0.000_001 } else { 0.0 }).unwrap();
        LayerText {
            layer: layers[index % layers.len()],
            text: words[index / 2 % words.len()].into(),
            place: TextPlace { at: mm(index as f64, -3.0), angle, style, hidden: index == 7 },
        }
    };
    (0..16).map(text).collect()
}

fn every_drawing() -> Vec<LayerDrawing> {
    let layers = [
        Layer::Print(Side::Front),
        Layer::Courtyard(Side::Back),
        Layer::Copper(CopperLayer::FRONT),
        Layer::Mask(Side::Front),
        Layer::User(45),
        Layer::Margin,
    ];
    let mut drawings = Vec::new();
    for (index, shape) in every_shape().into_iter().enumerate() {
        for (width, filled) in [(0.12, false), (0.1, true), (0.0, true)] {
            drawings.push(LayerDrawing { layer: layers[index], shape: shape.clone(), width: length(width), filled });
        }
    }
    drawings
}

pub fn every_kind_of_thing() -> Footprint {
    let place = |angle: f64, y: f64| TextPlace {
        at: mm(0.1, y),
        angle: Angle::try_from(angle).unwrap(),
        style: TextStyle { horizontal: Horizontal::Left, ..TextStyle::BOARD },
        hidden: false,
    };
    let bans = |forbids: Forbidden, names: &[&str]| Keepout {
        layers: layers(names),
        outline: vec![mm(0.0, 0.0), mm(3.0, 0.1), mm(2.9, 3.0)],
        forbids,
    };
    let sample = chip("Every (thing), 1-2 'ä' {x}");
    Footprint {
        source: Some(LibraryRef::new("Some library", "R_0603/1608 metric")),
        description: HOSTILE.into(),
        mount: Mount::ThroughHole,
        presence: Presence { in_bill: false, ..Presence::default() },
        models: vec![ComponentModel {
            file: "Resistor_SMD.3dshapes/R (0603) ä.step".into(),
            copy: None,
            offset: [length(1.5), length(-0.123_457), Length::ZERO],
            rotation: [Angle::ZERO, Angle::try_from(-90.5).unwrap(), Angle::from_degrees(180)],
            scale: [Ratio::ONE, Ratio::try_from(0.393_7).unwrap(), Ratio::try_from(2.5).unwrap()],
        }],
        reference_text: LayerText { place: place(90.0, 1.0), ..sample.reference_text.clone() },
        value_text: LayerText { place: place(-30.5, -1.0), ..sample.value_text.clone() },
        pads: every_pad(),
        drawings: every_drawing(),
        texts: every_text(),
        keepouts: vec![
            bans(Forbidden { tracks: true, vias: true, ..Forbidden::default() }, &["F.Cu"]),
            bans(Forbidden { pads: true, areas: true, components: true, ..Forbidden::default() }, &["*.Cu"]),
        ],
        net_ties: vec![vec!["02".into(), "03".into()], vec!["a,b".into(), "20".into(), "\\".into()]],
        ..sample
    }
}
