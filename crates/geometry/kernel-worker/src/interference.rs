use std::{
    collections::{HashMap, hash_map::Entry},
    rc::Rc,
    time::{Duration, Instant},
};

use allsmith_kernel_proto::{KernelResponse, Overlap};
use allsmith_occt_bridge::{BodyPair, BooleanKind, OcctError, boolean, transformed};
use glam::{DAffine3, DQuat, DVec3};

use crate::{
    error::{Rejection, Result, rejected},
    look::shared_width,
    placed::PlacedPart,
    placement::rows,
    state::PartState,
};

#[cfg(test)]
mod tests;

/// An answer that took longer than this ends at the next pair, so that other requests get a turn.
pub const PATIENCE: Duration = Duration::from_secs(2);

/// Rounding where surfaces touch can leave slivers far thinner than this many millimetres.
const SLIVER_THICKNESS: f64 = 1e-6;

/// The volume that parts of different groups share, from the pair with the number `from` on.
/// Touching parts share none and are left out.
pub fn overlaps(items: &[PlacedPart], groups: &[u32], from: u64, patience: Duration) -> Result<KernelResponse> {
    if groups.len() != items.len() {
        return Err(rejected("every item needs a group"));
    }
    let start = Instant::now();
    let (mut found, mut known) = (Vec::new(), HashMap::new());
    for (number, (a, b)) in (0..).zip(pairs(items.len())).skip(from as usize) {
        if number > from && start.elapsed() >= patience {
            return Ok(KernelResponse::Overlaps { found, next: Some(number) });
        }
        if groups[a] == groups[b] {
            continue;
        }
        let (first, second) = (&items[a], &items[b]);
        let volume = volume(first, second, &mut known)
            .map_err(|error| rejected(format!("{} and {} could not be compared: {error}", first.name, second.name)))?;
        if volume > 0.0 {
            found.push(Overlap { a: a as u32, b: b as u32, volume });
        }
    }
    Ok(KernelResponse::Overlaps { found, next: None })
}

/// 0 and 1, 0 and 2, up to the last two.
fn pairs(count: usize) -> impl Iterator<Item = (usize, usize)> {
    (0..count).flat_map(move |a| (a + 1..count).map(move |b| (a, b)))
}

/// OCCT takes tens of milliseconds to compare two parts, and copies often meet the same way, so
/// `known` remembers what came out.
fn volume(first: &PlacedPart, second: &PlacedPart, known: &mut HashMap<Meeting, f64>) -> Result<f64> {
    let meeting = Meeting::of(first, second);
    let (first, second, placement) = (&first.state, &second.state, meeting.placement());
    if !first.look()?.is_near(&*second.look()?, &placement) {
        return Ok(0.0);
    }
    Ok(match known.entry(meeting) {
        Entry::Occupied(known) => *known.get(),
        Entry::Vacant(unknown) => {
            let near = near_bodies(first, second, &placement)?;
            *unknown.insert(shared_volume(first, second, &placement, &near).map_err(Rejection::from)?)
        }
    })
}

/// Two parts and the placement of the second as seen from the first, in steps so small that they
/// do not matter. Rounding makes equal placements differ by less.
#[derive(PartialEq, Eq, Hash)]
struct Meeting {
    parts: [*const PartState; 2],
    rotation: [i64; 4],
    translation: [i64; 3],
}

impl Meeting {
    const TURN_STEPS: f64 = 1e12;
    const STEPS_PER_MM: f64 = 1e9;

    fn of(first: &PlacedPart, second: &PlacedPart) -> Self {
        let relative = first.placement.inverse() * second.placement;
        let steps = |value: f64, steps: f64| (value * steps).round() as i64;
        Self {
            parts: [first, second].map(|part| Rc::as_ptr(&part.state)),
            rotation: DQuat::from_mat3(&relative.matrix3).to_array().map(|part| steps(part, Self::TURN_STEPS)),
            translation: relative.translation.to_array().map(|part| steps(part, Self::STEPS_PER_MM)),
        }
    }

    /// Made from the steps alone, so that it does not matter which of several equal meetings is
    /// compared, or in which portion.
    fn placement(&self) -> DAffine3 {
        let rotation = DQuat::from_array(self.rotation.map(|steps| steps as f64 / Self::TURN_STEPS));
        let translation = DVec3::from_array(self.translation.map(|steps| steps as f64 / Self::STEPS_PER_MM));
        DAffine3::from_rotation_translation(rotation.normalize(), translation)
    }
}

/// The bodies of two parts that have to be compared exactly.
fn near_bodies(first: &PartState, second: &PartState, placement: &DAffine3) -> Result<Vec<BodyPair>> {
    let mut near = first.look()?.near_bodies(&*second.look()?, placement).map_err(Rejection::from)?;
    // Describing a component with thousands of faces takes half a second.
    if near.is_empty() {
        return Ok(near);
    }
    let (first, second) = (first.topology()?, second.topology()?);
    // Parts that stand on each other are near as well. What fits between two planes less than
    // `SLIVER_THICKNESS` apart is a sliver, so they need no closer look.
    near.retain(|pair| {
        let (a, b) = (&first.bodies[pair.first as usize], &second.bodies[pair.second as usize]);
        shared_width([a.bounds_min, a.bounds_max], [b.bounds_min, b.bounds_max], placement) > SLIVER_THICKNESS
    });
    Ok(near)
}

fn shared_volume(
    first: &PartState,
    second: &PartState,
    placement: &DAffine3,
    pairs: &[BodyPair],
) -> std::result::Result<f64, OcctError> {
    let matrix = rows(placement);
    let mut total = 0.0;
    for pair in pairs {
        let (a, b) = (&first.bodies[pair.first as usize].solid, &second.bodies[pair.second as usize].solid);
        let moved = transformed(&b.shape, &matrix)?.shape;
        let Some(shared) = boolean(&a.shape, &[moved], BooleanKind::Intersect)? else { continue };
        let measures = shared.shape.measure()?;
        if measures.volume > measures.area * SLIVER_THICKNESS {
            total += measures.volume;
        }
    }
    Ok(total)
}
