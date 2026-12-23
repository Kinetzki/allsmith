use std::{
    collections::{HashMap, hash_map::Entry},
    rc::Rc,
};

use allsmith_kernel_proto::Overlap;
use allsmith_occt_bridge::{BooleanKind, Measures, OcctError, Shape, boolean};

use crate::{
    error::{Attempt, Rejection, Result},
    placed::PlacedPart,
    placement::rows,
    state::PartState,
};

/// Rounding where surfaces touch can leave slivers far thinner than this many millimetres.
const SLIVER_THICKNESS: f64 = 1e-6;

struct Solid {
    shape: Shape,
    measures: Measures,
}

/// Two parts and the placement of the second as seen from the first. It is counted in billionths,
/// so rounding does not make equal ones differ.
type Meeting = (*const PartState, *const PartState, [i64; 12]);

/// The shared volume of every pair of parts. Touching parts share none and are left out.
pub fn overlaps(items: &[PlacedPart]) -> Result<Vec<Overlap>> {
    let solids: Vec<Vec<Solid>> = items.iter().map(solids).collect::<Result<_>>()?;
    // OCCT takes tens of milliseconds to compare two parts, and copies often meet the same way.
    let mut known: HashMap<Meeting, f64> = HashMap::new();
    let mut found = Vec::new();
    for (a, first) in items.iter().enumerate() {
        for (b, second) in items.iter().enumerate().skip(a + 1) {
            if !solids[a].iter().any(|a| solids[b].iter().any(|b| boxes_meet(&a.measures, &b.measures))) {
                continue;
            }
            let volume = match known.entry(meeting(first, second)) {
                Entry::Occupied(known) => *known.get(),
                Entry::Vacant(unknown) => {
                    let volume = shared_volume(&solids[a], &solids[b])
                        .attempt(&format!("{} and {} could not be compared", first.name, second.name))?;
                    *unknown.insert(volume)
                }
            };
            if volume > 0.0 {
                found.push(Overlap { a: a as u32, b: b as u32, volume });
            }
        }
    }
    Ok(found)
}

fn meeting(first: &PlacedPart, second: &PlacedPart) -> Meeting {
    let relative = rows(&(first.placement.inverse() * second.placement));
    let steps = relative.map(|value| (value * 1e9).round() as i64);
    (Rc::as_ptr(&first.state), Rc::as_ptr(&second.state), steps)
}

fn solids(item: &PlacedPart) -> Result<Vec<Solid>> {
    let measured = |shape: Shape| Ok(Solid { measures: shape.measure().map_err(Rejection::from)?, shape });
    item.moved_bodies()?.into_iter().map(measured).collect()
}

fn shared_volume(first: &[Solid], second: &[Solid]) -> std::result::Result<f64, OcctError> {
    let mut total = 0.0;
    for a in first {
        for b in second.iter().filter(|b| boxes_meet(&a.measures, &b.measures)) {
            let Some(shared) = boolean(&a.shape, std::slice::from_ref(&b.shape), BooleanKind::Intersect)? else {
                continue;
            };
            let measures = shared.shape.measure()?;
            if measures.volume > measures.area * SLIVER_THICKNESS {
                total += measures.volume;
            }
        }
    }
    Ok(total)
}

fn boxes_meet(a: &Measures, b: &Measures) -> bool {
    (0..3).all(|i| a.bounds_min[i] < b.bounds_max[i] && b.bounds_min[i] < a.bounds_max[i])
}
