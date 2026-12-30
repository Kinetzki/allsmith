//! Looks for components that are wired like the chosen ones. Names do not count (D159).

use std::{cmp::Reverse, collections::HashSet};

use super::{
    attempt::{Attempt, Furthest},
    difference::Difference,
    pattern::{Group, Pattern},
};
use crate::{Remark, ToolError};

/// So often the search tries a component in the place of a chosen one before it gives a group up. Where much is wired
/// alike there can be more ways than anybody waits for.
const MOST_STEPS: usize = 10_000;
const MOST_STEPS_IN_ALL: usize = 100_000;
/// Nobody reads about more groups that are not alike.
const MOST_UNLIKE: usize = 10;

pub struct Found<'a> {
    pub groups: Vec<Group<'a>>,
    /// By the component where a group like the chosen one was looked for in vain.
    pub unlike: Vec<(usize, Remark)>,
}

/// All groups that are wired like the chosen components, none of which share a component.
pub fn find<'a>(pattern: &Pattern<'a>, is_wanted: &(dyn Fn() -> bool + Sync)) -> Result<Found<'a>, ToolError> {
    let Pattern { wiring, chosen, main, .. } = pattern;
    let all = 0..wiring.parts.len();
    let mut is_free: Vec<_> = all.clone().map(|part| wiring.is_component(part) && !pattern.is_chosen(part)).collect();
    let like = |part: usize| all.clone().filter(move |other| wiring.kinds[*other] == wiring.kinds[part]);
    let choices = |part: &usize| like(*part).filter(|other| is_free[*other]).count();
    let alone = chosen.iter().filter(|part| choices(part) == 0).take(MOST_UNLIKE);
    let alone: Vec<_> = alone.map(|part| (*part, Difference::Alone.remark(pattern, [*part; 2]))).collect();
    if !alone.is_empty() {
        return Ok(Found { groups: Vec::new(), unlike: alone });
    }

    // Where only a few come into question, most of the others are ruled out at once.
    let rarest = |part: &&usize| (choices(part), Reverse(wiring.parts[**part].footprint.pads.len()));
    let first = *chosen.iter().min_by_key(rarest).expect("at least one is chosen");
    let (mut groups, mut failed, mut steps) = (Vec::<Group>::new(), Vec::new(), MOST_STEPS_IN_ALL);
    // People go by the main component, so what counts in the end is where it has no group.
    for start in [Some(first).filter(|first| first != main), Some(*main)].into_iter().flatten() {
        failed.clear();
        for other in like(start) {
            if !is_free[other] {
                continue;
            }
            let mut attempt = Attempt::new(pattern, is_free.clone(), steps.min(MOST_STEPS), is_wanted);
            let group = attempt.group_of(start, other);
            steps -= steps.min(MOST_STEPS) - attempt.steps;
            if !is_wanted() {
                return Err(ToolError::NotWanted);
            }
            match group {
                Some(group) => {
                    group.partners.iter().for_each(|part| is_free[*part] = false);
                    groups.push(group);
                }
                None => failed.push((other, attempt.furthest)),
            }
        }
    }
    groups.sort_by_key(|group| group.partners[pattern.place_of_main()]);
    // A component can come into question for several of the chosen ones and fail as one of them only.
    failed.retain(|(other, _)| is_free[*other]);
    let unlike = unlike(pattern, &groups, failed);
    Ok(Found { groups, unlike })
}

/// Each group that differs once, by the component that is most like the main one.
fn unlike<'a>(
    pattern: &Pattern<'a>,
    groups: &[Group<'a>],
    mut failed: Vec<(usize, Furthest<'a>)>,
) -> Vec<(usize, Remark)> {
    let parts = &pattern.wiring.parts;
    failed.sort_by_cached_key(|(other, furthest)| Reverse((furthest.known, pattern.fitting(*other))));
    let nets = |part: usize| parts[part].nets.iter().flatten();
    let own = groups.iter().flat_map(|group| &group.nets).filter(|(own, its)| own != its);
    let mut near: HashSet<_> = own.flat_map(|(own, its)| [*own, *its]).collect();
    let mut involved = HashSet::new();
    failed.retain(|(other, furthest)| {
        let is_beside = pattern.is_rather_unlike_main(*other) && nets(*other).any(|net| near.contains(net));
        let is_new = !is_beside && !involved.contains(other);
        let all = furthest.involved.iter().chain([other]);
        near.extend(all.clone().flat_map(|part| nets(*part)).filter(|net| !pattern.has_net(net)));
        involved.extend(all.copied());
        is_new
    });
    let has_same_value = |other: usize| parts[other].value == parts[pattern.main].value;
    if !groups.is_empty() || failed.iter().any(|(other, _)| has_same_value(*other)) {
        failed.retain(|(other, _)| has_same_value(*other));
    }
    failed.truncate(MOST_UNLIKE);
    let remarks = failed.into_iter();
    remarks.map(|(other, furthest)| (other, furthest.why.remark(pattern, [pattern.main, other]))).collect()
}
