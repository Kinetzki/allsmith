use std::collections::BTreeMap;

use allsmith_electronics_model::{
    Bounds, ComponentModel, CopperLayer, Footprint, Layer, Length, Pad, PadKind, Point, Side, Turn,
};

use crate::packed::Outline;

/// In nanometres: by how much the sides of two bodies can differ (A568),
const BODY: i64 = 110_000;
/// how far pads can lie apart along their row,
const ALONG: i64 = 60_000;
/// and towards the outside, because some are made longer for soldering by hand.
const OUTWARD: i64 = 500_000;
/// Narrower holes lead heat away, and no pin goes into them.
const NARROWEST_PIN: i64 = 450_000;
/// With fewer pads than this, none of them is taken for the one below the body.
const FEWEST: usize = 5;
/// The one below the body is larger than a usual pad, by this factor, or lies in the middle.
const LARGER: i64 = 3;
/// A pad whose sides differ by less does not say which way its row goes.
const SQUARE: i64 = 20_000;
const TURNS: [Turn; 4] = [Turn::None, Turn::Quarter, Turn::Half, Turn::ThreeQuarters];

/// What a 3D shape has to fit: the pads around a body, and the body as it is drawn.
pub struct Look<'f> {
    /// By their numbers, seen from the middle of the body.
    pads: BTreeMap<&'f str, Spot>,
    middle: Point,
    sides: [i64; 2],
    /// Both sides of the pad below the body together, 0 without one.
    pub below: i64,
}

struct Spot {
    at: Point,
    has_pin: bool,
    /// Whether it is longer along x than along y. None when it does not matter.
    lies: Option<bool>,
}

/// How the body of one footprint comes to lie on that of another.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Fit {
    turn: Turn,
    /// How far the pads are apart at most.
    pub off: i64,
    from: Point,
    to: Point,
}

impl<'f> Look<'f> {
    /// None for a footprint of which no body is drawn, or that has no pads with numbers.
    pub fn of(footprint: &'f Footprint) -> Option<Self> {
        let body = footprint.drawings.iter().filter(|drawing| drawing.layer == Layer::Body(Side::Front));
        let body = Bounds::of(body.flat_map(|drawing| drawing.shape.path()))?;
        let middle = body.center();
        let mut largest: BTreeMap<&str, &Pad> = BTreeMap::new();
        for pad in footprint.pads.iter().filter(|pad| is_for_a_pin(pad)) {
            let known = largest.entry(&pad.number).or_insert(pad);
            if area(pad) > area(known) {
                *known = pad;
            }
        }
        let below = pads_below(&largest, middle);
        largest.retain(|number, _| !below.contains_key(number));
        let pads: BTreeMap<_, _> = largest.into_iter().map(|(number, pad)| (number, Spot::of(pad, middle))).collect();
        let below = below.values().map(|pad| sides(pad).iter().sum::<i64>()).max().unwrap_or_default();
        (!pads.is_empty()).then_some(Self { pads, middle, sides: [body.width(), body.height()], below })
    }

    /// `None` for what the library cannot keep, such as a body of kilometres.
    pub fn outline(&self, shape: &str) -> Option<Outline> {
        let [width, height] = self.sides.map(|side| u32::try_from(side / 1_000));
        let pads = u32::try_from(self.pads.len()).ok()?;
        Some(Outline { shape: shape.to_owned(), pads, width: width.ok()?, height: height.ok()? })
    }

    /// Whether it is worth reading that footprint.
    pub fn could_fit(&self, other: &Outline) -> bool {
        let sides = [other.width, other.height].map(|side| i64::from(side) * 1_000);
        // What is kept is cut to whole micrometres.
        let is_near = |sides: [i64; 2]| self.is_as_large_as(sides, BODY + 1_000);
        other.pads as usize == self.pads.len() && (is_near(sides) || is_near([sides[1], sides[0]]))
    }

    fn is_as_large_as(&self, sides: [i64; 2], tolerance: i64) -> bool {
        self.sides.iter().zip(sides).all(|(own, other)| (own - other).abs() <= tolerance)
    }

