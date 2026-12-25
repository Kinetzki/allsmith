//! Writes the numbers of pads on them.

use std::{collections::BTreeMap, ops::Range, sync::Arc};

use allsmith_electronics_model::{Angle, Bounds, Frame, Layer, Length, Patch, Point, Side, Size, TextStyle};
use allsmith_electronics_state::{PlacedFootprint, PlacedPad};
use allsmith_flat_scene::{Pen, Piece};

use super::{Job, order::Level, parts};
use crate::{colors, surface::cover};

/// The letters that KiCad writes on pads, at the largest size they get.
const STYLE: TextStyle = TextStyle {
    size: Size::new(Length::from_um(900), Length::from_um(1000)),
    ..TextStyle::plain(Length::from_um(1000), Length::from_um(150))
};
/// So much of the room on a pad is used.
const FILLED: f64 = 0.9;
/// A pad whose sides differ less counts as square, as in KiCad.
const SQUARE: f64 = 0.95;

/// Those of a footprint on the front. Each lies right on its pad, so what covers the pad covers it, too.
pub fn draw(footprint: &PlacedFootprint) -> Vec<Job<'_>> {
    parts(footprint).map(|pads| -> Job { Box::new(move || write_all(footprint, pads)) }).collect()
}

fn write_all(footprint: &PlacedFootprint, pads: Range<usize>) -> Vec<(Level, Arc<Piece>)> {
    let first = pads.start;
    let mut pens = BTreeMap::new();
    for pad in pads.filter_map(|index| footprint.pad(index)) {
        let Some(level) = level(&pad) else { continue };
        let new = || Pen::new(format!("{level}/pad numbers from {first}"), colors::PAD_NUMBER);
        cover(pens.entry(level).or_insert_with(new), &write(&pad));
    }
    pens.into_iter().filter_map(|(level, pen)| Some((level, pen.finish()?))).collect()
}

/// None for a pad without copper on the outside of the board.
fn level(pad: &PlacedPad) -> Option<Level> {
    if pad.hole.is_some() {
        return Some(Level::Holes);
    }
    let outside = [Side::Front, Side::Back].map(|side| Layer::Copper(side.copper()));
    outside.into_iter().find(|layer| pad.layers.contains(*layer)).map(Level::Layer)
}

/// As large as the pad allows. It runs along a narrow pad and is level on all others.
fn write(pad: &PlacedPad) -> Vec<Patch> {
    let mut number = STYLE.patches(&pad.pad.number);
    let (Some(text), Some(copper)) = (Bounds::around(&number), Bounds::around(&pad.pad.shape.patches())) else {
        return Vec::new();
    };
    let [width, height] = [copper.width() as f64, copper.height() as f64];
    let (length, narrow) = (width.max(height), width.min(height));
    let angle = if narrow > SQUARE * length {
        Angle::ZERO
    } else if width > height {
        pad.angle
    } else {
        pad.angle + Angle::from_degrees(90)
    };
    let angle = if angle.is_on_its_head() { angle + Angle::from_degrees(180) } else { angle };
    let frame = Frame::new(pad.frame.point(copper.center()), angle);
    let scale = (FILLED * fit([text.width() as f64, text.height() as f64], length, narrow)).min(1.0);
    let scaled = |nm: i64| (nm as f64 * scale).round() as i64;
    for line in &mut number {
        for corner in &mut line.core {
            let from_middle = *corner - text.center();
            *corner = frame.point(Point::nm(scaled(from_middle.x), scaled(from_middle.y)));
        }
        line.radius = scaled(line.radius);
    }
    number
}

/// The size at which a box just fits into an oval, as a multiple of its own.
fn fit([width, height]: [f64; 2], length: f64, narrow: f64) -> f64 {
    let straight = length - narrow;
    let largest = narrow / height;
    if largest * width <= straight {
        return largest;
    }
    // Its corners touch the round ends.
    let diagonal = width.powi(2) + height.powi(2);
    (width * straight + (narrow.powi(2) * diagonal - (height * straight).powi(2)).sqrt()) / diagonal
}
