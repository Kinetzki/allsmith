//! Draws a single symbol, such as one in a library.

use std::collections::BTreeMap;

use allsmith_electronics_model::{
    Component, ComponentId, PageId, Point, Symbol, SymbolKind, TextPlace, Turn, UnitPlace,
};
use allsmith_electronics_state::PageItem;
use allsmith_flat_scene::FlatScene;

use super::{
    sheet::Sheet,
    symbol::{draw_unit, unit_of},
};
use crate::{colors, extent};

/// One unit, drawn as on a page. Nothing is drawn for a unit that the symbol does not have.
pub fn draw(symbol: &Symbol, unit: u16, turn: Turn, mirrored: bool) -> FlatScene {
    let mut sheet = Sheet::default();
    if unit_of(symbol, unit).is_some() {
        // On a page, a supply shows no reference.
        let is_nameless = symbol.kind == SymbolKind::Supply;
        let place = UnitPlace {
            unit,
            page: PageId::new(),
            at: Point::ORIGIN,
            turn,
            mirrored,
            reference_text: is_nameless.then_some(TextPlace { hidden: true, ..symbol.reference_text }),
            value_text: None,
        };
        draw_unit(&mut sheet, &fresh(symbol), &place, Some(symbol));
    }
    let pieces = sheet.draw(|item| match item {
        PageItem::Pin { number, .. } => Some(format!("pin:{number}")),
        _ => None,
    });
    FlatScene { background: colors::PAPER, view: extent::of(&[], &pieces), pieces }
}

/// A component without a number, as the library gives it.
fn fresh(symbol: &Symbol) -> Component {
    Component {
        id: ComponentId::new(),
        reference: format!("{}?", symbol.prefix),
        value: symbol.value.clone(),
        symbol: symbol.id,
        footprint: None,
        units: Vec::new(),
        pins: BTreeMap::new(),
        fitted: true,
        presence: symbol.presence,
        fields: BTreeMap::new(),
        simulation: None,
    }
}
