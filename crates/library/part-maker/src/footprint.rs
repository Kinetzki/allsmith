//! The pads with what is drawn around them.

use allsmith_electronics_model::{
    Angle, Bounds, Footprint, FootprintId, Layer, LayerDrawing, LayerSet, LayerText, Length, LibraryRef, Mount, Pad,
    PadKind, PadRules, PadShape, Point, Presence, REFERENCE, Shape, Side, TextPlace, TextStyle, VALUE,
};

use crate::{
    described::{DescribedPad, DescribedPart, PadForm},
    print,
};

/// Between the courtyard and what it surrounds (A167).
const AROUND: i64 = 250_000;
/// The courtyard ends on this grid, as KiCad's own do.
const STEP: i64 = 10_000;
const COURTYARD_PEN: Length = Length::from_um(50);
const BODY_PEN: Length = Length::from_um(100);
/// Corners are rounded by a quarter of the smaller side, but no more than this.
const LARGEST_RADIUS: Length = Length::from_um(250);
const FRONT: Side = Side::Front;

pub fn of(part: &DescribedPart, source: &LibraryRef) -> Footprint {
    let pads: Vec<Pad> = part.pads.iter().map(pad).collect();
    let corner = Point::nm(part.body.width.nm() / 2, part.body.height.nm() / 2);
    let body = Bounds { min: -corner, max: corner };
    let copper: Vec<Bounds> = pads.iter().filter_map(|pad| Bounds::around(&pad.patches())).collect();
    let all = copper.iter().fold(body, |all, bounds| all.and(*bounds)).grown(AROUND);
    let outward =
        |place: i64| if place < 0 { place.div_euclid(STEP) * STEP } else { -(-place).div_euclid(STEP) * STEP };
    let courtyard = Bounds {
        min: Point::nm(outward(all.min.x), outward(all.min.y)),
        max: Point::nm(outward(all.max.x), outward(all.max.y)),
    };
    let first = part.pads.iter().position(|pad| ["1", "A1"].contains(&pad.number.as_str()));
    let mut drawings = vec![
        rectangle(Layer::Courtyard(FRONT), courtyard, COURTYARD_PEN),
        rectangle(Layer::Body(FRONT), body, BODY_PEN),
    ];
    drawings.extend(print::around(body, &copper, first));
    let text = |layer, text: &str, y: i64| {
        let place = TextPlace { at: Point::nm(0, y), angle: Angle::ZERO, style: TextStyle::BOARD, hidden: false };
        LayerText { layer, text: text.to_owned(), place }
    };
    let beside = TextStyle::BOARD.size.height.nm();
    Footprint {
        id: FootprintId::new(),
        name: source.name.clone(),
        source: Some(source.clone()),
        description: part.description.clone(),
        mount: mount(&pads),
        presence: Presence::default(),
        height: part.height,
        models: Vec::new(),
        reference_text: text(Layer::Print(FRONT), REFERENCE, courtyard.max.y + beside),
        value_text: text(Layer::Body(FRONT), VALUE, courtyard.min.y - beside),
        pads,
        drawings,
        texts: Vec::new(),
        keepouts: Vec::new(),
        net_ties: Vec::new(),
    }
}

pub fn pad(described: &DescribedPad) -> Pad {
    let size = described.size;
    let shape = match described.form {
        _ if described.is_bare_hole() => PadShape::Oval { size },
        PadForm::Rounded => {
            let radius = Length::from_nm(size.smaller().nm() / 4).min(LARGEST_RADIUS);
            PadShape::Rounded { size, radius }
        }
        PadForm::Rectangle => PadShape::Rectangle { size },
        PadForm::Oval if size.width == size.height => PadShape::Circle { diameter: size.width },
        PadForm::Oval => PadShape::Oval { size },
    };
    let kind = match described.hole {
        None => PadKind::Surface,
        Some(_) if described.is_bare_hole() => PadKind::Hole,
        Some(_) => PadKind::Through,
    };
    let layers = match kind {
        PadKind::Surface => {
            LayerSet::from_iter([Layer::Copper(FRONT.copper()), Layer::Paste(FRONT), Layer::Mask(FRONT)])
        }
        _ => {
            let mask = LayerSet::from_iter([Layer::Mask(FRONT), Layer::Mask(Side::Back)]);
            LayerSet::ALL_COPPER.and(mask)
        }
    };
    Pad {
        number: described.number.clone(),
        kind,
        at: described.at,
        angle: described.angle,
        shape,
        offset: Point::ORIGIN,
        hole: described.hole,
        layers,
        rules: PadRules::default(),
    }
}

fn mount(pads: &[Pad]) -> Mount {
    let has = |kind| pads.iter().any(|pad| pad.kind == kind);
    if has(PadKind::Through) {
        Mount::ThroughHole
    } else if has(PadKind::Surface) {
        Mount::Surface
    } else {
        Mount::Other
    }
}

fn rectangle(layer: Layer, Bounds { min, max }: Bounds, width: Length) -> LayerDrawing {
    LayerDrawing { layer, shape: Shape::Rectangle { from: min, to: max }, width, filled: false }
}