    /// The turn that brings the pads of the other footprint onto these.
    pub fn fit(&self, other: &Look<'_>) -> Option<Fit> {
        if !self.pads.keys().eq(other.pads.keys()) {
            return None;
        }
        let fits = TURNS.into_iter().filter_map(|turn| {
            let [width, height] = other.sides;
            let is_upright = matches!(turn, Turn::None | Turn::Half);
            let sides = if is_upright { [width, height] } else { [height, width] };
            if !self.is_as_large_as(sides, BODY) {
                return None;
            }
            let apart = self.pads.values().zip(other.pads.values()).map(|(own, other)| own.apart(other, turn));
            let off = apart.reduce(|one, next| Some(one?.max(next?))).flatten()?;
            Some(Fit { turn, off, from: other.middle, to: self.middle })
        });
        fits.min_by_key(|fit| fit.off)
    }
}

impl Spot {
    fn of(pad: &Pad, middle: Point) -> Self {
        let [width, height] = sides(pad);
        let has_pin = pad.hole.is_some();
        let lies = (!has_pin && (width - height).abs() >= SQUARE).then(|| (width > height) == is_level(pad));
        Self { at: pad.at - middle, has_pin, lies }
    }

    /// How far they are apart when the other one is turned. None if it cannot be the same pin.
    fn apart(&self, other: &Self, turn: Turn) -> Option<i64> {
        if self.has_pin != other.has_pin {
            return None;
        }
        let Point { x, y } = turned(other.at, turn) - self.at;
        let (x, y) = (x.abs(), y.abs());
        let fits = match self.lies {
            Some(true) => y <= ALONG && x <= OUTWARD,
            Some(false) => x <= ALONG && y <= OUTWARD,
            None => x.max(y) <= ALONG,
        };
        fits.then_some(x.max(y))
    }
}

impl Fit {
    /// The place of the other footprint's shape on this one. As KiCad counts, it is turned about z last, and with the
    /// clock.
    pub fn moved(&self, shape: ComponentModel) -> ComponentModel {
        let [x, y, z] = shape.offset;
        let Point { x, y } = turned(Point { x: x.nm(), y: y.nm() } - self.from, self.turn) + self.to;
        let [about_x, about_y, about_z] = shape.rotation;
        ComponentModel {
            offset: [Length::from_nm(x), Length::from_nm(y), z],
            rotation: [about_x, about_y, about_z - self.turn.into()],
            ..shape
        }
    }
}

/// Those that carry heat. Several belong to a part with several of them, each larger than the pads around it.
fn pads_below<'f>(pads: &BTreeMap<&'f str, &'f Pad>, middle: Point) -> BTreeMap<&'f str, &'f Pad> {
    if pads.len() < FEWEST {
        return BTreeMap::new();
    }
    let mut areas: Vec<i64> = pads.values().map(|pad| area(pad)).collect();
    areas.sort_unstable();
    let usual = areas[areas.len() / 2];
    let is_below = |pad: &Pad| pad.hole.is_none() && (area(pad) > LARGER * usual || covers(pad, middle));
    pads.iter().filter(|(_, pad)| is_below(pad)).map(|(number, pad)| (*number, *pad)).collect()
}

fn is_for_a_pin(pad: &Pad) -> bool {
    let is_wide_enough = pad.hole.is_none_or(|hole| hole.smaller().nm() >= NARROWEST_PIN);
    let is_in_front = pad.hole.is_some() || pad.layers.contains(Layer::Copper(CopperLayer::FRONT));
    !pad.number.is_empty() && pad.kind != PadKind::Hole && is_wide_enough && is_in_front
}

fn covers(pad: &Pad, point: Point) -> bool {
    let [width, height] = sides(pad);
    let [width, height] = if is_level(pad) { [width, height] } else { [height, width] };
    let Point { x, y } = pad.at - point;
    2 * x.abs() < width && 2 * y.abs() < height
}

fn sides(pad: &Pad) -> [i64; 2] {
    let size = pad.shape.size();
    [size.width.nm(), size.height.nm()]
}

fn area(pad: &Pad) -> i64 {
    let [width, height] = sides(pad).map(|side| side / 1_000);
    width * height
}

/// Whether its width goes along x rather than along y.
fn is_level(pad: &Pad) -> bool {
    let [x, y] = pad.angle.direction();
    x.abs() > y.abs()
}

fn turned(Point { x, y }: Point, turn: Turn) -> Point {
    match turn {
        Turn::None => Point::nm(x, y),
        Turn::Quarter => Point::nm(-y, x),
        Turn::Half => Point::nm(-x, -y),
        Turn::ThreeQuarters => Point::nm(y, -x),
    }
}
