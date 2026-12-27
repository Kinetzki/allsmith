//! Which pin of a component is which pin of its model (A320).

use std::collections::BTreeMap;

use crate::{Pin, PinKind, SimulationModel, Symbol, simulation_model::Behavior};

/// The pins of a model, each with the number of the component's pin that it is. A pin of the model that is missing here
/// stays open.
pub type ModelCopy = BTreeMap<String, String>;

/// Names that mean the same, in small letters.
const SAME: [&[&str]; 15] = [
    &["a", "anode"],
    &["k", "cathode"],
    &["c", "collector"],
    &["b", "base"],
    &["e", "emitter"],
    &["d", "drain"],
    &["g", "gate"],
    &["s", "source"],
    &["in+", "+in", "inp", "+"],
    &["in-", "-in", "inn", "-"],
    &["v+", "vcc", "vdd", "vs+"],
    &["v-", "vee", "vss", "vs-"],
    &["in", "vi", "vin", "input"],
    &["out", "vo", "vout", "output"],
    &["gnd", "ground"],
];

/// The pins of a model and of a component that belong together.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinPairs {
    /// Only what is clear. One copy in most parts. In a part such as a double op-amp each half gets one, and both share
    /// the pins of the supply (A334).
    pub copies: Vec<ModelCopy>,
    /// Whether every pin on both sides has a partner.
    pub are_complete: bool,
}

/// None unless it is clear for all pins on both sides, because a wrong pair would still give curves.
pub fn matching_pins(model: &SimulationModel, symbol: &Symbol) -> Option<Vec<ModelCopy>> {
    let PinPairs { copies, are_complete } = pin_pairs(model, symbol);
    are_complete.then_some(copies)
}

/// For whoever has to say the rest.
pub fn pin_pairs(model: &SimulationModel, symbol: &Symbol) -> PinPairs {
    let wanted = model.pins();
    let is_ours = matches!(model.behavior, Behavior::DataSheet(_));
    let (copy, are_complete) = matched(&wanted, &used(symbol.pins()), is_ours);
    let whole = PinPairs { copies: vec![copy], are_complete };
    let is_supply = |pin: &Pin| matches!(pin.kind, PinKind::PowerInput | PinKind::PowerOutput);
    let units = symbol.units.iter().filter(|unit| !unit.pins.is_empty());
    let (shared, halves): (Vec<_>, Vec<_>) = units.partition(|unit| unit.pins.iter().all(is_supply));
    if are_complete || halves.len() < 2 {
        return whole;
    }
    let shared = || shared.iter().flat_map(|unit| &unit.pins);
    let halves: Vec<_> = halves.iter().map(|half| used(half.pins.iter().chain(shared()))).collect();
    if halves.iter().any(|half| half.len() != wanted.len()) {
        return whole;
    }
    let (copies, are_complete): (_, Vec<bool>) = halves.iter().map(|half| matched(&wanted, half, is_ours)).unzip();
    PinPairs { copies, are_complete: are_complete.into_iter().all(|is_complete| is_complete) }
}

/// By their numbers, because the units of a symbol can share a pin.
fn used<'a>(pins: impl Iterator<Item = &'a Pin>) -> BTreeMap<&'a str, &'a Pin> {
    let is_used = |pin: &&Pin| !matches!(pin.kind, PinKind::NotConnected | PinKind::Free);
    pins.filter(is_used).map(|pin| (pin.number.as_str(), pin)).collect()
}

/// Also says whether no pin is left on either side.
fn matched(wanted: &[&str], pins: &BTreeMap<&str, &Pin>, is_ours: bool) -> (ModelCopy, bool) {
    let mut left = pins.clone();
    let mut copy = ModelCopy::new();
    let mut open = Vec::new();
    for name in wanted {
        // Whoever writes a model counts its pins in an order of their own, which is not that of the package (A355).
        let is_number = name.chars().all(|letter| letter.is_ascii_digit());
        let is_it =
            |pin: &Pin| is_ours && *name == pin.number || (is_ours || !is_number) && means_the_same(name, &pin.name);
        let found: Vec<&str> = left.values().filter(|pin| is_it(pin)).map(|pin| pin.number.as_str()).collect();
        if let [number] = found[..] {
            left.remove(number);
            copy.insert((*name).to_owned(), number.to_owned());
        } else {
            open.push(*name);
        }
    }
    // KiCad's op-amps have an output without a name.
    let last: Vec<&Pin> = left.values().copied().collect();
    if let ([name], [pin]) = (&open[..], &last[..])
        && means_the_same(name, "out")
        && pin.name.is_empty()
        && matches!(pin.kind, PinKind::Output | PinKind::OpenCollector)
    {
        copy.insert((*name).to_owned(), pin.number.clone());
        return (copy, true);
    }
    (copy, open.is_empty() && last.is_empty())
}

fn means_the_same(a: &str, b: &str) -> bool {
    let (a, b) = (a.trim().to_lowercase(), b.trim().to_lowercase());
    a == b && !a.is_empty() || SAME.iter().any(|names| names.contains(&&*a) && names.contains(&&*b))
}
