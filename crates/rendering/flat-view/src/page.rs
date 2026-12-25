//! Draws the pages of a circuit.

mod numbers;
mod pin;
mod preview;
mod sheet;
mod symbol;
mod text;

use std::sync::Arc;

use allsmith_electronics_model::{Component, Length, Page, Patch, Point, Shape, UnitPlace};
use allsmith_electronics_state::{CircuitState, PageItem};
use allsmith_flat_scene::{FlatScene, View};

use crate::{colors, parallel};
use sheet::Kind;

pub use preview::draw as draw_symbol;
pub use sheet::Sheet;

const MIL: i64 = 25_400;
/// KiCad's pen for wires, pins and everything else that sets no width.
const PEN: Length = Length::from_nm(6 * MIL);
const DOT_RADIUS: i64 = 18 * MIL;

pub fn draw(state: &CircuitState, page: &Page) -> FlatScene {
    let mut sheet = lay_out(state, page);
    let corner = Point::nm(page.size.width.nm(), page.size.height.nm());
    let edge = Shape::Rectangle { from: Point::ORIGIN, to: corner }.patches(PEN, false);
    sheet.put(Kind::Paper, None, edge);
    let paper = View { min: Point::ORIGIN.mm(), max: corner.mm() };
    FlatScene { background: colors::PAPER, view: paper, pieces: sheet.draw(Some) }
}

/// Everything on a page but the edge of its paper.
pub fn lay_out(state: &CircuitState, page: &Page) -> Sheet {
    let mut sheet = Sheet::default();
    let components = state.circuit.components.iter();
    let units = components.flat_map(|component| component.units.iter().map(move |place| (component, place)));
    let units = units.filter(|(_, place)| place.page == page.id).collect();
    let draw_unit = |(component, place): (&Arc<Component>, &UnitPlace)| {
        let mut sheet = Sheet::default();
        symbol::draw_unit(&mut sheet, component, place, state.symbol_of(component).map(Arc::as_ref));
        sheet
    };
    parallel::map(units, draw_unit).into_iter().for_each(|unit| sheet.add(unit));
    for supply in &page.supplies {
        symbol::draw_supply(&mut sheet, supply, state.symbols.get(&supply.symbol).map(Arc::as_ref));
    }
    for wire in &page.wires {
        sheet.put(Kind::Wires, Some(&PageItem::Wire(wire.id)), vec![Patch::line(wire.from, wire.to, PEN.nm())]);
    }
    for label in &page.labels {
        let place = text::net_name(label.at, label.turn);
        sheet.write(Kind::Labels, &PageItem::Label(label.id), &place, label.net.as_str());
    }
    for text in page.texts.iter().filter(|text| !text.place.hidden) {
        sheet.write(Kind::Texts, &PageItem::Text(text.id), &text.place, &text.text);
    }
    let dots = state.netlist.dots.get(&page.id).into_iter().flatten();
    sheet.put(Kind::Dots, None, dots.map(|dot| Patch::disc(*dot, DOT_RADIUS)).collect());
    sheet
}
