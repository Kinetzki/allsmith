//! How far each part goes along an axis, so that everything that lies on something ends up clear of it.

use std::mem;

use crate::order::Order;

/// At first everything is as near as possible to the base that orders connect it with. Then each part goes as near as it
/// can to the height of its holder: `holders` has pairs of a part and its holder, those farther in first. The one that
/// `stays` is a base, and all bases are at 0 at first.
pub fn heights(count: usize, stays: usize, bases: &[usize], orders: &[Order], holders: &[(usize, usize)]) -> Vec<f64> {
    let upwards = Neighbours::of(count, orders);
    let downwards = upwards.upside_down();
    let mut heights = vec![None; count];
    bases.iter().for_each(|base| heights[*base] = Some(0.0));
    let mut has_placed = true;
    while has_placed {
        has_placed = upwards.place(&mut heights);
        has_placed |= downwards.place(&mut heights);
    }

    let mut heights: Vec<f64> = heights.into_iter().map(Option::unwrap_or_default).collect();
    let mut has_place = vec![false; count];
    has_place[stays] = true;
    for (part, holder) in holders {
        if !mem::replace(&mut has_place[*part], true) {
            let wish = heights[*holder];
            let neighbours = if wish > heights[*part] { &upwards } else { &downwards };
            neighbours.raise(*part, wish, &has_place, &mut heights);
        }
    }
    heights
}

/// What lies above and below each part, and how far away it has to be. Upside down, all heights change their sign.
struct Neighbours {
    sign: f64,
    above: Vec<Vec<(usize, f64)>>,
    below: Vec<Vec<(usize, f64)>>,
    /// Every part comes after all that lie below it.
    upwards: Vec<usize>,
}

impl Neighbours {
    fn of(count: usize, orders: &[Order]) -> Self {
        let (mut above, mut below) = (vec![Vec::new(); count], vec![Vec::new(); count]);
        for order in orders {
            above[order.low].push((order.high, order.way));
            below[order.high].push((order.low, order.way));
        }
        let mut waits_for: Vec<usize> = below.iter().map(Vec::len).collect();
        let mut upwards: Vec<usize> = (0..count).filter(|part| waits_for[*part] == 0).collect();
        let mut next = 0;
        while let Some(part) = upwards.get(next) {
            next += 1;
            for (higher, _) in &above[*part] {
                waits_for[*higher] -= 1;
                if waits_for[*higher] == 0 {
                    upwards.push(*higher);
                }
            }
        }
        Self { sign: 1.0, above, below, upwards }
    }

    fn upside_down(&self) -> Self {
        Self {
            sign: -self.sign,
            above: self.below.clone(),
            below: self.above.clone(),
            upwards: self.upwards.iter().rev().copied().collect(),
        }
    }

    /// Gives a height to all that lie above a part that has one, and says whether there were any.
    fn place(&self, heights: &mut [Option<f64>]) -> bool {
        let mut has_placed = false;
        for part in &self.upwards {
            if heights[*part].is_none() {
                let clear =
                    self.below[*part].iter().filter_map(|(other, way)| Some(heights[*other]? + self.sign * way));
                heights[*part] = clear.reduce(|a, b| if (b - a) * self.sign > 0.0 { b } else { a });
                has_placed |= heights[*part].is_some();
            }
        }
        has_placed
    }

    /// Moves a part up to a height, as far as those allow that have their place. The others make way for it.
    fn raise(&self, part: usize, to: f64, has_place: &[bool], heights: &mut [f64]) {
        let mut highest = vec![f64::INFINITY; heights.len()];
        for at in self.upwards.iter().rev() {
            let below = |(other, way): &(usize, f64)| {
                (if has_place[*other] { self.sign * heights[*other] } else { highest[*other] }) - way
            };
            highest[*at] = self.above[*at].iter().map(below).fold(f64::INFINITY, f64::min);
        }
        heights[part] = self.sign * (self.sign * to).min(highest[part]).max(self.sign * heights[part]);
        for at in self.upwards.iter().filter(|at| !has_place[**at]) {
            let clear = self.below[*at].iter().map(|(other, way)| self.sign * heights[*other] + way);
            heights[*at] = self.sign * clear.fold(self.sign * heights[*at], f64::max);
        }
    }
}
