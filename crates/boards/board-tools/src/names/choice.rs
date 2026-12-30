//! Gives each name one of its places, so that no two names touch.

use std::collections::VecDeque;

use allsmith_copper_geometry::distance;
use allsmith_electronics_model::{Bounds, TextPlace};

use super::{
    name::Name,
    places::{self, Candidate},
    surroundings::{GAP, Surroundings},
};

/// How often names push others aside to find room, for each name on this side of the board.
const PUSHES: usize = 50;
/// What speaks against pushing a name aside. More than against any place.
const PUSHED: f64 = 5.0;
/// What speaks against it besides, for each time that the name was pushed aside before, and for each time that the other
/// one took the same place. Without it, a few names push each other around in a circle.
const PUSHED_AGAIN: f64 = 1.0;
const SAME_PLACE: f64 = 2.0;
/// What speaks against standing on a name that finds no place and stays where it is.
const ON_ANOTHER: f64 = 5.0;

/// Where each of the names is to stand, seen from its footprint. `None` instead of the list if nobody waits for it any
/// more, and in the list for a name that finds no place.
pub fn choose(
    names: &[Name],
    surroundings: &Surroundings,
    is_wanted: &(dyn Fn() -> bool + Sync),
) -> Option<Vec<Option<TextPlace>>> {
    let candidates = names.iter().map(|name| is_wanted().then(|| places::of(name, surroundings)));
    let candidates = candidates.collect::<Option<Vec<_>>>()?;
    let mut choice = Choice::new(names, &candidates);
    choice.begin();
    choice.make_room(is_wanted)?;
    while choice.improve() {}
    let places = choice.chosen.iter().zip(&candidates);
    Some(places.map(|(chosen, candidates)| chosen.map(|chosen| candidates[chosen].spot.own)).collect())
}

struct Choice<'a> {
    names: &'a [Name<'a>],
    candidates: &'a [Vec<Candidate>],
    /// Of each name, the others that it could touch.
    neighbors: Vec<Vec<usize>>,
    /// First those that stand well, then those with the fewest places.
    order: Vec<usize>,
    /// The place of each name among its candidates.
    chosen: Vec<Option<usize>>,
}

impl<'a> Choice<'a> {
    fn new(names: &'a [Name<'a>], candidates: &'a [Vec<Candidate>]) -> Self {
        let reach = |(name, candidates): (&Name, &Vec<Candidate>)| {
            let places = candidates.iter().map(|candidate| candidate.spot.bounds);
            places.chain(name.printed.bounds()).reduce(Bounds::and)
        };
        let reaches: Vec<_> = names.iter().zip(candidates).map(reach).collect();
        let can_touch = |a: usize, b: usize| {
            let both = reaches[a].zip(reaches[b]);
            a != b && both.is_some_and(|(a, b)| a.grown(GAP).overlaps(&b))
        };
        let all = 0..names.len();
        let neighbors = all.clone().map(|a| all.clone().filter(|b| can_touch(a, *b)).collect()).collect();
        let mut order: Vec<_> = all.collect();
        let stands_well = |name: usize| candidates[name].first().is_some_and(|best| best.is_here);
        order.sort_by_key(|name| (!stands_well(*name), candidates[*name].len()));
        Self { names, candidates, neighbors, order, chosen: vec![None; names.len()] }
    }

    /// Names stay where they are if they can. The others take the best place that is left.
    fn begin(&mut self) {
        for &name in &self.order {
            let here = self.candidates[name].iter().position(|candidate| candidate.is_here);
            self.chosen[name] = here.filter(|here| self.in_the_way(name, *here).next().is_none());
        }
        for &name in &self.order {
            self.chosen[name] = self.chosen[name].or_else(|| self.best(name, 0.0));
        }
    }

    /// Lets names without a place push others aside, which then look for another one themselves, and keeps the state in
    /// which the most names had one.
    fn make_room(&mut self, is_wanted: &(dyn Fn() -> bool + Sync)) -> Option<()> {
        let is_waiting = |name: &usize| self.chosen[*name].is_none() && !self.candidates[*name].is_empty();
        let mut waiting: VecDeque<_> = self.order.iter().copied().filter(is_waiting).collect();
        let mut against = vec![PUSHED; self.names.len()];
        let mut taken: Vec<_> = self.candidates.iter().map(|places| vec![0.0; places.len()]).collect();
        let (mut fewest, mut best) = (waiting.len(), self.chosen.clone());
        for _ in 0..PUSHES * self.names.len() {
            let Some(name) = waiting.pop_front() else { break };
            is_wanted().then_some(())?;
            let others = |place| self.in_the_way(name, place).map(|other| against[other]).sum::<f64>();
            let Some(place) = self.least(name, |place| taken[name][place] + others(place)) else { continue };
            for other in self.in_the_way(name, place).collect::<Vec<_>>() {
                self.chosen[other] = None;
                against[other] += PUSHED_AGAIN;
                waiting.push_back(other);
            }
            self.chosen[name] = Some(place);
            taken[name][place] += SAME_PLACE;
            if waiting.len() < fewest {
                (fewest, best) = (waiting.len(), self.chosen.clone());
            }
        }
        self.chosen = best;
        Some(())
    }

    /// Whether any name has found a better place, or one at all.
    fn improve(&mut self) -> bool {
        let mut has_changed = false;
        for &name in &self.order {
            let best = self.best(name, ON_ANOTHER);
            has_changed |= best != self.chosen[name];
            self.chosen[name] = best;
        }
        has_changed
    }

    /// The best place for a name where it touches none of those that have one.
    fn best(&self, name: usize, on_another: f64) -> Option<usize> {
        self.least(name, |place| {
            if self.in_the_way(name, place).next().is_some() {
                f64::INFINITY
            } else if self.is_on_another(name, place) {
                on_another
            } else {
                0.0
            }
        })
    }

    /// The place that the least speaks against, with what `others` have against it.
    fn least(&self, name: usize, others: impl Fn(usize) -> f64) -> Option<usize> {
        let mut best = (f64::INFINITY, None);
        for (place, candidate) in self.candidates[name].iter().enumerate() {
            if best.0 <= candidate.cost {
                break;
            }
            let cost = candidate.cost + others(place);
            if cost < best.0 {
                best = (cost, Some(place));
            }
        }
        best.1
    }

    fn in_the_way(&self, name: usize, place: usize) -> impl Iterator<Item = usize> {
        let own = &self.candidates[name][place].spot;
        let around = own.bounds.grown(GAP);
        self.neighbors[name].iter().copied().filter(move |other| {
            let place = self.chosen[*other].map(|place| &self.candidates[*other][place].spot);
            place.is_some_and(|other| {
                around.overlaps(&other.bounds) && distance(&own.surface, &other.surface) < GAP as f64
            })
        })
    }

    /// Whether one that has no place yet, or finds none, is printed there now.
    fn is_on_another(&self, name: usize, place: usize) -> bool {
        let own = &self.candidates[name][place].spot.surface;
        let mut without = self.neighbors[name].iter().filter(|other| self.chosen[**other].is_none());
        without.any(|other| distance(own, &self.names[*other].printed) < GAP as f64)
    }
}
