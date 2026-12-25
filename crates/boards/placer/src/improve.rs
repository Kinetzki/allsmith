//! Moves, turns and swaps parts as long as that shortens connections or lines the parts up.

use std::collections::BTreeMap;

use allsmith_electronics_model::{Bounds, Point};

use crate::{
    arrange::MOST_LOOKS,
    free::away,
    layout::{Layout, Place},
    settle::Aim,
};

/// Every part is looked at so often at most.
const PASSES: usize = 6;
/// Changes that gain less than a micrometre are not worth it, and could go on for ever.
const LEAST_GAIN: f64 = 1_000.0;
/// Among parts of one kind so many swaps are tried in each pass.
const MOST_SWAPS: usize = 100_000;
/// Parts that are further apart than this do not look lined up.
const REACH: i64 = 5_000_000;
/// Two parts whose distance is not larger than this lie side by side. The grid may keep them so far apart.
const TOUCHING: i64 = 100_000;
/// Lines that are this near look like one.
const IN_LINE: i64 = 50_000;

/// A settled part on the same side.
pub struct Neighbour {
    area: Bounds,
    kind: usize,
    turn: usize,
    width: i64,
}

impl Layout {
    pub fn improve(&mut self) {
        let is_loose = |part: &usize| self.is_settled[*part] && !self.parts[*part].is_mounting_hole();
        let mut order: Vec<usize> = (0..self.parts.len()).filter(is_loose).collect();
        order.sort_by(|a, b| self.parts[*a].surface().total_cmp(&self.parts[*b].surface()));
        let mut kinds: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
        for part in 0..self.parts.len() {
            if self.is_settled[part] {
                kinds.entry(self.parts[part].kind).or_default().push(part);
            }
        }
        // Only what has moved, and what it pulls on, is worth another look.
        let mut is_stirred = vec![true; self.parts.len()];
        for _ in 0..PASSES.min(MOST_LOOKS / self.parts.len()) {
            let mut moved = Vec::new();
            for &part in order.iter().filter(|part| is_stirred[**part]) {
                if self.move_to_better_place(part) {
                    moved.push(part);
                }
            }
            for alike in kinds.values() {
                self.swap_alike(alike, &mut moved);
            }
            if moved.is_empty() {
                return;
            }
            is_stirred.fill(false);
            for part in moved {
                is_stirred[part] = true;
                for pull in self.pulls_of[part].iter().map(|pull| &self.pulls[*pull]).filter(|pull| !pull.is_large()) {
                    pull.members.iter().for_each(|member| is_stirred[member.part] = true);
                }
            }
        }
    }

    fn move_to_better_place(&mut self, part: usize) -> bool {
        let now = self.places[part];
        let neighbours = self.neighbours(part, self.area(part, now));
        let cost = self.cost(part, now, &neighbours);
        let better = self.best_place(part, Aim::Shorten).filter(|(other, _)| *other < cost - LEAST_GAIN);
        if let Some((_, place)) = better {
            self.places[part] = place;
        }
        better.is_some()
    }

    fn swap_alike(&mut self, alike: &[usize], moved: &mut Vec<usize>) {
        for (index, &one) in alike.iter().enumerate() {
            for &other in alike[index + 1..].iter().take(MOST_SWAPS / alike.len()) {
                let before = self.wires_of(one, other);
                self.places.swap(one, other);
                let is_clear = [one, other].iter().all(|part| self.is_clear_of_copper(*part, self.places[*part]));
                if is_clear && self.wires_of(one, other) < before - LEAST_GAIN {
                    moved.extend([one, other]);
                } else {
                    self.places.swap(one, other);
                }
            }
        }
    }

    fn wires_of(&self, one: usize, other: usize) -> f64 {
        self.wires(one, self.places[one]) + self.wires(other, self.places[other])
    }

