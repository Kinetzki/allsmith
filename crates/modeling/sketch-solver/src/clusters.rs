//! Splits a sketch into groups of points and radii that no rule ties together.

use std::collections::BTreeMap;

use allsmith_doc_model::EntityId;

use crate::{drawn::Shape, rules::SourcedRule};

#[derive(Default)]
pub(crate) struct Cluster {
    pub points: Vec<EntityId>,
    pub radii: Vec<EntityId>,
    pub rules: Vec<SourcedRule>,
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

pub(crate) fn split(shape: &Shape, rules: Vec<SourcedRule>) -> Vec<Cluster> {
    let mut groups = Groups::of(shape.points.keys().chain(shape.radii.keys()).copied());
    for rule in &rules {
        let unknowns = rule.rule.unknowns();
        unknowns.windows(2).for_each(|pair| groups.join(pair[0], pair[1]));
    }
    let mut clusters: BTreeMap<EntityId, Cluster> = BTreeMap::new();
    for point in shape.points.keys() {
        clusters.entry(groups.root(*point)).or_default().points.push(*point);
    }
    for round in shape.radii.keys() {
        clusters.entry(groups.root(*round)).or_default().radii.push(*round);
    }
    for rule in rules {
        if let Some(first) = rule.rule.unknowns().first() {
            clusters.entry(groups.root(*first)).or_default().rules.push(rule);
        }
    }
    clusters.into_values().collect()
}
