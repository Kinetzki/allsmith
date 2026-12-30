//! Numbers components by where they stand.

use std::collections::{BTreeSet, HashMap, HashSet};

use allsmith_electronics_model::{Circuit, Component, ComponentId, Point, UnitPlace, reading_order};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::sheet::GRID;

/// What stands less than this below the first of a row still belongs to it.
const SAME_LINE: i64 = 4 * GRID;

/// In which order a page is read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum NumberOrder {
    /// From top to bottom, each from left to right.
    #[default]
    Rows,
    /// From left to right, each from top to bottom.
    Columns,
}

/// What a component is called now, and what it is to be called.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct NewReference {
    pub component: ComponentId,
    pub from: String,
    pub to: String,
}

/// The references that change when components are numbered in the order in which they are read, page by page. Each kind
/// of reference begins with 1. A component counts where the first of its units stands. One without a number keeps its
/// reference.
///
/// Only the components in `only` get other numbers. Those of the others are skipped.
pub fn renumbered(circuit: &Circuit, order: NumberOrder, only: Option<&BTreeSet<ComponentId>>) -> Vec<NewReference> {
    let is_meant = |component: &&Component| {
        let has_number = component.reference.ends_with(|letter: char| letter.is_ascii_digit());
        has_number && only.is_none_or(|only| only.contains(&component.id))
    };
    let (meant, others): (Vec<_>, Vec<_>) = circuit.components.iter().map(AsRef::as_ref).partition(is_meant);
    let mut numbers = FreeNumbers::besides(others.iter().map(|component| &*component.reference));
    let new = as_read(circuit, meant, order).into_iter().map(|component| NewReference {
        component: component.id,
        from: component.reference.clone(),
        to: numbers.take(prefix(&component.reference)),
    });
    new.filter(|new| new.from != new.to).collect()
}

/// Those that stand on no page come last.
fn as_read<'a>(circuit: &Circuit, mut components: Vec<&'a Component>, order: NumberOrder) -> Vec<&'a Component> {
    let (mut read, mut seen) = (Vec::with_capacity(components.len()), HashSet::new());
    for page in &circuit.pages {
        let units = components.iter().flat_map(|component| {
            let places = component.units.iter().filter(|place| place.page == page.id);
            places.map(move |UnitPlace { at, .. }| (order.place(*at), *component))
        });
        let units = in_lines(units.collect()).into_iter().map(|(_, component)| component);
        read.extend(units.filter(|component| seen.insert(component.id)));
    }
    components.retain(|component| !seen.contains(&component.id));
    components.sort_by_cached_key(|component| reading_order(&component.reference));
    read.extend(components);
    read
}

impl NumberOrder {
    /// How far down the lines something stands, and how far along its line.
    fn place(self, at: Point) -> (i64, i64) {
        match self {
            Self::Rows => (-at.y, at.x),
            Self::Columns => (at.x, -at.y),
        }
    }
}

fn in_lines<T>(mut places: Vec<((i64, i64), T)>) -> Vec<((i64, i64), T)> {
    places.sort_by_key(|(place, _)| *place);
    let mut rest = &mut places[..];
    while let Some(((first, _), _)) = rest.first() {
        let end = first + SAME_LINE;
        let (line, next) = rest.split_at_mut(rest.partition_point(|((down, _), _)| *down < end));
        line.sort_by_key(|((down, along), _)| (*along, *down));
        rest = next;
    }
    places
}

/// What stands in front of the number at the end of a reference.
pub fn prefix(reference: &str) -> &str {
    reference.trim_end_matches(|letter: char| letter.is_ascii_digit())
}

/// Gives out numbers that no component has.
pub struct FreeNumbers {
    /// In small letters, because `r1` and `R1` are the same (A117).
    taken: HashSet<String>,
    last: HashMap<String, u32>,
}

impl FreeNumbers {
    pub fn besides<'r>(references: impl Iterator<Item = &'r str>) -> Self {
        Self { taken: references.map(str::to_lowercase).collect(), last: HashMap::new() }
    }

    /// The first one with these letters that is still free.
    pub fn take(&mut self, prefix: &str) -> String {
        let number = self.last.entry(prefix.to_lowercase()).or_default();
        loop {
            *number += 1;
            let reference = format!("{prefix}{number}");
            if !self.taken.contains(&reference.to_lowercase()) {
                return reference;
            }
        }
    }
}

/// An order in which each reference is free by the time it is given. Where they go around in a circle, one component
/// is called `between` for a while.
pub fn one_by_one(new: Vec<NewReference>, mut between: impl FnMut() -> String) -> Vec<(ComponentId, String)> {
    let holders: HashMap<String, usize> =
        new.iter().zip(0..).map(|(it, index)| (it.from.to_lowercase(), index)).collect();
    let mut steps = Vec::with_capacity(new.len());
    let mut is_done = vec![false; new.len()];
    for start in 0..new.len() {
        let (mut chain, mut next) = (Vec::new(), Some(start));
        while let Some(index) = next.filter(|index| !is_done[*index]) {
            is_done[index] = true;
            chain.push(index);
            next = holders.get(&new[index].to.to_lowercase()).copied();
        }
        if !chain.is_empty() && next == Some(start) {
            steps.push((new[start].component, between()));
        }
        steps.extend(chain.into_iter().rev().map(|index| (new[index].component, new[index].to.clone())));
    }
    steps
}