    /// Where the connections pull the part in this angle, each to the nearest pad: the middle between all of them.
    pub fn wish(&self, part: usize, turn: usize) -> Point {
        let now = self.places[part].at;
        let (mut across, mut up) = (Vec::new(), Vec::new());
        for pull in self.pulls_of[part].iter().map(|pull| &self.pulls[*pull]) {
            let Some(own) = pull.members.iter().find(|member| member.part == part) else { continue };
            let pad = self.parts[part].poses[turn].spots[own.net][0];
            let others = pull.members.iter().filter(|member| member.part != part);
            let moving = others.flat_map(|member| {
                let (at, pads) = self.pads(*member, part, self.places[part]);
                pads.iter().map(move |pad| at + *pad)
            });
            let wishes = moving.chain(pull.fixed.iter().flatten().copied()).map(|other| other - pad);
            if let Some(nearest) = wishes.min_by_key(|wish| (away(*wish, now), *wish)) {
                across.push((nearest.x, pull.weight));
                up.push((nearest.y, pull.weight));
            }
        }
        Point::nm(middle(across).unwrap_or(now.x), middle(up).unwrap_or(now.y))
    }

    /// Those that reach near a window.
    pub fn neighbours(&self, part: usize, window: Bounds) -> Vec<Neighbour> {
        let window = window.grown(REACH);
        let side = self.parts[part].placed.side;
        let others = (0..self.parts.len()).filter(|other| *other != part && self.is_settled[*other]);
        let others = others.filter(|other| self.parts[*other].placed.side == side);
        let near = others.map(|other| (other, self.area(other, self.places[other])));
        near.filter(|(_, area)| area.overlaps(&window))
            .map(|(other, area)| Neighbour {
                area,
                kind: self.parts[other].kind,
                turn: self.places[other].turn,
                width: self.parts[other].width(),
            })
            .collect()
    }

    /// What it is worth to lie in line with neighbours, in nanometres of connection. The best one beside the part and
    /// the best one above or below it count.
    pub fn tidiness(&self, part: usize, place: Place, neighbours: &[Neighbour]) -> f64 {
        let own = self.area(part, place);
        let (kind, width) = (self.parts[part].kind, self.parts[part].width());
        let (mut beside, mut above) = (0.0_f64, 0.0_f64);
        for other in neighbours {
            let apart = |low: i64, high: i64, other_low: i64, other_high: i64| (low - other_high).max(other_low - high);
            let x = apart(own.min.x, own.max.x, other.area.min.x, other.area.max.x);
            let y = apart(own.min.y, own.max.y, other.area.min.y, other.area.max.y);
            if x.max(y) > REACH || (x >= 0) == (y >= 0) {
                continue;
            }
            let is_beside = x >= 0;
            let is_in_line = if is_beside {
                is_in_line([own.min.y, own.max.y], [other.area.min.y, other.area.max.y])
            } else {
                is_in_line([own.min.x, own.max.x], [other.area.min.x, other.area.max.x])
            };
            if !is_in_line {
                continue;
            }
            let gap = x.max(y);
            let nearness = if gap <= TOUCHING { 1.0 } else { 0.6 * (1.0 - gap as f64 / REACH as f64) };
            let is_alike = other.kind == kind && (other.turn + place.turn).is_multiple_of(2);
            let worth = nearness * if is_alike { 1.0 } else { 0.5 } * width.min(other.width) as f64;
            let best = if is_beside { &mut beside } else { &mut above };
            *best = best.max(worth);
        }
        beside + above
    }
}

/// By their middles, or by one of their sides.
fn is_in_line([low, high]: [i64; 2], [other_low, other_high]: [i64; 2]) -> bool {
    let is_near = |a: i64, b: i64| (a - b).abs() <= IN_LINE;
    is_near((low + high) / 2, (other_low + other_high) / 2) || is_near(low, other_low) || is_near(high, other_high)
}

/// The value with as much weight below it as above.
fn middle(mut values: Vec<(i64, f64)>) -> Option<i64> {
    values.sort_unstable_by(|(a, one), (b, two)| a.cmp(b).then(one.total_cmp(two)));
    let mut left = values.iter().map(|(_, weight)| weight).sum::<f64>() / 2.0;
    let found = values.iter().find(|(_, weight)| {
        left -= weight;
        left <= 0.0
    });
    found.or(values.last()).map(|(value, _)| *value)
}
