//! Moves the names of components to places where they can be read once the board is printed and assembled (A797).

mod choice;
mod name;
mod places;
mod surroundings;

use std::collections::{BTreeMap, HashSet};

use allsmith_electronics_model::Side;
use allsmith_electronics_state::{BoardState, FootprintOwner, PlacedFootprint};

use crate::{Outcome, Remark, ToolError, part, standing};
use name::Name;
use surroundings::Surroundings;

/// Those of all components when none is given.
pub fn place_names(
    state: &BoardState,
    components: &[String],
    is_wanted: &(dyn Fn() -> bool + Sync),
) -> Result<Outcome, ToolError> {
    let owners = components.iter().map(|name| part::called(state, name).map(|placed| placed.owner));
    let chosen = owners.collect::<Result<HashSet<_>, _>>()?;
    let is_chosen = |name: &Name| chosen.is_empty() || chosen.contains(&name.of.owner);
    let mut outcome = Outcome::default();
    let mut moved: BTreeMap<FootprintOwner, PlacedFootprint> = BTreeMap::new();
    let mut readable = 0;
    for side in [Side::Front, Side::Back] {
        let (names, others): (Vec<_>, Vec<_>) =
            Name::all(state, side).into_iter().partition(|name| is_chosen(name) && !name.of.is_locked);
        let surroundings = Surroundings::new(state, side, &others);
        let places = choice::choose(&names, &surroundings, is_wanted).ok_or(ToolError::NotWanted)?;
        for (name, place) in names.iter().zip(places) {
            match place {
                None => outcome.left_out.push(without_place(name)),
                Some(place) if place == name.own => readable += 1,
                Some(place) => {
                    outcome.done.push(name.item());
                    let placed = moved.entry(name.of.owner).or_insert_with(|| name.of.clone());
                    *name.caption.of(&mut placed.reference_place, &mut placed.value_place) = Some(place);
                }
            }
        }
        for name in others.iter().filter(|name| is_chosen(name)) {
            if surroundings.is_readable(name) {
                readable += 1;
            } else {
                outcome.left_out.push(locked(name));
            }
        }
    }
    outcome.edits = standing::edits(state, moved.values());
    outcome.summary = summary(&outcome, readable, chosen.is_empty());
    Ok(outcome)
}

fn without_place(name: &Name) -> Remark {
    let what = format!("the {} of {}", name.caption, part::name(name.of));
    Remark::on(&[name.item()], what, "finds no free place")
}

fn locked(name: &Name) -> Remark {
    let reason = format!("is locked, so its {} stays hard to read", name.caption);
    Remark::on(&[name.item()], part::name(name.of), reason)
}

fn summary(outcome: &Outcome, readable: usize, are_all: bool) -> Vec<String> {
    let mut told = Vec::new();
    match outcome.done.len() {
        0 => {}
        1 => told.push("1 name placed where it can be read".into()),
        placed => told.push(format!("{placed} names placed where they can be read")),
    }
    match readable {
        0 => {}
        1 => told.push("1 name can be read already".into()),
        readable => told.push(format!("{readable} names can be read already")),
    }
    if told.is_empty() && outcome.left_out.is_empty() {
        let who = if are_all { "No component shows its name" } else { "None of these components shows its name" };
        told.push(format!("{who} on the print"));
    }
    told
}
