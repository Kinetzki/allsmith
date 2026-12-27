use std::collections::BTreeSet;

use allsmith_doc_checks::{Check, DocError, Within, ensure, invalid, name, text, unique_ids};

use super::accepted::accepted_problems;
use super::simulation::{component_simulation, test_setups};
use super::values::{at_most, length, net, page_place, page_size, page_text_place};
use crate::{
    Circuit, Component, Label, Page, PageId, PageText, PinUse, Size, Supply, TextPlace, UnitPlace, Wire,
    limits::{MAX_COMPONENTS, MAX_FIELDS, MAX_MARKS, MAX_PAGES, MAX_PINS, MAX_UNITS, MAX_WIRES},
};

pub fn circuit(circuit: &Circuit) -> Check {
    name("name", &circuit.name)?;
    ensure(!circuit.pages.is_empty(), "pages", "must hold at least one page")?;
    at_most("pages", circuit.pages.len(), MAX_PAGES)?;
    at_most("components", circuit.components.len(), MAX_COMPONENTS)?;
    unique_ids("pages", &circuit.pages)?;
    unique_ids("components", &circuit.components)?;
    for (index, sheet) in circuit.pages.iter().enumerate() {
        page(sheet).within_item("pages", index)?;
    }
    let pages: BTreeSet<PageId> = circuit.pages.iter().map(|page| page.id).collect();
    let mut references = BTreeSet::new();
    for (index, item) in circuit.components.iter().enumerate() {
        component(item, |page| pages.contains(&page)).within_item("components", index)?;
        if !references.insert(item.reference.to_lowercase()) {
            return Err(DocError::ReferenceTaken { reference: item.reference.clone() });
        }
    }
    accepted_problems(&circuit.accepted)?;
    test_setups(&circuit.test_setups)
}

pub(crate) fn page_title(title: &str, size: Size) -> Check {
    name("name", title)?;
    page_size("size", size)
}

pub(crate) fn counts_of_page(page: &Page) -> Check {
    at_most("wires on a page", page.wires.len(), MAX_WIRES)?;
    at_most("net names on a page", page.labels.len(), MAX_MARKS)?;
    at_most("supply symbols on a page", page.supplies.len(), MAX_MARKS)?;
    at_most("texts on a page", page.texts.len(), MAX_MARKS)
}

pub(crate) fn page(page: &Page) -> Check {
    page_title(&page.name, page.size)?;
    counts_of_page(page)?;
    unique_ids("wires", &page.wires)?;
    unique_ids("labels", &page.labels)?;
    unique_ids("supplies", &page.supplies)?;
    unique_ids("texts", &page.texts)?;
    for (index, item) in page.wires.iter().enumerate() {
        wire(item).within_item("wires", index)?;
    }
    for (index, item) in page.labels.iter().enumerate() {
        label(item).within_item("labels", index)?;
    }
    for (index, item) in page.supplies.iter().enumerate() {
        supply(item).within_item("supplies", index)?;
    }
    for (index, item) in page.texts.iter().enumerate() {
        page_text(item).within_item("texts", index)?;
    }
    Ok(())
}

pub fn wire(wire: &Wire) -> Check {
    page_place("from", wire.from)?;
    page_place("to", wire.to)
}

pub fn label(label: &Label) -> Check {
    net("net", &label.net)?;
    page_place("at", label.at)
}

pub fn supply(supply: &Supply) -> Check {
    net("net", &supply.net)?;
    page_place("at", supply.at)
}

pub fn page_text(note: &PageText) -> Check {
    text("text", &note.text)?;
    page_text_place(&note.place).within("place")
}

pub(crate) fn component(component: &Component, has_page: impl Fn(PageId) -> bool) -> Check {
    name("reference", &component.reference)?;
    text("value", &component.value)?;
    at_most("units of a component", component.units.len(), MAX_UNITS)?;
    let mut numbers = BTreeSet::new();
    for (index, place) in component.units.iter().enumerate() {
        unit(place, &has_page).within_item("units", index)?;
        if !numbers.insert(place.unit) {
            return Err(invalid(format!("units[{index}].unit"), "stands on a page already"));
        }
    }
    at_most("pins of a component", component.pins.len(), MAX_PINS)?;
    for (number, usage) in &component.pins {
        name("pins", number)?;
        pin_use(usage).within(&format!("pins.{number}"))?;
    }
    at_most("fields of a component", component.fields.len(), MAX_FIELDS)?;
    for (key, value) in &component.fields {
        name("fields", key)?;
        text(&format!("fields.{key}"), value)?;
    }
    component.simulation.as_ref().map_or(Ok(()), component_simulation).within("simulation")
}

pub(crate) fn pin_use(usage: &PinUse) -> Check {
    match usage {
        PinUse::Net { net: name, length: wire } => {
            net("net", name)?;
            length("length", *wire)
        }
        PinUse::Unused => Ok(()),
    }
}

fn unit(unit: &UnitPlace, has_page: impl Fn(PageId) -> bool) -> Check {
    ensure((1..=MAX_UNITS).contains(&usize::from(unit.unit)), "unit", "must be counted from 1")?;
    ensure(has_page(unit.page), "page", "is not a page of this circuit")?;
    page_place("at", unit.at)?;
    let moved = |place: Option<&TextPlace>| place.map_or(Ok(()), page_text_place);
    moved(unit.reference_text.as_ref()).within("reference_text")?;
    moved(unit.value_text.as_ref()).within("value_text")
}
