//! Footprints that lie on the board.

use std::{borrow::Cow, collections::BTreeMap};

use allsmith_electronics_model::{Angle, ComponentId, Footprint, Frame, Keepout, LayerText, Side, TextPlace};
use allsmith_electronics_state::{FootprintOwner, PlacedFootprint, PlacedPad};

use crate::{
    board::{NO_VALUE, flip::flipped},
    source_words::with_source,
    write::{
        footprint::{Body, Link, PadLink, pad_id},
        grid::Grid,
        list::Lists,
        names::Names,
    },
};

/// In the kind of a pin that leads nowhere, or is meant not to.
const NO_CONNECT: &str = "no_connect";

/// What the schematic says about each component.
pub(in crate::write) type ComponentLinks = BTreeMap<ComponentId, ComponentLink>;

#[derive(Debug, Clone, Default)]
pub(in crate::write) struct ComponentLink {
    pub link: Link,
    /// By number.
    pub pins: BTreeMap<String, PinLink>,
}

/// What the schematic says about a pin.
#[derive(Debug, Clone)]
pub(in crate::write) struct PinLink {
    /// Name and kind.
    pub pin: (String, String),
    /// The name that KiCad makes up for its net when nothing is connected to it.
    pub open: String,
}

pub fn write(lists: &mut Lists, placed: &PlacedFootprint, names: &Names, links: &ComponentLinks, grid: Grid) {
    let (id, component, only_on_board) = match placed.owner {
        FootprintOwner::Component(id) => (id.to_string(), links.get(&id), false),
        FootprintOwner::Loose(id) => (id.to_string(), None, true),
    };
    let nothing = ComponentLink::default();
    let component = component.unwrap_or(&nothing);
    let footprint = as_it_lies(placed);
    let frame = Frame::new(placed.at, placed.angle);
    let on_board = |keepout: &Keepout| Keepout {
        outline: keepout.outline.iter().map(|corner| frame.point(*corner)).collect(),
        ..keepout.clone()
    };
    let keepouts: Vec<Keepout> = footprint.keepouts.iter().map(on_board).collect();
    let keywords = footprint.source.as_ref().map(|source| with_source("", source)).unwrap_or_default();
    let body = Body {
        footprint: &footprint,
        keywords: &keywords,
        reference: &placed.reference,
        value: if placed.value.is_empty() && !component.link.path.is_empty() { NO_VALUE } else { &placed.value },
        seed: &id,
        side: placed.side,
        turned_by: placed.angle,
        keepouts: &keepouts,
        keepout_grid: grid,
        presence: placed.presence,
        is_fitted: placed.is_fitted,
        only_on_board,
        link: &component.link,
        pads: &pad_links(placed, &id, component, names),
        shapes: &names.shapes,
    };
    lists.list("footprint", |lists| {
        lists.text(&names.footprint(placed.footprint.id));
        if placed.is_locked {
            lists.flag("locked", true);
        }
        lists.named("layer", &placed.side.copper().to_string());
        lists.id(&id);
        lists.list("at", |lists| {
            lists.point(placed.at);
            if placed.angle != Angle::ZERO {
                lists.signed_angle(placed.angle);
            }
        });
        lists.within(Grid::FOOTPRINT, |lists| body.write(lists));
    });
}

/// The footprint as KiCad stores it: with the places that reference and value have on this copy, and turned over on the
/// back.
fn as_it_lies(placed: &PlacedFootprint) -> Cow<'_, Footprint> {
    let footprint = &*placed.footprint;
    if placed.side == Side::Front && placed.reference_place.is_none() && placed.value_place.is_none() {
        return Cow::Borrowed(footprint);
    }
    let moved =
        |text: &LayerText, place: Option<TextPlace>| LayerText { place: place.unwrap_or(text.place), ..text.clone() };
    let own = Footprint {
        reference_text: moved(&footprint.reference_text, placed.reference_place),
        value_text: moved(&footprint.value_text, placed.value_place),
        ..footprint.clone()
    };
    Cow::Owned(match placed.side {
        Side::Front => own,
        Side::Back => flipped(own, placed.copper_layers),
    })
}

fn pad_links(placed: &PlacedFootprint, seed: &str, component: &ComponentLink, names: &Names) -> Vec<PadLink> {
    let mut links: Vec<PadLink> = Vec::with_capacity(placed.footprint.pads.len());
    let mut open = Vec::new();
    for (index, PlacedPad { pad, net, .. }) in placed.pads().enumerate() {
        let pin = component.pins.get(&pad.number);
        let has_copper = pad.layers.iter().any(|layer| layer.copper().is_some());
        let net = match (net, pin) {
            (Some(net), _) => Some(names.nets.written(net)),
            (None, Some(pin)) if has_copper => Some(pin.open.clone()),
            _ => None,
        };
        if net.is_some() && pin.is_some_and(|pin| pin.pin.1.contains(NO_CONNECT)) {
            open.push((pad_id(seed, index), index));
        }
        links.push(PadLink { net, pin: pin.map(|pin| pin.pin.clone()) });
    }
    // KiCad gives each pad that is meant to stay open a net of its own, in the order of their ids.
    open.sort_unstable();
    let mut counts: BTreeMap<String, u32> = BTreeMap::new();
    for (_, index) in open {
        let Some(net) = links[index].net.as_mut() else { continue };
        let count = counts.entry(net.clone()).or_default();
        if *count > 0 {
            *net = format!("{net}_{count}");
        }
        *count += 1;
    }
    links
}
