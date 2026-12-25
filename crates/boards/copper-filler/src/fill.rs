use std::{cmp::Reverse, collections::BTreeMap, panic::resume_unwind, sync::Arc, thread};

use allsmith_electronics_model::{AreaId, CopperLayer, Layer};
use allsmith_electronics_state::FilledArea;

use crate::{
    Ground,
    carve::carve,
    islands::without_islands,
    job::{CopperArea, Keepout, copper_areas, keepouts},
};

/// As in KiCad.
const MOST_ROUNDS: usize = 8;

type Known = BTreeMap<(AreaId, CopperLayer), Arc<FilledArea>>;

/// The copper of every area, in the order of the board and from its front to its back. What is `known` from before is
/// used again where nothing it depends on has changed. `None` as soon as the result is no longer wanted.
pub fn fill(
    ground: &Ground,
    known: &[Arc<FilledArea>],
    is_wanted: &(dyn Fn() -> bool + Sync),
) -> Option<Vec<Arc<FilledArea>>> {
    let (areas, keepouts) = (copper_areas(ground), keepouts(ground));
    let round = |known: &[Arc<FilledArea>]| all_layers(&areas, &keepouts, ground, known, is_wanted);
    let mut filled = round(known)?;
    for _ in 0..MOST_ROUNDS {
        let sorted = without_islands(ground.board, ground.copper, &filled);
        let is_changed = |(before, after): (&Arc<FilledArea>, &Arc<FilledArea>)| !Arc::ptr_eq(before, after);
        // An area that shares its layer can leave room to another one, or take it.
        let is_shared = |(before, _): &(&Arc<FilledArea>, _)| {
            filled.iter().any(|other| other.layer == before.layer && other.area != before.area)
        };
        if !filled.iter().zip(&sorted).filter(is_shared).any(is_changed) {
            return Some(sorted);
        }
        filled = round(&sorted)?;
    }
    // Here some copper that nothing connects may be left, but every distance is kept.
    Some(filled)
}

fn all_layers(
    areas: &[CopperArea],
    keepouts: &[Keepout],
    ground: &Ground,
    known: &[Arc<FilledArea>],
    is_wanted: &(dyn Fn() -> bool + Sync),
) -> Option<Vec<Arc<FilledArea>>> {
    let known = known.iter().map(|filled| ((filled.area, filled.layer), Arc::clone(filled))).collect();
    let layers = CopperLayer::stack(ground.board.copper_layers);
    let mut filled = thread::scope(|scope| {
        let known = &known;
        let start = |layer| scope.spawn(move || one_layer(layer, areas, keepouts, ground, known, is_wanted));
        let threads: Vec<_> = layers.map(start).collect();
        let results = threads.into_iter().map(|thread| thread.join().unwrap_or_else(|panic| resume_unwind(panic)));
        results.collect::<Option<Vec<_>>>()
    })?
    .concat();
    let places: BTreeMap<_, _> = areas.iter().zip(0..).map(|(area, place)| (area.area.id, place)).collect();
    filled.sort_by_key(|filled: &Arc<FilledArea>| (places.get(&filled.area).copied(), filled.layer));
    Some(filled)
}

/// From the highest area to the lowest, because each has to keep away from the copper of those before it.
fn one_layer(
    layer: CopperLayer,
    areas: &[CopperArea],
    keepouts: &[Keepout],
    ground: &Ground,
    known: &Known,
    is_wanted: &(dyn Fn() -> bool + Sync),
) -> Option<Vec<Arc<FilledArea>>> {
    let mut on_layer: Vec<_> = areas.iter().filter(|area| area.area.layers.contains(Layer::Copper(layer))).collect();
    on_layer.sort_unstable_by_key(|area| Reverse((area.priority, area.area.id)));
    let mut filled: Vec<(&CopperArea, Arc<FilledArea>)> = Vec::new();
    for area in on_layer {
        if !is_wanted() {
            return None;
        }
        let job = area.job(layer, ground, keepouts, &filled);
        let mark = job.mark();
        let before = known.get(&(area.area.id, layer)).filter(|before| before.mark == mark);
        let result = match before {
            Some(before) if before.net.as_ref() == area.net => Arc::clone(before),
            Some(before) => Arc::new(FilledArea { net: area.net.cloned(), ..FilledArea::clone(before) }),
            None => Arc::new(FilledArea {
                area: area.area.id,
                layer,
                net: area.net.cloned(),
                pieces: carve(&job),
                islands: Vec::new(),
                mark,
            }),
        };
        filled.push((area, result));
    }
    Some(filled.into_iter().map(|(_, filled)| filled).collect())
}
