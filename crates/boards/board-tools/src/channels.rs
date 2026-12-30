//! Groups of components that are wired in the same way, such as the channels of a motor controller (D159).

mod attempt;
mod changes;
mod copper;
mod difference;
mod faults;
mod layout;
mod pattern;
mod repeat;
mod search;
mod wiring;

use allsmith_copper_geometry::Copper;
use allsmith_electronics_model::{Angle, Motion};
use allsmith_electronics_state::{BoardState, PlacedFootprint};
use serde::Serialize;
use ts_rs::TS;

pub use self::repeat::repeat_channel;
use self::{
    pattern::{Group, Pattern},
    search::find,
};
use crate::{
    Remark, ToolError,
    part::{item, name},
};

/// Groups that are wired like the chosen components.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Channels {
    /// The chosen component with the most pads. Unless somebody says otherwise, its counterparts stay where they are.
    pub main: String,
    pub groups: Vec<Channel>,
    /// Where such a group was looked for in vain, with the first thing that is not alike.
    pub unlike: Vec<Remark>,
    /// Components that were not chosen, although every group has one like them.
    pub not_chosen: Vec<Remark>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct Channel {
    /// Each of the chosen components with its counterpart, by the names that scenes give them.
    pub pairs: Vec<[String; 2]>,
    /// Counterparts with another value.
    pub differences: Vec<Remark>,
}

/// Looks for groups that are wired like these components, each with the same footprints.
pub fn channels(
    state: &BoardState,
    copper: &Copper,
    components: &[String],
    is_wanted: &(dyn Fn() -> bool + Sync),
) -> Result<Channels, ToolError> {
    let pattern = Pattern::new(state, copper, components)?;
    let found = find(&pattern, is_wanted)?;
    let owner = |part: usize| item(pattern.wiring.parts[part].owner);
    let groups = found.groups.iter().map(|group| {
        let pairs = pattern.chosen.iter().zip(&group.partners);
        Channel {
            pairs: pairs.map(|(own, other)| [owner(*own), owner(*other)]).collect(),
            differences: other_values(&pattern, group),
        }
    });
    Ok(Channels {
        main: owner(pattern.main),
        groups: groups.collect(),
        not_chosen: not_chosen(&pattern, &found.groups),
        unlike: found.unlike.into_iter().map(|(_, remark)| remark).collect(),
    })
}

fn other_values(pattern: &Pattern, group: &Group) -> Vec<Remark> {
    let parts = &pattern.wiring.parts;
    let pairs = pattern.chosen.iter().zip(&group.partners).map(|(own, other)| [parts[*own], parts[*other]]);
    let is = |placed: &PlacedFootprint| match &*placed.value {
        "" => "has no value".to_owned(),
        value => format!("is {value}"),
    };
    let remarks = pairs.filter(|[own, other]| own.value != other.value).map(|[own, other]| Remark {
        items: vec![item(other.owner), item(own.owner)],
        what: name(other),
        reason: format!("{}, and {} {}", is(other), name(own), is(own)),
    });
    remarks.collect()
}

fn not_chosen(pattern: &Pattern, groups: &[Group]) -> Vec<Remark> {
    let parts = pattern.beside(groups).into_iter().map(|part| pattern.wiring.parts[part]);
    let remarks = parts.map(|placed| Remark {
        items: vec![item(placed.owner)],
        what: name(placed),
        reason: "has a like in every group, but was not chosen".into(),
    });
    remarks.collect()
}

/// Takes what lies around one component to where it belongs around the other.
fn motion(from: &PlacedFootprint, to: &PlacedFootprint) -> Motion {
    let flipped = from.side != to.side;
    let turn = if flipped { Angle::from_degrees(180) - to.angle - from.angle } else { to.angle - from.angle };
    Motion { around: from.at, turn, flipped, by: to.at - from.at }
}
