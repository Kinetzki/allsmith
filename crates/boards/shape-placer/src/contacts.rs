//! Where the pins and the feet of a part belong. Lengths are in millimetres.

use std::collections::HashMap;

use allsmith_electronics_model::{Angle, CopperLayer, Footprint, Frame, Layer, Length, Pad, PadKind, Point, Size};

use crate::{extent::Extent, turns::quarter_turns};

/// Several holes with one number are vias if they are narrower than this, and nothing goes through them.
const NARROWEST_SHARED_HOLE: Length = Length::from_um(600);
const NOTHING: Extent = Extent { low: [0.0; 2], high: [0.0; 2] };

pub struct Contacts {
    /// The copper around the holes, or the holes themselves where there is none.
    pub holes: Rectangles,
    /// Those holes, with the same numbers.
    pub drills: Rectangles,
    /// Which of them are for pins. The others are for pegs, which a part need not have.
    pub is_for_pin: Vec<bool>,
    /// What is soldered on the front.
    pub pads: Rectangles,
}

/// From left to right.
pub struct Rectangles {
    all: Vec<Rectangle>,
    /// None of them reaches further from its middle than this.
    reach: f64,
}

#[derive(Clone, Copy)]
pub struct Rectangle {
    pub number: usize,
    pub middle: [f64; 2],
    /// Where its width points to.
    along: [f64; 2],
    half: [f64; 2],
    is_round: bool,
    pub around: Extent,
}

impl Contacts {
    pub fn of(footprint: &Footprint) -> Self {
        let mut shared: HashMap<&str, usize> = HashMap::new();
        for pad in &footprint.pads {
            *shared.entry(&pad.number).or_default() += 1;
        }
        let is_via = |pad: &Pad, hole: Size| {
            !pad.number.is_empty() && shared[&*pad.number] > 1 && hole.smaller() < NARROWEST_SHARED_HOLE
        };
        let holes: Vec<(&Pad, Size)> = footprint
            .pads
            .iter()
            .filter_map(|pad| pad.hole.filter(|hole| !is_via(pad, *hole)).map(|hole| (pad, hole)))
            .collect();
        let is_for_pin = |(pad, _): &(&Pad, Size)| pad.kind == PadKind::Through && !pad.number.is_empty();
        let copper = |(pad, hole): &(&Pad, Size)| {
            let copper = pad.shape.size();
            let size = Size::new(copper.width.max(hole.width), copper.height.max(hole.height));
            (pad.at, pad.angle, size)
        };
        let is_flat = |pad: &&Pad| pad.hole.is_none() && pad.layers.contains(Layer::Copper(CopperLayer::FRONT));
        let flat = |pad: &Pad| (Frame::new(pad.at, pad.angle).point(pad.offset), pad.angle, pad.shape.size());
        Self {
            holes: Rectangles::new(holes.iter().map(copper)),
            drills: Rectangles::new(holes.iter().map(|(pad, hole)| (pad.at, pad.angle, *hole))).round(),
            is_for_pin: holes.iter().map(is_for_pin).collect(),
            pads: Rectangles::new(footprint.pads.iter().filter(is_flat).map(flat)),
        }
    }

    /// Against the clock.
    pub fn turned(&self, quarters: usize) -> Self {
        let [holes, drills, pads] = [&self.holes, &self.drills, &self.pads].map(|some| some.turned(quarters));
        Self { holes, drills, is_for_pin: self.is_for_pin.clone(), pads }
    }
}

impl Rectangles {
    fn new(all: impl Iterator<Item = (Point, Angle, Size)>) -> Self {
        let rectangle = |(number, (middle, angle, size)): (usize, (Point, Angle, Size))| {
            let half = [size.width, size.height].map(|side| side.mm() / 2.0);
            Rectangle { number, middle: middle.mm(), along: angle.direction(), half, is_round: false, around: NOTHING }
        };
        Self::sorted(all.enumerate().map(rectangle).collect())
    }

    /// Those that are as wide as high become discs.
    fn round(mut self) -> Self {
        self.all.iter_mut().for_each(|one| one.is_round = one.half[0] == one.half[1]);
        self
    }

    fn sorted(mut all: Vec<Rectangle>) -> Self {
        all.iter_mut().for_each(|one| one.around = one.extent());
        all.sort_by(|one, other| one.middle[0].total_cmp(&other.middle[0]));
        let reach = all.iter().map(|one| one.half[0].hypot(one.half[1])).fold(0.0, f64::max);
        Self { all, reach }
    }

    fn turned(&self, quarters: usize) -> Self {
        let turned = |at: [f64; 2]| quarter_turns(at, quarters);
        let turned = |one: &Rectangle| Rectangle { middle: turned(one.middle), along: turned(one.along), ..*one };
        Self::sorted(self.all.iter().map(turned).collect())
    }

    pub fn len(&self) -> usize {
        self.all.len()
    }

    pub fn is_empty(&self) -> bool {
        self.all.is_empty()
    }

    pub fn iter(&self) -> impl Iterator<Item = &Rectangle> {
        self.all.iter()
    }

    /// Those that share something with it.
    pub fn near(&self, extent: Extent) -> impl Iterator<Item = &Rectangle> {
        let first = self.all.partition_point(|one| one.middle[0] < extent.low[0] - self.reach);
        let near = self.all[first..].iter().take_while(move |one| one.middle[0] <= extent.high[0] + self.reach);
        near.filter(move |one| one.around.shared_area(&extent) > 0.0)
    }

    /// Those with this point on them or at most this far beside them.
    pub fn under(&self, at: [f64; 2], play: f64) -> impl Iterator<Item = &Rectangle> {
        let reach = self.reach + 2.0 * play;
        let first = self.all.partition_point(|one| one.middle[0] < at[0] - reach);
        let near = self.all[first..].iter().take_while(move |one| one.middle[0] <= at[0] + reach);
        near.filter(move |one| one.covers(at, play))
    }
}

impl Rectangle {
    fn extent(&self) -> Extent {
        let ([cos, sin], [width, height]) = (self.along.map(f64::abs), self.half);
        let reach = [width * cos + height * sin, width * sin + height * cos];
        Extent {
            low: [0, 1].map(|axis| self.middle[axis] - reach[axis]),
            high: [0, 1].map(|axis| self.middle[axis] + reach[axis]),
        }
    }

    /// How far a point is beside the middle. At the narrower side it is 1.
    pub fn beside(&self, at: [f64; 2]) -> f64 {
        (at[0] - self.middle[0]).hypot(at[1] - self.middle[1]) / self.half[0].min(self.half[1])
    }

    pub fn covers(&self, [x, y]: [f64; 2], play: f64) -> bool {
        let (x, y, [cos, sin]) = (x - self.middle[0], y - self.middle[1], self.along);
        if self.is_round {
            return x.hypot(y) <= self.half[0] + play;
        }
        (x * cos + y * sin).abs() <= self.half[0] + play && (y * cos - x * sin).abs() <= self.half[1] + play
    }
}
