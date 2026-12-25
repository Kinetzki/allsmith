//! How much air there is room for.

use allsmith_electronics_model::Side;

use crate::{ground::Ground, parts::Part, strips::surface};

/// How many times the least air components can keep, from wide to narrow.
pub const STEPS: [f64; 8] = [3.0, 2.5, 2.0, 1.5, 1.0, 0.5, 0.25, 0.1];
/// More than the least air is taken only if the components then cover no more than this share of the free board.
const RELAXED: f64 = 0.55;
/// The least air is kept up to here. Beyond, hardly anything fits between the others.
const CROWDED: f64 = 0.8;
/// How much of a component at the edge lies on the board. Plugs and their courtyards hang over it.
const AT_THE_EDGE: f64 = 0.7;

/// The first of the steps that leaves enough of the board free.
pub fn first_step(ground: &Ground, parts: &[Part]) -> usize {
    let free = ground.free();
    let is_enough = |step: &f64| {
        let limit = if *step > 1.0 { RELAXED } else { CROWDED };
        let used =
            [Side::Front, Side::Back].map(|side| covered(parts.iter().filter(|part| part.placed.side == side), *step));
        used.iter().zip(free).all(|(used, free)| *used <= limit * free)
    };
    STEPS.iter().position(is_enough).unwrap_or(STEPS.len() - 1)
}

/// By these parts with so many times their air, in square millimetres.
pub fn covered<'a>(parts: impl Iterator<Item = &'a Part>, step: f64) -> f64 {
    let surfaces = parts.map(|part| {
        let whole = surface(part.poses[0].bounds.grown(scaled(part.air, step)));
        if part.front.is_some() { AT_THE_EDGE * whole } else { whole }
    });
    surfaces.sum()
}

pub fn scaled(air: i64, step: f64) -> i64 {
    (air as f64 * step).round() as i64
}
