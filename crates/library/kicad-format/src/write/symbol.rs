//! What a symbol consists of, in a library and in the copy that a schematic keeps of it.

mod drawing;
mod pin;

use allsmith_electronics_model::{
    Angle, Length, Pin, PinLabels, Point, Symbol, SymbolKind, SymbolUnit, TextPlace, TextStyle,
};

use super::{
    footprint::{DATASHEET, DESCRIPTION},
    list::Lists,
};
use crate::{escapes, symbol::prefix};

/// Of fields that nobody sees.
pub(super) const HIDDEN: TextPlace = TextPlace {
    at: Point::ORIGIN,
    angle: Angle::ZERO,
    style: TextStyle::plain(Length::from_um(1270), Length::from_nm(152_400)),
    hidden: true,
};

/// A symbol ready to be written.
pub(super) struct SymbolBody<'a> {
    pub symbol: &'a Symbol,
    /// In its library.
    pub name: &'a str,
    pub keywords: &'a str,
    /// Names and texts of what KiCad's simulator gets to know.
    pub simulation: &'a [(String, String)],
}

/// How many pins, drawings and texts at the beginning are the same in every unit. KiCad keeps those once for all.
struct Common {
    pins: usize,
    drawings: usize,
    texts: usize,
}

impl SymbolBody<'_> {
    /// `called` is the name of the whole, which a schematic begins with that of the library.
    pub fn write(&self, lists: &mut Lists, called: &str) {
        let symbol = self.symbol;
        lists.list("symbol", |lists| {
            lists.text(called);
            if symbol.kind == SymbolKind::Supply {
                lists.list("power", |lists| lists.word("global"));
            }
            write_pin_labels(lists, &symbol.pin_labels);
            lists.flag("exclude_from_sim", false);
            lists.flag("in_bom", symbol.presence.in_bill);
            lists.flag("on_board", symbol.presence.on_board);
            lists.flag("in_pos_files", symbol.presence.in_placement);
            lists.flag("duplicate_pin_numbers_are_jumpers", false);
            self.write_fields(lists);
            self.write_units(lists);
            lists.flag("embedded_fonts", false);
        });
    }

    fn write_fields(&self, lists: &mut Lists) {
        let symbol = self.symbol;
        if prefix(&symbol.prefix) != symbol.prefix {
            lists.leave_out("letters of references that KiCad takes for a number");
        }
        let footprint = symbol.footprint.as_ref().map(ToString::to_string).unwrap_or_default();
        for (name, text, place) in [
            ("Reference", &symbol.prefix, &symbol.reference_text),
            ("Value", &symbol.value, &symbol.value_text),
            ("Footprint", &footprint, &HIDDEN),
            (DATASHEET, &symbol.datasheet, &HIDDEN),
            (DESCRIPTION, &symbol.description, &HIDDEN),
        ] {
            lists.symbol_field(name, &escapes::written_field(text), place);
        }
        for (name, text) in self.simulation {
            lists.symbol_field(name, &escapes::written_setting(text), &HIDDEN);
        }
        if !self.keywords.is_empty() {
            lists.symbol_field("ki_keywords", &escapes::protected(self.keywords), &HIDDEN);
        }
    }

    fn write_units(&self, lists: &mut Lists) {
        let units = &self.symbol.units;
        let common = Common::of(units);
        if let Some(first) = units.first()
            && common.pins + common.drawings + common.texts > 0
        {
            lists.list("symbol", |lists| {
                lists.text(&format!("{}_0_1", self.name));
                let Common { pins, drawings, texts } = common;
                lists.symbol_items(&first.pins[..pins], &first.drawings[..drawings], &first.texts[..texts]);
            });
        }
        for (number, unit) in (1..).zip(units) {
            lists.list("symbol", |lists| {
                lists.text(&format!("{}_{number}_1", self.name));
                if !unit.name.is_empty() {
                    lists.named("unit_name", &escapes::protected(&unit.name));
                }
                let Common { pins, drawings, texts } = common;
                lists.symbol_items(&unit.pins[pins..], &unit.drawings[drawings..], &unit.texts[texts..]);
            });
        }
    }
}

impl Common {
    fn of(units: &[SymbolUnit]) -> Self {
        Self {
            pins: common(units, |unit| &unit.pins),
            drawings: common(units, |unit| &unit.drawings),
            texts: common(units, |unit| &unit.texts),
        }
    }
}

/// The pins of all units, and those once that all have in common.
pub(super) fn pins_once(symbol: &Symbol) -> impl Iterator<Item = &Pin> {
    let common = Common::of(&symbol.units).pins;
    let own = move |(index, unit)| -> &[Pin] {
        let unit: &SymbolUnit = unit;
        if index == 0 { &unit.pins } else { &unit.pins[common..] }
    };
    symbol.units.iter().enumerate().flat_map(own)
}

fn common<T: PartialEq>(units: &[SymbolUnit], items: impl Fn(&SymbolUnit) -> &[T]) -> usize {
    let [first, others @ ..] = units else { return 0 };
    let same = |unit: &SymbolUnit| items(first).iter().zip(items(unit)).take_while(|(a, b)| a == b).count();
    others.iter().map(same).min().unwrap_or(0)
}

fn write_pin_labels(lists: &mut Lists, labels: &PinLabels) {
    if !labels.numbers {
        lists.list("pin_numbers", |lists| lists.flag("hide", true));
    }
    let has_own_offset = labels.name_offset != PinLabels::default().name_offset;
    if has_own_offset || !labels.names {
        lists.list("pin_names", |lists| {
            if has_own_offset {
                lists.measured("offset", labels.name_offset);
            }
            if !labels.names {
                lists.flag("hide", true);
            }
        });
    }
}
