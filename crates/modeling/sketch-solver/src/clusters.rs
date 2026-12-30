//! Splits a sketch into groups of points and radii that no rule ties together.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_doc_model::EntityId;

use crate::{
    drawn::{Drawn, Shape},
    rules::{Round, Rule, SourcedRule},
};

#[derive(Default)]
pub(crate) struct Cluster {
    pub points: Vec<EntityId>,
    pub radii: Vec<EntityId>,
    pub rules: Vec<SourcedRule>,
}

impl Cluster {
    /// Takes in what the rules say about given points and radii, and holds those where they are.
    fn hold_given(mut self, drawn: &Drawn) -> Self {
        let mentioned = self.rules.iter().flat_map(|rule| rule.rule.unknowns());
        let given: BTreeSet<EntityId> = mentioned.filter(|id| drawn.is_given(*id)).collect();
        for id in given {
            let rule = if let Some(at) = drawn.given.points.get(&id) {
                self.points.push(id);
                Rule::Fixed(id, *at)
            } else {
                self.radii.push(id);
                Rule::Radius(Round { id, center: drawn.rounds[&id].center }, drawn.given.radii[&id])
            };
            self.rules.push(SourcedRule { source: None, rule });
        }
        // The unknowns are numbered in this order.
        self.points.sort_unstable();
        self.radii.sort_unstable();
        self
    }
}

/// Disjoint sets, joined step by step.
pub(crate) struct Groups {
    parents: BTreeMap<EntityId, EntityId>,
}

impl Groups {
    pub fn of(items: impl Iterator<Item = EntityId>) -> Self {
        Self { parents: items.map(|id| (id, id)).collect() }
    }

    pub fn root(&self, mut id: EntityId) -> EntityId {
        while let Some(parent) = self.parents.get(&id).filter(|parent| **parent != id) {
            id = *parent;
        }
        id
    }

    pub fn join(&mut self, a: EntityId, b: EntityId) {
        let (a, b) = (self.root(a), self.root(b));
        self.parents.insert(a.max(b), a.min(b));
    }
}

/// What is given ties nothing together: whatever happens on one side of it changes nothing on the other.
pub(crate) fn split(drawn: &Drawn, rules: Vec<SourcedRule>) -> Vec<Cluster> {
    let Shape { points, radii } = &drawn.shape;
    let is_free = |id: &&EntityId| !drawn.is_given(**id);
    let mut groups = Groups::of(points.keys().chain(radii.keys()).copied());
    for rule in &rules {
        let unknowns = rule.rule.unknowns();
        let free: Vec<_> = unknowns.iter().filter(is_free).collect();
        free.windows(2).for_each(|pair| groups.join(*pair[0], *pair[1]));
    }
    let mut clusters: BTreeMap<EntityId, Cluster> = BTreeMap::new();
    for point in points.keys().filter(is_free) {
        clusters.entry(groups.root(*point)).or_default().points.push(*point);
    }
    for round in radii.keys().filter(is_free) {
        clusters.entry(groups.root(*round)).or_default().radii.push(*round);
    }
    for rule in rules {
        let unknowns = rule.rule.unknowns();
        // A constraint between given things can still be wrong. What an arc on an edge demands cannot.
        let first = unknowns.iter().find(is_free).or_else(|| rule.source.and(unknowns.first()));
        if let Some(first) = first {
            clusters.entry(groups.root(*first)).or_default().rules.push(rule);
        }
    }
    clusters.into_values().map(|cluster| cluster.hold_given(drawn)).collect()
}
