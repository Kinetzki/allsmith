//! Calls things what people call them. The texts in a document can be anything, so long ones are cut.

use allsmith_electronics_model::{Component, PinKind, Symbol};
use allsmith_electronics_state::Net;

use crate::{
    drawing::End,
    pins::{Owner, Pin},
    survey::Survey,
};

const MAX_CHARS: usize = 60;
/// Of numbers in one sentence.
const MAX_LISTED: usize = 10;

pub fn short(text: &str) -> String {
    let mut letters = text.chars().map(|letter| if letter.is_control() { ' ' } else { letter });
    let mut short: String = letters.by_ref().take(MAX_CHARS).collect();
    if letters.next().is_some() {
        short.push('…');
    }
    short
}

pub fn component(component: &Component) -> String {
    if component.reference.is_empty() { "a component".to_owned() } else { short(&component.reference) }
}

/// Such as `pin 3 of U1 (RESET, input)` or `the supply symbol GND`.
pub fn pin(pin: &Pin) -> String {
    match pin.owner {
        Owner::Component { component: owner, .. } => {
            let details = [name(pin), kind(pin.kind()).map(str::to_owned)];
            let details = details.into_iter().flatten().collect::<Vec<_>>().join(", ");
            let pin = format!("pin {} of {}", short(&pin.drawn.number), component(owner));
            if details.is_empty() { pin } else { format!("{pin} ({details})") }
        }
        Owner::Supply { .. } => pin_in_short(pin),
    }
}

/// Such as `U1.3 (RESET)` or `the supply symbol GND`.
pub fn pin_in_short(pin: &Pin) -> String {
    match pin.owner {
        Owner::Component { component: owner, .. } => {
            let name = name(pin).map(|name| format!(" ({name})")).unwrap_or_default();
            format!("{}.{}{name}", component(owner), short(&pin.drawn.number))
        }
        Owner::Supply { symbol, is_mark: true, .. } => format!("the mark {}", short(&symbol.name)),
        Owner::Supply { supply, .. } => format!("the supply symbol {}", short(supply.net.as_str())),
    }
}

/// Such as `the outputs U1.3 (TX) and U2.5 (TXD)`, or `the output U1.3 (TX) and the mark PWR_FLAG`.
pub fn pair(a: &Pin, b: &Pin) -> String {
    let with_kind = |pin: &Pin| match pin.owner {
        Owner::Component { .. } => format!("the {} {}", noun(pin.kind()), pin_in_short(pin)),
        Owner::Supply { .. } => pin_in_short(pin),
    };
    match (a.component(), b.component()) {
        (Some(_), Some(_)) if a.kind() == b.kind() => {
            format!("the {}s {} and {}", noun(a.kind()), pin_in_short(a), pin_in_short(b))
        }
        (None, None) if with_kind(a) == with_kind(b) => format!("{} and another one", with_kind(a)),
        _ => format!("{} and {}", with_kind(a), with_kind(b)),
    }
}

pub fn end(survey: &Survey, end: End) -> String {
    match end {
        End::Pin(pin) => pin_in_short(&survey.pins[pin]),
        End::Name(pin) => format!("the name {}", short(survey.pins[pin].written_net().unwrap_or_default())),
        End::Label(_, label) => format!("the name {}", short(label.net.as_str())),
        End::Wire(_, wire) => self::wire(survey.net_of_wire(wire)),
    }
}

pub fn wire(net: Option<&Net>) -> String {
    net.map_or("a wire".to_owned(), |net| format!("a wire of the net {}", short(net.name.as_str())))
}

/// Such as `unit B`, or `units B, C and D`.
pub fn units(symbol: &Symbol, units: &[u16]) -> String {
    let names: Vec<_> = units.iter().map(|unit| unit_name(symbol, *unit)).collect();
    format!("{} {}", if units.len() == 1 { "unit" } else { "units" }, list(&names))
}

/// Its own name, or A to Z, then AA, AB and so on.
fn unit_name(symbol: &Symbol, unit: u16) -> String {
    let own = symbol.units.get(usize::from(unit).saturating_sub(1)).map_or("", |own| &own.name);
    if !own.is_empty() {
        return short(own);
    }
    let mut letters = String::new();
    let mut rest = unit;
    while rest > 0 {
        letters.insert(0, char::from(b'A' + ((rest - 1) % 26) as u8));
        rest = (rest - 1) / 26;
    }
    letters
}

/// Such as `3, 4 and 5`, or the first ten and how many follow.
pub fn list(names: &[impl AsRef<str>]) -> String {
    let names: Vec<_> = names.iter().map(|name| short(name.as_ref())).collect();
    match names.as_slice() {
        [] => String::new(),
        [name] => name.clone(),
        [names @ .., last] if names.len() < MAX_LISTED => format!("{} and {last}", names.join(", ")),
        _ => format!("{} and {} more", names[..MAX_LISTED].join(", "), names.len() - MAX_LISTED),
    }
}

/// None if it says no more than the number.
fn name(pin: &Pin) -> Option<String> {
    let name = without_marks(&pin.drawn.name);
    let name = name.trim();
    (!name.is_empty() && name != pin.drawn.number).then(|| short(name))
}

/// KiCad writes `~{RESET}` for a bar over the letters, `^{}` for raised and `_{}` for lowered ones.
fn without_marks(name: &str) -> String {
    let mut plain = String::new();
    let mut letters = name.chars().peekable();
    let mut open = 0;
    while let Some(letter) = letters.next() {
        match letter {
            '~' | '^' | '_' if letters.next_if_eq(&'{').is_some() => open += 1,
            '}' if open > 0 => open -= 1,
            _ => plain.push(letter),
        }
    }
    plain
}

/// None for a pin that must stay open.
fn kind(kind: PinKind) -> Option<&'static str> {
    let word = match kind {
        PinKind::Input => "input",
        PinKind::Output => "output",
        PinKind::Bidirectional => "bidirectional",
        PinKind::TriState => "tri-state",
        PinKind::Passive => "passive",
        PinKind::Free => "free",
        PinKind::Unspecified => "unspecified",
        PinKind::PowerInput => "power input",
        PinKind::PowerOutput => "power output",
        PinKind::OpenCollector => "open collector",
        PinKind::OpenEmitter => "open emitter",
        PinKind::NotConnected => return None,
    };
    Some(word)
}

fn noun(of: PinKind) -> String {
    let is_adjective = matches!(
        of,
        PinKind::Bidirectional | PinKind::TriState | PinKind::Passive | PinKind::Free | PinKind::Unspecified
    );
    let word = kind(of).unwrap_or("pin");
    if is_adjective { format!("{word} pin") } else { word.to_owned() }
}
