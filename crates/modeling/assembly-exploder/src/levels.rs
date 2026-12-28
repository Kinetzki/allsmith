//! Equal parts at the same height, which leave as one (A465).

use glam::DVec3;

use crate::{Part, relation::lie_in_each_other, scale::Scale};

/// For each part the first one of its level, which stands for all of them. Those that are not `among` them, and those
/// without an equal one, stand for themselves.
pub fn levels(parts: &[Part<'_>], among: &[usize], scale: Scale) -> Vec<usize> {
    let mut firsts: Vec<usize> = (0..parts.len()).collect();
    let mut levels: Vec<Vec<usize>> = Vec::new();
    for at in among {
        let (part, bounds) = (&parts[*at], &parts[*at].seen.bounds);
        let belongs_to = |level: &&mut Vec<usize>| {
            let first = &parts[level[0]];
            let ends = [first.seen.bounds.low.z - bounds.low.z, first.seen.bounds.high.z - bounds.high.z];
            let is_beside = |other: &usize| {
                let other = &parts[*other].seen;
                other.bounds.shared(bounds).min_element() <= scale.level()
                    || !lie_in_each_other(other, &part.seen, DVec3::ZERO, scale)
            };
            first.item.member == part.item.member
                && ends.iter().all(|apart| apart.abs() < scale.level())
                && level.iter().all(is_beside)
        };
        match levels.iter_mut().find(belongs_to) {
            Some(level) => {
                firsts[*at] = level[0];
                level.push(*at);
            }
            None => levels.push(vec![*at]),
        }
    }
    firsts
}
