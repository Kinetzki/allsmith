//! What is seen of a part besides its block: pins in its holes, feet on its pads, and the dot at its first pin.

use std::collections::{HashMap, HashSet};

use allsmith_doc_model::Point2;
use allsmith_electronics_model::{Angle, CopperLayer, Footprint, Frame, Layer, Length, Pad, PadKind, Point, Size};
use allsmith_sketch_outline::{Region, Segment};

use crate::{
    Block, Dot,
    outline::{closed, extent, polygon},
};

const METAL: [u8; 3] = [209, 209, 201];
const MARK: [u8; 3] = [148, 143, 133];
/// How far pins reach below the surface of the board and above it, in millimetres.
const PIN: [f64; 2] = [-3.0, 0.3];
/// A square pin as a part of its hole, in which it has to fit with its corners.
const PIN_IN_HOLE: f64 = 0.64;
/// Several holes with one number are vias if they are narrower than this.
const NARROWEST_SHARED_HOLE: Length = Length::from_um(600);
/// A foot as a part of its pad, and its height in millimetres or as a part of that of the block.
const FOOT_ON_PAD: f64 = 0.84;
const FOOT_HEIGHT: f64 = 0.2;
const FOOT_IN_BLOCK: f64 = 0.25;
/// If more of a pad than this lies outside of the block, a lead goes there. All others are soldered to the block itself,
/// where the metal is seen on its sides.
const LEAD: f64 = 2.0 / 3.0;
/// How far the metal on its sides stands out, in millimetres.
const PLATING: f64 = 0.015;
/// Measured in the narrower side of a block: how high it can be and still have a dot, how far that is from the sides, and
/// its radius.
const FLAT: f64 = 0.5;
const DOT_INSET: f64 = 0.2;
const DOT_RADIUS: f64 = 0.045;

/// `height` is that of the block.
pub fn legs(footprint: &Footprint, outline: &[Segment], height: f64) -> Vec<Block> {
    let mut shared: HashMap<&str, usize> = HashMap::new();
    for pad in &footprint.pads {
        *shared.entry(&pad.number).or_default() += 1;
    }
    let around = extent(outline);
    let leg = |pad: &Pad| match (pad.kind, pad.hole) {
        _ if pad.number.is_empty() => None,
        (PadKind::Through, Some(hole)) => {
            let is_via = shared[&*pad.number] > 1 && hole.smaller() < NARROWEST_SHARED_HOLE;
            (!is_via).then(|| pin(pad, hole))
        }
        (PadKind::Surface, None) if pad.layers.contains(Layer::Copper(CopperLayer::FRONT)) => {
            foot(pad, around, FOOT_HEIGHT.min(FOOT_IN_BLOCK * height))
        }
        _ => None,
    };
    footprint.pads.iter().filter_map(leg).collect()
}

/// For a flat part with a pad 1 or A1 among at least three. `mark` is the corner that the drawing marks as the first.
pub fn dot(footprint: &Footprint, outline: &[Segment], mark: Option<Point2>, height: f64) -> Option<Dot> {
    let pad = footprint.pads.iter().find(|pad| ["1", "A1"].contains(&&*pad.number))?;
    let first = mark.unwrap_or(pad.at.mm());
    let numbers: HashSet<&str> =
        footprint.pads.iter().map(|pad| &*pad.number).filter(|number| !number.is_empty()).collect();
    let [low, high] = extent(outline);
    let narrower = (high[0] - low[0]).min(high[1] - low[1]);
    if numbers.len() < 3 || height > FLAT * narrower {
        return None;
    }
    let inset = DOT_INSET * narrower;
    let place = [0, 1]
        .map(|axis| if first[axis] < low[axis].midpoint(high[axis]) { low[axis] + inset } else { high[axis] - inset });
    let circle = Segment::circle(place, DOT_RADIUS * narrower);
    let (_, left_out) = Region::new(&closed(outline), &[]).cut(&[closed(&[circle])]);
    left_out.is_empty().then_some(Dot { circle, color: MARK })
}

fn pin(pad: &Pad, hole: Size) -> Block {
    let play = hole.smaller().mm() * (1.0 - PIN_IN_HOLE);
    let frame = Frame::new(pad.at, pad.angle);
    let corners = corners(&frame, hole.width.mm() - play, hole.height.mm() - play);
    let [from, to] = PIN;
    Block { outline: polygon(&corners), from, to, color: METAL }
}

/// `None` below the block, where nobody sees it.
fn foot(pad: &Pad, [low, high]: [Point2; 2], to: f64) -> Option<Block> {
    let frame = Frame::new(pad.at, pad.angle).then(&Frame::new(pad.offset, Angle::ZERO));
    let size = pad.shape.size();
    let whole = corners(&frame, FOOT_ON_PAD * size.width.mm(), FOOT_ON_PAD * size.height.mm()).to_vec();
    let outside = 1.0 - area(&inside(&whole, low, high)) / area(&whole);
    let seen = match outside {
        _ if outside > LEAD => whole,
        _ if outside > 0.0 => inside(&whole, low.map(|side| side - PLATING), high.map(|side| side + PLATING)),
        _ => return None,
    };
    Some(Block { outline: polygon(&seen), from: 0.0, to, color: METAL })
}

/// Of a rectangle around the origin of `frame`, counter-clockwise.
fn corners(frame: &Frame, width: f64, depth: f64) -> [Point2; 4] {
    let half = |side: f64| (side * 5e5).round() as i64;
    let (x, y) = (half(width), half(depth));
    [[-x, -y], [x, -y], [x, y], [-x, y]].map(|[x, y]| frame.point(Point::nm(x, y)).mm())
}

fn area(corners: &[Point2]) -> f64 {
    let next = corners.iter().cycle().skip(1);
    corners.iter().zip(next).map(|(a, b)| a[0] * b[1] - a[1] * b[0]).sum::<f64>() / 2.0
}

/// The part of a polygon without dents that lies in an upright rectangle.
fn inside(corners: &[Point2], low: Point2, high: Point2) -> Vec<Point2> {
    let mut kept = corners.to_vec();
    for (axis, limit, towards) in [(0, low[0], 1.0), (1, low[1], 1.0), (0, high[0], -1.0), (1, high[1], -1.0)] {
        let depth = |at: &Point2| (at[axis] - limit) * towards;
        let mut inner = Vec::with_capacity(kept.len() + 1);
        for (at, next) in kept.iter().zip(kept.iter().cycle().skip(1)) {
            let (here, there) = (depth(at), depth(next));
            inner.extend((here >= 0.0).then_some(*at));
            if here * there < 0.0 {
                let share = here / (here - there);
                inner.push([0, 1].map(|axis| at[axis] + share * (next[axis] - at[axis])));
            }
        }
        kept = inner;
    }
    kept
}
