//! Draws patches with a pen.

mod cut;
mod groups;
mod region;
mod ring;
#[cfg(test)]
mod tests;

use std::{fmt::Display, slice};

use allsmith_electronics_model::{Bounds, Length, Patch, Point};
use allsmith_flat_scene::Pen;

pub use region::cover_region;
pub use ring::outlines;

/// Draws patches one over the other. Where they overlap does not show as long as the colour is opaque.
pub fn cover(pen: &mut Pen, patches: &[Patch]) {
    for patch in patches {
        if draw_stroke(pen, patch) {
            continue;
        }
        fill(pen, slice::from_ref(&patch.core), |_, _| {});
        if patch.radius > 0 {
            trace(pen, &patch.core, width(patch));
        }
    }
}

/// What is drawn from now on belongs to this item, or to none.
pub fn hand_to<'a>(pen: &'a mut Pen, item: Option<&impl Display>) -> &'a mut Pen {
    match item {
        Some(item) => pen.item(item),
        None => pen.no_item(),
    }
}

/// Draws patches without covering any place twice, for translucent colours. What several of them share goes to the
/// first.
pub fn cover_once(pen: &mut Pen, parts: &[(Option<impl Display>, Vec<Patch>)]) {
    let mut surfaces = Vec::new();
    for (item, patches) in parts {
        for patch in patches {
            let is_thin = patch.radius <= 0 && patch.core.len() <= 2;
            if is_thin {
                draw_stroke(hand_to(pen, item.as_ref()), patch);
            } else if let Some(bounds) = patch.bounds() {
                surfaces.push((item.as_ref(), patch, bounds));
            }
        }
    }
    let boxes: Vec<Bounds> = surfaces.iter().map(|(_, _, bounds)| *bounds).collect();
    for group in groups::overlapping(&boxes) {
        if let [alone] = group.as_slice() {
            let (item, patch, _) = surfaces[*alone];
            if draw_stroke(hand_to(pen, item), patch) {
                continue;
            }
        }
        let around = |index: usize| ring::around(surfaces[index].1).into_iter().map(move |ring| (index, ring));
        let (owners, rings): (Vec<usize>, Vec<Vec<Point>>) = group.into_iter().flat_map(around).unzip();
        fill(pen, &rings, |pen, ring| {
            hand_to(pen, surfaces[owners[ring]].0);
        });
    }
}

fn width(patch: &Patch) -> f64 {
    Length::from_nm(2 * patch.radius.max(0)).mm()
}

/// Draws a dot or a line. False when the patch has more corners than that.
fn draw_stroke(pen: &mut Pen, patch: &Patch) -> bool {
    let (from, to) = match patch.core.as_slice() {
        [] => return true,
        [middle] => (middle, middle),
        [from, to] => (from, to),
        _ => return false,
    };
    pen.stroke(from.mm(), to.mm(), width(patch));
    true
}

/// Draws along the edge of a ring.
fn trace(pen: &mut Pen, ring: &[Point], width: f64) {
    for (index, from) in ring.iter().enumerate() {
        let to = ring[(index + 1) % ring.len()];
        pen.stroke(from.mm(), to.mm(), width);
    }
}

/// Fills rings without covering any place twice. `choose` hands the pen to whom a ring belongs. Rings that are too
/// tangled to be filled are drawn as thin lines, so that they do not vanish.
fn fill(pen: &mut Pen, rings: &[Vec<Point>], choose: impl Fn(&mut Pen, usize)) {
    if let [ring] = rings
        && let Some(corners) = ring::convex(ring)
    {
        choose(pen, 0);
        fan(pen, &corners);
        return;
    }
    match cut::slices(rings) {
        Some(slices) => {
            for slice in slices {
                choose(pen, slice.ring);
                pen.surface(&slice.corners, slice.triangles());
            }
        }
        None => {
            for (index, ring) in rings.iter().enumerate() {
                choose(pen, index);
                trace(pen, ring, 0.0);
            }
        }
    }
}

fn fan(pen: &mut Pen, corners: &[Point]) {
    if corners.len() > 2 {
        let corners: Vec<[f64; 2]> = corners.iter().map(|corner| corner.mm()).collect();
        pen.surface(&corners, (2..corners.len() as u32).map(|index| [0, index - 1, index]));
    }
}
