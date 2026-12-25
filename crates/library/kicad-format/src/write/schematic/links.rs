//! What ties the footprints on a board to the symbols, just as KiCad would write it when it brings the board up to
//! date with the schematic.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_electronics_model::{Component, ComponentId, Pin, PinUse, SymbolUnit};
use allsmith_electronics_state::Netlist;

use super::{sheet::Sheet, standing::Standing};
use crate::{
    kinds::Kind,
    net_names::{self, UNCONNECTED},
    write::{
        board::{ComponentLink, ComponentLinks, PinLink},
        footprint::Link,
    },
};

/// Stands for a pin without a name in KiCad.
const NAMELESS: &str = "~";
/// Behind the kind of a pin that is meant to stay open.
const MARKED: &str = "+no_connect";

pub(super) fn links(standing: &[Standing], sheets: &[Sheet], netlist: &Netlist) -> ComponentLinks {
    let mut of_components: BTreeMap<ComponentId, Vec<&Standing>> = BTreeMap::new();
    for one in standing {
        if let Some(component) = one.component {
            of_components.entry(component.id).or_default().push(one);
        }
    }
    let linked = of_components.into_iter().filter_map(|(id, units)| Some((id, link(&units, sheets, netlist)?)));
    linked.collect()
}

/// `units` are all of one component.
fn link(units: &[&Standing], sheets: &[Sheet], netlist: &Netlist) -> Option<ComponentLink> {
    let on_sheet = |sheet: &Sheet| {
        let ids = units.iter().filter(|unit| unit.place.page == sheet.page.id).map(|unit| &unit.id);
        // KiCad takes this one of two units on a sheet.
        Some((ids.max()?.clone(), format!("{}/", sheet.path_on_board), sheet.names.clone(), sheet.file.clone()))
    };
    let (id, above, sheet, file) = sheets.iter().find_map(on_sheet)?;
    let first = units.first()?;
    let link = Link {
        path: above + &id,
        sheet,
        file,
        fields: first.about.fields.clone(),
        units: (0..).zip(&first.symbol.units).map(|(index, unit)| (unit_name(unit, index), numbers(unit))).collect(),
    };
    let mut pins: BTreeMap<String, PinLink> = BTreeMap::new();
    for unit in units {
        let Some(component) = unit.component else { continue };
        for pin in unit.unit().into_iter().flat_map(|unit| &unit.pins) {
            let open = open_name(component, unit, pin);
            match pins.get_mut(&pin.number) {
                Some(known) if known.open > open => known.open = open,
                Some(_) => {}
                None => {
                    let link = PinLink { pin: (function(pin), kind(component, pin, netlist)), open };
                    pins.insert(pin.number.clone(), link);
                }
            }
        }
    }
    Some(ComponentLink { link, pins })
}

/// Of the pins of a unit, from left to right and from top to bottom.
fn numbers(unit: &SymbolUnit) -> Vec<String> {
    let mut pins: Vec<&Pin> = unit.pins.iter().filter(|pin| !pin.number.is_empty()).collect();
    pins.sort_by_key(|pin| (pin.at.x, -pin.at.y));
    let mut known = BTreeSet::new();
    pins.into_iter().map(|pin| pin.number.clone()).filter(|number| known.insert(number.clone())).collect()
}

/// Its own name, or A to Z, then AA, AB and so on.
fn unit_name(unit: &SymbolUnit, index: usize) -> String {
    if !unit.name.is_empty() {
        return unit.name.clone();
    }
    let mut name = String::new();
    let mut rest = index + 1;
    while rest > 0 {
        name.insert(0, char::from(b'A' + ((rest - 1) % 26) as u8));
        rest = (rest - 1) / 26;
    }
    name
}

fn function(pin: &Pin) -> String {
    if matches!(pin.name.as_str(), "" | NAMELESS) { String::new() } else { format!("{}_{}", pin.name, pin.number) }
}

fn kind(component: &Component, pin: &Pin, netlist: &Netlist) -> String {
    let is_alone = netlist.net_at(component.id, &pin.number).is_none_or(|net| net.pins.len() == 1);
    let is_marked = component.pins.get(&pin.number) == Some(&PinUse::Unused);
    format!("{}{}", pin.kind.word(), if is_alone && is_marked { MARKED } else { "" })
}

/// By the rule that the netlist has for the names of nets that nobody named.
fn open_name(component: &Component, standing: &Standing, pin: &Pin) -> String {
    let Pin { name, number, .. } = pin;
    let reference = &component.reference;
    let name = if name.is_empty() || name == number {
        format!("{UNCONNECTED}{reference}-Pad{number})")
    } else {
        let index = usize::from(standing.place.unit).saturating_sub(1);
        let several = standing.unit().filter(|_| standing.symbol.units.len() > 1);
        let suffix = several.map(|unit| unit_name(unit, index)).unwrap_or_default();
        let name: String = name.chars().filter(|letter| !letter.is_control()).collect();
        format!("{UNCONNECTED}{reference}{suffix}-{name}-Pad{number})")
    };
    net_names::written(&name)
}
