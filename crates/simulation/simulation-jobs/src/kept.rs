//! What simulations have brought, as long as there is room for it.

use std::{
    collections::{BTreeMap, HashMap},
    hash::Hash,
};

use allsmith_deck_writer::Deck;
use allsmith_run_planner::Plan;
use allsmith_simulation_state::{Basis, Curves, PartInBasis};

use crate::runs::Work;

/// Of all together (A301).
pub const MOST_BYTES: usize = 1_000_000_000;
/// The latest, and the one before to compare it with (A301).
pub const OF_A_TEST_SETUP: usize = 2;

pub struct Kept {
    /// By their runs. Not all of several runs keep theirs.
    pub curves: BTreeMap<usize, Curves>,
    /// What was simulated, as it is drawn.
    pub deck: Deck,
    pub plan: Plan,
}

impl Kept {
    pub fn bytes(&self) -> usize {
        self.curves.values().map(Curves::bytes).sum::<usize>() + self.deck.text.len()
    }

    /// Whether a simulation would bring the same now (A302). What the result names has to be called the same as well.
    /// Otherwise nobody finds its curves, and after a renumbering it would tell of the wrong component.
    pub fn is_up_to_date(&self, Work { deck: now, plan, .. }: &Work) -> bool {
        fn modelled(basis: &Basis) -> impl Iterator<Item = &PartInBasis> {
            basis.models.iter().flat_map(|model| &model.components)
        }
        let Deck { text, names, asked, basis, switched_on: _ } = &self.deck;
        self.plan == *plan
            && (text, &names.nets, &names.pins, asked) == (&now.text, &now.names.nets, &now.names.pins, &now.asked)
            && (&basis.left_out, &basis.old_models) == (&now.basis.left_out, &now.basis.old_models)
            && modelled(basis).eq(modelled(&now.basis))
    }
}

/// The places of those that have to go. Given are the test setup and size of each, the oldest first. One that was
/// simulated with a setup of its own has none. The newest always stays.
pub fn surplus<S: Eq + Hash>(results: impl DoubleEndedIterator<Item = (Option<S>, usize)>, most: usize) -> Vec<usize> {
    let results: Vec<_> = results.collect();
    let newest = results.len().saturating_sub(1);
    let (mut newer, mut room) = (HashMap::<S, usize>::new(), Some(most));
    let mut gone = Vec::new();
    for (place, (setup, bytes)) in results.into_iter().enumerate().rev() {
        let is_replaced = setup.is_some_and(|setup| {
            let newer = newer.entry(setup).or_default();
            *newer += 1;
            *newer > OF_A_TEST_SETUP
        });
        if !is_replaced {
            room = room.and_then(|room| room.checked_sub(bytes));
        }
        if is_replaced || room.is_none() && place != newest {
            gone.push(place);
        }
    }
    gone
}

#[cfg(test)]
mod tests {
    use super::surplus;

    #[test]
    fn t_simjob_07_the_oldest_results_make_room_but_never_the_newest() {
        for (sizes, expected) in [
            (vec![], vec![]),
            (vec![10], vec![]),
            (vec![11], vec![]),
            (vec![4, 4, 2], vec![]),
            (vec![4, 4, 3], vec![0]),
            (vec![1, 11], vec![0]),
            (vec![1, 11, 1], vec![1, 0]),
            (vec![5, 1, 10], vec![1, 0]),
        ] {
            let results = sizes.iter().map(|size| (None::<char>, *size));
            assert_eq!(surplus(results, 10), expected, "{sizes:?}");
        }
    }

    #[test]
    fn t_simjob_08_two_results_of_a_test_setup_stay() {
        let results = "aabaccab".chars().map(|setup| (Some(setup), 1));
        assert_eq!(surplus(results, 10), [1, 0]);
        let with_big_ones = [(Some('a'), 9), (Some('a'), 1), (Some('b'), 5), (Some('a'), 4)];
        assert_eq!(surplus(with_big_ones.into_iter(), 10), [0], "one that is replaced takes no room from the others");
    }
}
