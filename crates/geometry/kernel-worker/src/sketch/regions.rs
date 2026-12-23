use allsmith_doc_model::EntityId;
use allsmith_occt_bridge::{Loop, Region};

use super::{chains::Chain, inside};

/// Regions for the kernel, and the sketch entity behind each segment, counted through all of
/// them in order.
#[derive(Debug, Clone, PartialEq)]
pub struct ProfileOutline {
    pub regions: Vec<Region>,
    pub entities: Vec<EntityId>,
}

/// Sorts closed loops into outlines and their holes. A loop inside a hole is an outline again.
pub fn nest(loops: Vec<Chain>) -> ProfileOutline {
    let holds =
        |outer: usize, inner: usize| outer != inner && inside::contains(segments(&loops[outer]), loops[inner].start());
    let around: Vec<Vec<usize>> =
        (0..loops.len()).map(|inner| (0..loops.len()).filter(|outer| holds(*outer, inner)).collect()).collect();
    let is_outline = |index: usize| around[index].len().is_multiple_of(2);
    // The loop directly around a hole is the one with one loop fewer around it.
    let is_hole_of = |hole: usize, outline: usize| {
        around[hole].contains(&outline) && around[hole].len() == around[outline].len() + 1
    };

    let mut made = ProfileOutline { regions: Vec::new(), entities: Vec::new() };
    for outline in (0..loops.len()).filter(|index| is_outline(*index)) {
        let mut region = vec![oriented(&loops[outline], true)];
        region.extend((0..loops.len()).filter(|i| is_hole_of(*i, outline)).map(|i| oriented(&loops[i], false)));
        made.entities.extend(region.iter().flat_map(|chain| &chain.curves).map(|curve| curve.entity));
        let loops = region.iter().map(|chain| Loop { segments: segments(chain).copied().collect() });
        made.regions.push(Region { loops: loops.collect() });
    }
    made
}

fn oriented(chain: &Chain, counter_clockwise: bool) -> Chain {
    let is_counter_clockwise = inside::signed_area(segments(chain)) > 0.0;
    if is_counter_clockwise == counter_clockwise { chain.clone() } else { chain.reversed() }
}

fn segments(chain: &Chain) -> impl Iterator<Item = &allsmith_occt_bridge::Segment> {
    chain.curves.iter().map(|curve| &curve.segment)
}
