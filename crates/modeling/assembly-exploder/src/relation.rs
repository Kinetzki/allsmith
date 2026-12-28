//! How two parts lie to each other, seen along parallel lines.

use glam::DVec3;

use crate::{
    lines::Crossings,
    scale::Scale,
    seen::{Relief, Seen},
    walls::walls_around,
};

/// What a line sees beside itself. Without that, a screw stays in its hole, which is wider than its shaft.
const LINES_BESIDE: usize = 4;
/// On fewer lines than these, two parts only touch.
const LEAST_LINES: usize = 3;
/// One part is caught in the other when on more than this share of the common lines neither lies above the other.
const CAUGHT: f64 = 0.5;
/// From this share of common lines on, or of lines close to each other, two parts that share room have to do with each
/// other.
const COVERED: f64 = 0.1;
const NEAR: f64 = 0.25;

/// How one part lies to another one.
#[derive(Clone, Copy)]
pub struct Relation {
    /// Shares of the common lines on which all of the one lies above or below all of the other.
    pub above: f64,
    pub below: f64,
    /// Share of the smaller one's lines that meet both parts.
    pub covered: f64,
    /// The same, with those that have the other part close beside them.
    pub near: f64,
    /// How far the one goes until it is clear of the other.
    pub up: f64,
    pub down: f64,
}

impl Relation {
    /// `None` when nothing of the one is above, below or in the other.
    pub fn between(part: &Seen, other: &Seen, scale: Scale) -> Option<Self> {
        if part.bounds.shared(&other.bounds).truncate().min_element() <= scale.finest() {
            return None;
        }
        if part.bounds.outline() <= other.bounds.outline() {
            return Self::of_smaller(part, other, scale);
        }
        let Self { above, below, covered, near, up, down } = Self::of_smaller(other, part, scale)?;
        Some(Self { above: below, below: above, covered, near, up: down, down: up })
    }

    fn of_smaller(part: &Seen, other: &Seen, scale: Scale) -> Option<Self> {
        let Relief { raster, crossings: own } = part.fine(scale);
        let others = Crossings::of(other, DVec3::ZERO, raster);
        let around = others.widened(raster, LINES_BESIDE);
        let (mut lines, mut near, mut common, mut above, mut below) = (0, 0, 0, 0, 0);
        let (mut up, mut down) = (f64::NEG_INFINITY, f64::NEG_INFINITY);
        for line in raster.lines().filter(|line| own.is_met(*line)) {
            lines += 1;
            if !around.is_met(line) {
                continue;
            }
            near += 1;
            up = up.max(overlap(around.high[line], own.low[line]));
            down = down.max(overlap(own.high[line], around.low[line]));
            if others.is_met(line) {
                common += 1;
                let is_above = overlap(others.high[line], own.low[line]) <= scale.tolerance();
                let is_below = overlap(own.high[line], others.low[line]) <= scale.tolerance();
                // Of two thin sheets each one seems to lie on the other.
                let higher =
                    f64::from(own.low[line] - others.low[line]) + f64::from(own.high[line] - others.high[line]);
                above += usize::from(is_above && (!is_below || higher > 0.0));
                below += usize::from(is_below && (!is_above || higher < 0.0));
            }
        }
        if near == 0 {
            return None;
        }
        if let Some(walls) = walls_around(&part.bounds, other, scale) {
            up = up.max(walls.high - part.bounds.low.z);
            down = down.max(part.bounds.high.z - walls.low);
        }
        if let Some(walls) = walls_around(&other.bounds, part, scale) {
            up = up.max(other.bounds.high.z - walls.low);
            down = down.max(walls.high - other.bounds.low.z);
        }
        let share = |of: usize, all: usize| if common < LEAST_LINES { 0.0 } else { of as f64 / all as f64 };
        Some(Self {
            above: share(above, common),
            below: share(below, common),
            covered: share(common, lines),
            near: near as f64 / lines as f64,
            up,
            down,
        })
    }

    pub fn is_caught(&self) -> bool {
        self.covered > 0.0 && 1.0 - self.above - self.below > CAUGHT
    }

    /// Whether one of the two lies on the other.
    pub fn is_clear(&self) -> bool {
        self.above != self.below && !self.is_caught()
    }

    /// Whether two that share room have to do with each other, although none lies on the other.
    pub fn is_close(&self) -> bool {
        self.covered > COVERED || self.near > NEAR
    }

    /// How far the one goes on this side until it is clear of the other. `None` when it lies neither on nor in it.
    pub fn until_clear(&self, is_up: bool) -> Option<f64> {
        let lies_on = if is_up { self.above > self.below } else { self.below > self.above };
        let has_to_leave = if self.is_clear() { lies_on } else { self.is_close() };
        has_to_leave.then_some(if is_up { self.up } else { self.down })
    }
}

/// Whether two parts lie in each other when the other one has gone `by`, seen from the first one. When fewer lines meet
/// both than `LEAST_LINES`, they only touch.
pub fn lie_in_each_other(part: &Seen, other: &Seen, by: DVec3, scale: Scale) -> bool {
    if part.bounds.outline() > other.bounds.outline() {
        return lie_in_each_other(other, part, -by, scale);
    }
    let Relief { raster, crossings: own } = part.fine(scale);
    let others = Crossings::of(other, by, raster);
    let common = raster.lines().filter(|line| own.is_met(*line) && others.is_met(*line));
    let shared =
        common.map(|line| overlap(own.high[line], others.low[line]).min(overlap(others.high[line], own.low[line])));
    let shared: Vec<f64> = shared.collect();
    shared.len() >= LEAST_LINES && shared.iter().any(|shared| *shared > scale.tolerance())
}

/// How far the lower one of two parts reaches into the higher one on a line.
fn overlap(high_of_lower: f32, low_of_higher: f32) -> f64 {
    f64::from(high_of_lower) - f64::from(low_of_higher)
}
