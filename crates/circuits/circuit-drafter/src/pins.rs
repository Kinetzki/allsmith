//! The pins of a symbol, by the names that people use for them.

use std::collections::BTreeSet;

use allsmith_electronics_model::{Frame, Length, Pin, Point, Symbol, SymbolUnit, Turn};

/// How long the wire of a name can be. The usual length comes first, the others are for places where it would end at
/// something else, and so connect that, too.
pub const WIRES: [Length; 5] = [
    Length::from_um(2_540),
    Length::from_um(1_270),
    Length::from_um(3_810),
    Length::from_um(5_080),
    Length::from_um(635),
];

/// `number` counts from 1.
pub fn unit_of(symbol: &Symbol, number: u16) -> Option<&SymbolUnit> {
    symbol.units.get(usize::from(number).checked_sub(1)?)
}

/// The point at this distance in front of the end where wires connect, or behind it if the distance is negative.
pub fn in_front_of(pin: &Pin, distance: i64) -> Point {
    Frame::new(pin.at, (pin.turn + Turn::Half).into()).point(Point::nm(distance, 0))
}

/// The pins with this number, otherwise those with this name. If there is none that is written exactly like that, those
/// whose name differs only in its mark-up and in capital letters.
pub fn named<'s>(symbol: &'s Symbol, wanted: &str) -> Vec<&'s Pin> {
    let plain_wanted = plain(wanted);
    if plain_wanted.is_empty() {
        return Vec::new();
    }
    let rules: [&dyn Fn(&Pin) -> bool; 3] =
        [&|pin| pin.number == wanted, &|pin| pin.name == wanted, &|pin| plain(&pin.name) == plain_wanted];
    let found = rules.iter().map(|fits| symbol.pins().filter(|pin| fits(pin)).collect::<Vec<_>>());
    found.into_iter().find(|pins| !pins.is_empty()).unwrap_or_default()
}

/// Without mark-up such as `~{RESET}`, in small letters.
fn plain(name: &str) -> String {
    let mut plain = String::new();
    let mut open = 0;
    let mut letters = name.chars().peekable();
    while let Some(letter) = letters.next() {
        if matches!(letter, '~' | '^' | '_') && letters.next_if_eq(&'{').is_some() {
            open += 1;
        } else if letter == '}' && open > 0 {
            open -= 1;
        } else {
            plain.extend(letter.to_lowercase());
        }
    }
    plain
}

/// The numbers of the pins that lie on the ones with this number, and the number itself. Whatever connects one of them
/// connects all.
pub fn stacked(symbol: &Symbol, number: &str) -> BTreeSet<String> {
    let mut stack = BTreeSet::from([number.to_owned()]);
    for unit in &symbol.units {
        let connecting: Vec<&Pin> = unit.pins.iter().filter(|pin| pin.connects()).collect();
        for pin in connecting.iter().filter(|pin| pin.number == number) {
            let there = connecting.iter().filter(|other| other.at == pin.at);
            stack.extend(there.map(|other| other.number.clone()));
        }
    }
    stack
}
