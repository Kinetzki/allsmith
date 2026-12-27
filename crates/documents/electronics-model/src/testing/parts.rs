use crate::*;

fn on_page(at: Point) -> TextPlace {
    TextPlace { at, angle: Angle::ZERO, style: TextStyle::PAGE, hidden: false }
}

pub(super) fn pin(number: &str, name: &str, kind: PinKind, at: Point, turn: Turn) -> Pin {
    Pin {
        number: number.into(),
        name: name.into(),
        kind,
        shape: PinShape::Line,
        at,
        turn,
        length: Length::from_um(1270),
        hidden: false,
    }
}

fn body(from: Point, to: Point) -> SymbolDrawing {
    SymbolDrawing { shape: Shape::Rectangle { from, to }, width: Length::from_um(254), fill: SymbolFill::Body }
}

pub(super) fn symbol(name: &str, prefix: &str, unit: SymbolUnit) -> Symbol {
    Symbol {
        id: SymbolId::new(),
        name: name.into(),
        source: Some(LibraryRef::new("Device", name)),
        kind: SymbolKind::Part,
        prefix: prefix.into(),
        value: name.into(),
        description: String::new(),
        datasheet: String::new(),
        footprint: None,
        presence: Presence::default(),
        pin_labels: PinLabels::default(),
        reference_text: on_page(Point::um(2540, 1270)),
        value_text: on_page(Point::um(2540, -1270)),
        units: vec![unit],
    }
}

/// Pin 1 ends 3.81 mm above the middle, pin 2 as far below.
pub fn two_pins(name: &str, prefix: &str) -> Symbol {
    let pins = vec![
        pin("1", "", PinKind::Passive, Point::um(0, 3810), Turn::ThreeQuarters),
        pin("2", "", PinKind::Passive, Point::um(0, -3810), Turn::Quarter),
    ];
    let drawings = vec![body(Point::um(-1016, -2540), Point::um(1016, 2540))];
    symbol(name, prefix, SymbolUnit { pins, drawings, ..SymbolUnit::default() })
}

/// `VDD` on pin 1, `SDA` on 3, `SCL` on 4, and `GND` on both 2 and 5.
pub fn controller() -> Symbol {
    let pins = vec![
        pin("1", "VDD", PinKind::PowerInput, Point::um(0, 7620), Turn::ThreeQuarters),
        pin("2", "GND", PinKind::PowerInput, Point::um(-2540, -7620), Turn::Quarter),
        pin("3", "SDA", PinKind::Bidirectional, Point::um(-7620, 2540), Turn::None),
        pin("4", "SCL", PinKind::Input, Point::um(-7620, 0), Turn::None),
        pin("5", "GND", PinKind::PowerInput, Point::um(2540, -7620), Turn::Quarter),
    ];
    let drawings = vec![body(Point::um(-6350, -6350), Point::um(6350, 6350))];
    symbol("MCU", "U", SymbolUnit { pins, drawings, ..SymbolUnit::default() })
}

pub fn supply(name: &str) -> Symbol {
    let pins = vec![pin("1", name, PinKind::PowerInput, Point::ORIGIN, Turn::ThreeQuarters)];
    let drawings = vec![SymbolDrawing {
        shape: Shape::Lines { points: vec![Point::ORIGIN, Point::um(0, -1270)] },
        width: Length::ZERO,
        fill: SymbolFill::None,
    }];
    let unit = SymbolUnit { pins, drawings, ..SymbolUnit::default() };
    Symbol { kind: SymbolKind::Supply, ..symbol(name, "#PWR", unit) }
}

fn pad(number: &str, kind: PadKind, at: Point, shape: PadShape, layers: &[&str]) -> Pad {
    Pad {
        number: number.into(),
        kind,
        at,
        angle: Angle::ZERO,
        shape,
        offset: Point::ORIGIN,
        hole: matches!(kind, PadKind::Through | PadKind::Hole).then(|| Size::square(Length::from_um(1000))),
        layers: LayerSet::from_names(layers.iter().copied()).expect("these are layers"),
        rules: PadRules::default(),
    }
}

fn on_board(layer: Layer, text: &str, y: i64) -> LayerText {
    let place = TextPlace { at: Point::um(0, y), angle: Angle::ZERO, style: TextStyle::BOARD, hidden: false };
    LayerText { layer, text: text.into(), place }
}

fn outline(layer: Layer, x: i64, y: i64) -> LayerDrawing {
    LayerDrawing {
        layer,
        shape: Shape::Rectangle { from: Point::um(-x, -y), to: Point::um(x, y) },
        width: Length::from_um(50),
        filled: false,
    }
}

fn footprint(name: &str, mount: Mount, pads: Vec<Pad>, drawings: Vec<LayerDrawing>) -> Footprint {
    Footprint {
        id: FootprintId::new(),
        name: name.into(),
        source: Some(LibraryRef::new("Samples", name)),
        description: String::new(),
        mount,
        presence: Presence::default(),
        height: None,
        models: Vec::new(),
        reference_text: on_board(Layer::Print(Side::Front), REFERENCE, 1430),
        value_text: on_board(Layer::Body(Side::Front), VALUE, -1430),
        pads,
        drawings,
        texts: Vec::new(),
        keepouts: Vec::new(),
        net_ties: Vec::new(),
    }
}

/// Pads 1 and 2 on the front, 0.8 by 0.95 mm, 0.825 mm left and right of the middle.
pub fn chip(name: &str) -> Footprint {
    let size = Size::new(Length::from_um(800), Length::from_um(950));
    let shape = PadShape::Rounded { size, radius: Length::from_um(200) };
    let layers = ["F.Cu", "F.Paste", "F.Mask"];
    let pads = [("1", -825), ("2", 825)];
    let pads = pads.map(|(number, x)| pad(number, PadKind::Surface, Point::um(x, 0), shape.clone(), &layers));
    let drawings = vec![outline(Layer::Courtyard(Side::Front), 1480, 730), outline(Layer::Body(Side::Front), 800, 412)];
    Footprint { height: Some(Length::from_um(450)), ..footprint(name, Mount::Surface, pads.into(), drawings) }
}

/// Plated holes 1 and 2, 1.27 mm above and below the middle.
pub fn header(name: &str) -> Footprint {
    let size = Size::square(Length::from_um(1700));
    let round = PadShape::Circle { diameter: size.width };
    let pads = vec![
        pad("1", PadKind::Through, Point::um(0, 1270), PadShape::Rectangle { size }, &["*.Cu", "*.Mask"]),
        pad("2", PadKind::Through, Point::um(0, -1270), round, &["*.Cu", "*.Mask"]),
    ];
    footprint(name, Mount::ThroughHole, pads, vec![outline(Layer::Courtyard(Side::Front), 1800, 3050)])
}
