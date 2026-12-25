//! Finds out which patches may overlap, so that only those are cut.

use std::collections::BTreeMap;

use allsmith_electronics_model::Bounds;

/// Comparisons after which everything counts as one group. A board with 5,000 openings takes less than a million.
const MOST_COMPARISONS: usize = 100_000_000;

/// The indices of boxes that overlap each other, directly or through further ones.
pub fn overlapping(boxes: &[Bounds]) -> Vec<Vec<usize>> {
    let mut from_left: Vec<usize> = (0..boxes.len()).collect();
    from_left.sort_by_key(|index| boxes[*index].min.x);
    let mut leaders: Vec<usize> = (0..boxes.len()).collect();
    let mut reached: Vec<usize> = Vec::new();
    let mut comparisons = 0;
    for index in from_left {
        comparisons += reached.len();
        if comparisons > MOST_COMPARISONS {
            return vec![(0..boxes.len()).collect()];
        }
        reached.retain(|other| boxes[*other].max.x > boxes[index].min.x);
        for other in &reached {
            if boxes[*other].overlaps(&boxes[index]) {
                let (a, b) = (leader(&mut leaders, *other), leader(&mut leaders, index));
                leaders[a.max(b)] = a.min(b);
            }
        }
        reached.push(index);
    }
    let mut groups: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
    for index in 0..boxes.len() {
        groups.entry(leader(&mut leaders, index)).or_default().push(index);
    }
    groups.into_values().collect()
}

/// The first box of the group, to which all others lead.
fn leader(leaders: &mut [usize], mut index: usize) -> usize {
    while leaders[index] != index {
        leaders[index] = leaders[leaders[index]];
        index = leaders[index];
    }
    index
}
