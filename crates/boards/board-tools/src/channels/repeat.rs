//! Lays groups of components out like the finished one (D158).

use allsmith_copper_geometry::Copper;
use allsmith_electronics_state::BoardState;

use super::{
    changes::Changes,
    faults::{misplaced, refused, refused_areas},
    layout::{Original, Wish},
    not_chosen, other_values,
    pattern::{Group, Pattern},
    search::{Found, find},
};
use crate::{
    Outcome, Remark, ToolError,
    part::{self, Part, item, name},
    settled::Settled,
    standing::overlaps,
    words::{fitting, listed},
};

/// `to` names one component of each group, which stays where it is. Without any, all groups are meant, and what stands
/// for the main component stays.
pub fn repeat_channel(board: Settled, components: &[String], to: &[String]) -> Result<Outcome, ToolError> {
    let state = board.state;
    let pattern = Pattern::new(state, board.copper, components)?;
    let found = find(&pattern, board.is_wanted)?;
    let mut outcome = Outcome::default();
    let wishes = if to.is_empty() {
        outcome.left_out.extend(found.unlike.iter().map(|(_, remark)| remark.clone()));
        found.groups.iter().map(|group| Wish { group, stays: pattern.place_of_main() }).collect()
    } else {
        asked_for(state, &pattern, &found, to, &mut outcome)?
    };
    outcome.left_out.extend(without_place(&pattern));

    let original = Original::new(board, &pattern);
    let mut layouts = Vec::new();
    for wish in wishes {
        match original.repeated(wish) {
            Ok(layout) => layouts.push(layout),
            Err(remark) => outcome.left_out.push(remark),
        }
    }
    let (mut changes, after, copper) = loop {
        if !(board.is_wanted)() {
            return Err(ToolError::NotWanted);
        }
        let changes = Changes::of(&layouts);
        let after = changes.without_new_copper(state);
        let copper = Copper::new(&after.board, &after.footprints);
        let misplaced = misplaced(&after, &copper, &pattern, &layouts);
        if misplaced.is_empty() {
            break (changes, after, copper);
        }
        // Without them there can be room for others, or less of it.
        let mut index = 0..;
        layouts.retain(|_| index.next().is_none_or(|index| !misplaced.contains_key(&index)));
        outcome.left_out.extend(misplaced.into_values().flatten());
    };
    for bunch in layouts.iter().flat_map(|layout| &layout.leading_on).filter(|bunch| bunch.is_needed(&copper)) {
        changes.new.append(&bunch.laid);
    }
    outcome.left_out.extend(refused(&mut changes.new, &after, &copper));
    outcome.left_out.extend(refused_areas(&mut changes.new.areas, &after));

    outcome.edits = changes.edits(state);
    outcome.done = changes.done();
    outcome.to_check.extend(layouts.iter().flat_map(|layout| other_values(&pattern, layout.group)));
    outcome.to_check.extend(overlaps(&after.footprints, &outcome.done));
    outcome.to_check.extend(not_chosen(&pattern, &found.groups));
    outcome.not_judged.extend(changes.moved.iter().filter_map(|placed| Part::new(placed).without_courtyard()));
    let laid_out: Vec<_> = layouts.iter().map(|layout| name(pattern.like_main(layout.group))).collect();
    if !laid_out.is_empty() {
        let (are, main) = (fitting(laid_out.len(), "is", "are"), name(pattern.wiring.parts[pattern.main]));
        let told = changes.told(state);
        let already = if told.is_empty() { " already" } else { "" };
        outcome.summary.push(format!("{} {are} laid out like {main}{already}", listed(&laid_out)));
        outcome.summary.extend(told);
    }
    Ok(outcome)
}

fn asked_for<'g, 'a>(
    state: &BoardState,
    pattern: &Pattern<'a>,
    found: &'g Found<'a>,
    to: &[String],
    outcome: &mut Outcome,
) -> Result<Vec<Wish<'g, 'a>>, ToolError> {
    let parts = &pattern.wiring.parts;
    let refused = |names: String| ToolError::invalid("to", format!("names {names}"));
    let mut wishes: Vec<Wish> = Vec::new();
    for given in to {
        let placed = part::called(state, given)?;
        let is_it = |part: &usize| parts[*part].owner == placed.owner;
        if pattern.chosen.iter().any(is_it) {
            return Err(refused(format!("{}, which is one of the chosen components", name(placed))));
        }
        let place_in = |group: &'g Group<'a>| Some(Wish { group, stays: group.partners.iter().position(is_it)? });
        let Some(wish) = found.groups.iter().find_map(place_in) else {
            let known = found.unlike.iter().find(|(part, _)| is_it(part)).map(|(_, remark)| remark.clone());
            let reason = "is in no group that is wired like the chosen components";
            let unknown = || Remark { items: vec![item(placed.owner)], what: name(placed), reason: reason.into() };
            outcome.left_out.push(known.unwrap_or_else(unknown));
            continue;
        };
        match wishes.iter().find(|known| std::ptr::eq(known.group, wish.group)) {
            Some(known) if known.stays == wish.stays => {}
            Some(known) => {
                let other = name(parts[known.group.partners[known.stays]]);
                return Err(refused(format!("{other} and {}, which are in the same group", name(placed))));
            }
            None => wishes.push(wish),
        }
    }
    Ok(wishes)
}

fn without_place(pattern: &Pattern) -> Option<Remark> {
    let parts = pattern.chosen.iter().map(|part| pattern.wiring.parts[*part]).filter(|placed| !placed.is_placed);
    let (items, names): (Vec<_>, Vec<_>) = parts.map(|placed| (item(placed.owner), name(placed))).unzip();
    let reason = format!("{} no place yet that could be repeated", fitting(names.len(), "has", "have"));
    (!names.is_empty()).then(|| Remark { items, what: listed(&names), reason })
}
