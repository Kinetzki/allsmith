//! Compares what two plugs lead to, pin by pin, as a cable between them would connect it.

use std::collections::HashSet;

use allsmith_electronics_model::{Component, NetName, PinKind, Symbol, reading_order};
use allsmith_electronics_state::{CircuitState, Net};
use serde::Serialize;
use ts_rs::TS;

use crate::survey::{Members, Survey};

/// A component, with the circuit that it belongs to.
#[derive(Clone, Copy)]
pub struct Plug<'a> {
    pub state: &'a CircuitState,
    pub component: &'a Component,
}

/// What a wire of a cable connects.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct CableWire {
    pub fit: CableFit,
    /// None if this plug has no such pin.
    pub one: Option<PlugPin>,
    pub other: Option<PlugPin>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export)]
pub struct PlugPin {
    pub number: String,
    /// None if nothing is connected with it.
    pub net: Option<NetName>,
}

/// Whether two pins go together, the worst first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum CableFit {
    /// A supply on one side, and ground on the other.
    SupplyOnGround,
    /// Two nets with different names.
    Different,
    /// Nobody has named one of the nets, so its name says nothing.
    Unnamed,
    /// Only one side is connected.
    OneSide,
    /// Two nets of the same name, or ground on both sides.
    Same,
    /// Neither side is connected.
    Open,
}

/// For each pin what it leads to on both sides, first those that do not go together. Pins that only hold a plug are left
/// out.
///
/// Pins of the same number meet. In reverse, the first pin meets the last one, among those with the same letters.
pub fn compare_plugs(one: Plug, other: Plug, is_reversed: bool) -> Vec<CableWire> {
    let sides = [leads(one), leads(other)];
    let sides = sides.each_ref().map(Vec::as_slice);
    let pairs = if is_reversed { in_reverse(sides) } else { by_number(sides) };
    let wires = pairs.into_iter().map(|pair| {
        let [one, other] = pair.map(|lead| lead.map(Lead::pin));
        CableWire { fit: fit(pair), one, other }
    });
    let mut wires: Vec<CableWire> = wires.collect();
    wires.sort_by_key(|wire| wire.fit);
    wires
}

/// Whether its reference or its library calls it a plug, and it has at least two pins.
pub fn is_plug(component: &Component, symbol: &Symbol) -> bool {
    let is_from = |library: &str| symbol.source.as_ref().is_some_and(|source| source.library.starts_with(library));
    let is_called = ["J", "P", "CN", "CON"].contains(&&*letters(&component.reference).to_uppercase());
    let mut pins = symbol.pins().map(|pin| &*pin.number).filter(|number| !only_holds(number));
    let first = pins.next();
    (is_called || is_from("Connector")) && pins.any(|number| Some(number) != first)
}

/// A pin with what it leads to.
struct Lead<'a> {
    number: &'a str,
    net: Option<&'a Net>,
    /// Whether that net feeds something.
    is_supply: bool,
}

impl Lead<'_> {
    fn pin(&self) -> PlugPin {
        PlugPin { number: self.number.to_owned(), net: self.net.map(|net| net.name.clone()) }
    }
}

type Pair<'l, 'a> = [Option<&'l Lead<'a>>; 2];

/// Those of a component whose symbol is missing are the ones with a use.
fn leads<'a>(Plug { state, component }: Plug<'a>) -> Vec<Lead<'a>> {
    let survey = Survey::new(state);
    let supplies: HashSet<&NetName> =
        survey.nets().filter(|(_, members)| is_supply(&survey, members)).map(|(net, _)| &net.name).collect();
    let drawn = state.symbol_of(component).into_iter().flat_map(|symbol| symbol.pins()).map(|pin| &*pin.number);
    let numbers = in_order(drawn.chain(component.pins.keys().map(String::as_str)).collect());
    let leads = numbers.into_iter().filter(|number| !only_holds(number)).map(|number| {
        let net = state.netlist.net_at(component.id, number);
        Lead { number, net, is_supply: net.is_some_and(|net| supplies.contains(&net.name)) }
    });
    leads.collect()
}

fn is_supply(survey: &Survey, members: &Members) -> bool {
    let feeds = |pin: &usize| matches!(survey.pins[*pin].kind(), PinKind::PowerInput | PinKind::PowerOutput);
    !members.supplies.is_empty() || members.pins.iter().any(feeds)
}

fn by_number<'l, 'a>(sides: [&'l [Lead<'a>]; 2]) -> Vec<Pair<'l, 'a>> {
    let numbers = in_order(sides.iter().copied().flatten().map(|lead| lead.number).collect());
    let pairs = numbers.into_iter().map(|number| sides.map(|side| side.iter().find(|lead| lead.number == number)));
    pairs.collect()
}

fn in_reverse<'l, 'a>(sides: [&'l [Lead<'a>]; 2]) -> Vec<Pair<'l, 'a>> {
    let groups = in_order(sides.iter().copied().flatten().map(|lead| letters(lead.number)).collect());
    let pairs = groups.into_iter().flat_map(|group| {
        let of_group =
            |side: &'l [Lead<'a>]| side.iter().filter(|lead| letters(lead.number) == group).collect::<Vec<_>>();
        let [one, other] = sides.map(of_group);
        let count = one.len().max(other.len());
        let (mut one, mut other) = (one.into_iter(), other.into_iter().rev());
        (0..count).map(|_| [one.next(), other.next()]).collect::<Vec<_>>()
    });
    pairs.collect()
}

fn fit(pair: Pair) -> CableFit {
    let [one, other] = pair.map(|lead| Some((lead?.net?, lead?.is_supply)));
    let ((one, one_feeds), (other, other_feeds)) = match (one, other) {
        (Some(one), Some(other)) => (one, other),
        (None, None) => return CableFit::Open,
        _ => return CableFit::OneSide,
    };
    match (one.name.is_ground(), other.name.is_ground()) {
        (true, true) => CableFit::Same,
        (true, false) if other_feeds => CableFit::SupplyOnGround,
        (false, true) if one_feeds => CableFit::SupplyOnGround,
        (true, false) | (false, true) => CableFit::Different,
        (false, false) if !(one.is_named && other.is_named) => CableFit::Unnamed,
        (false, false) if own_name(&one.name) == own_name(&other.name) => CableFit::Same,
        (false, false) => CableFit::Different,
    }
}

/// Without the page in front of it, and in small letters.
fn own_name(net: &NetName) -> String {
    net.as_str().rsplit('/').next().unwrap_or_default().to_lowercase()
}

/// As KiCad's library calls the pins of mounting pads.
fn only_holds(number: &str) -> bool {
    ["MP", "MH"].iter().any(|start| number.starts_with(start))
}

/// What stands in front of the number.
fn letters(name: &str) -> &str {
    name.trim_end_matches(|letter: char| letter.is_ascii_digit())
}

/// As people read them, each once.
fn in_order(mut names: Vec<&str>) -> Vec<&str> {
    names.sort_by_cached_key(|name| reading_order(name));
    names.dedup();
    names
}
