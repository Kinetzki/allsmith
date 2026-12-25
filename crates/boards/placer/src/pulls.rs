use std::collections::BTreeMap;

use allsmith_electronics_model::{Bounds, Circuit, NetName, Point};
use allsmith_electronics_state::PlacedFootprint;

use crate::{parts::Part, serving::serving};

/// A net pulls everything together that is connected to it.
pub struct Pull {
    /// Of a nanometre of connection.
    pub weight: f64,
    pub members: Vec<Member>,
    /// The pads of each component that stays where it is.
    pub fixed: Vec<Vec<Point>>,
    /// Of what stays.
    span: Span,
}

/// A component that gets a place.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Member {
    pub part: usize,
    /// Which of the part's nets it is.
    pub net: usize,
    /// If only one of the pads on the net counts.
    pub only: Option<usize>,
}

/// A net says less about who belongs together the more components it joins.
const FULL_WEIGHT: usize = 3;
/// Beyond this only the way to the nearest pad counts, not that through all of them.
const LARGE: usize = 8;
/// Beyond this it is a supply that reaches everywhere and says nothing at all.
const LARGEST: usize = 30;

impl Pull {
    pub fn new(weight: f64, members: Vec<Member>, fixed: Vec<Vec<Point>>) -> Self {
        let mut span = Span::default();
        fixed.iter().filter_map(|pads| Bounds::of(pads.iter().copied())).for_each(|pads| span.touch(pads));
        Self { weight, members, fixed, span }
    }

    pub fn is_large(&self) -> bool {
        self.members.len() + self.fixed.len() > LARGE
    }

    /// Ready for the members that move.
    pub fn span(&self) -> Span {
        self.span
    }
}

/// How far a net reaches at least, whatever pads it uses.
#[derive(Debug, Clone, Copy)]
pub struct Span {
    low: Point,
    high: Point,
}

impl Default for Span {
    fn default() -> Self {
        Self { low: Point::nm(i64::MIN / 4, i64::MIN / 4), high: Point::nm(i64::MAX / 4, i64::MAX / 4) }
    }
}

impl Span {
    /// It has to touch this rectangle, too.
    pub fn touch(&mut self, pads: Bounds) {
        self.low = Point::nm(self.low.x.max(pads.min.x), self.low.y.max(pads.min.y));
        self.high = Point::nm(self.high.x.min(pads.max.x), self.high.y.min(pads.max.y));
    }

    pub fn length(&self) -> i64 {
        (self.low.x - self.high.x).max(0) + (self.low.y - self.high.y).max(0)
    }
}

/// `staying` are the components and loose footprints that keep their places. The circuit tells which chip a capacitor
/// belongs to.
pub fn pulls(parts: &[Part], staying: &[&PlacedFootprint], circuit: Option<&Circuit>) -> Vec<Pull> {
    let mut nets: BTreeMap<&NetName, (Vec<Member>, Vec<Vec<Point>>)> = BTreeMap::new();
    for (part, contents) in parts.iter().enumerate() {
        for (net, name) in contents.nets.iter().enumerate() {
            nets.entry(name).or_default().0.push(Member { part, net, only: None });
        }
    }
    for placed in staying {
        for (name, pads) in pads_by_net(placed) {
            if let Some((_, fixed)) = nets.get_mut(name) {
                fixed.push(pads);
            }
        }
    }
    let sizes = nets.iter().map(|(name, (members, fixed))| (*name, members.len() + fixed.len())).collect();
    let mut pulls = serving(parts, staying, circuit, &sizes);
    for (members, mut fixed) in nets.into_values() {
        let size = members.len() + fixed.len();
        if (2..=LARGEST).contains(&size) {
            fixed.sort_unstable();
            let weight = if size <= FULL_WEIGHT { 1.0 } else { FULL_WEIGHT as f64 / size as f64 };
            pulls.push(Pull::new(weight, members, fixed));
        }
    }
    pulls
}

/// Where the pads of a footprint on the board lie.
pub fn pads_by_net(placed: &PlacedFootprint) -> BTreeMap<&NetName, Vec<Point>> {
    let frame = placed.frame();
    let mut pads: BTreeMap<&NetName, Vec<Point>> = BTreeMap::new();
    for (pad, net) in placed.footprint.pads.iter().zip(&placed.nets) {
        if let Some(net) = net {
            pads.entry(net).or_default().push(frame.point(pad.at));
        }
    }
    pads
}
