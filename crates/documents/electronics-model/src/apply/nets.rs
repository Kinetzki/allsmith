//! A net's name, wherever it stands in a circuit.

use std::sync::Arc;

use allsmith_doc_checks::{Check, DocError, invalid};

use super::simulation::follow_net;
use crate::{Catalog, Circuit, Component, NetName, PinUse, check};

pub fn rename_net(circuit: &mut Circuit, catalog: Catalog, from: &NetName, to: &NetName, joins: bool) -> Check {
    check::net("to", to)?;
    if from == to {
        return Ok(());
    }
    // The symbol of such a pin says what net it is on, so the net would fall apart (A121).
    if let Some(pin) = hidden_supply(circuit, catalog, from) {
        return Err(invalid("from", format!("is also the name of the hidden supply pin {pin}, which keeps it")));
    }
    let is_taken = names(circuit).any(|name| name == to) || hidden_supply(circuit, catalog, to).is_some();
    if is_taken && !joins {
        return Err(DocError::NetsWouldJoin { names: [from.to_string(), to.to_string()] });
    }
    if !names(circuit).any(|name| name == from) {
        return Err(DocError::NotFound { what: "net", id: from.to_string() });
    }
    replace(circuit, from, to);
    follow_net(circuit, from, to);
    Ok(())
}

fn names(circuit: &Circuit) -> impl Iterator<Item = &NetName> {
    let pages = circuit.pages.iter();
    let drawn = pages.flat_map(|page| {
        let labels = page.labels.iter().map(|label| &label.net);
        labels.chain(page.supplies.iter().map(|supply| &supply.net))
    });
    drawn.chain(circuit.components.iter().flat_map(|component| at_pins(component)))
}

fn at_pins(component: &Component) -> impl Iterator<Item = &NetName> {
    component.pins.values().filter_map(|usage| match usage {
        PinUse::Net { net, .. } => Some(net),
        PinUse::Unused => None,
    })
}

/// Such as `U1.8`.
fn hidden_supply(circuit: &Circuit, catalog: Catalog, net: &NetName) -> Option<String> {
    circuit.components.iter().find_map(|component| {
        let symbol = catalog.symbol(component.symbol).ok()?;
        let pin = symbol.pins().find(|pin| pin.supply_net() == Some(net.as_str()))?;
        Some(format!("{}.{}", component.reference, pin.number))
    })
}

fn replace(circuit: &mut Circuit, from: &NetName, to: &NetName) {
    for page in &mut circuit.pages {
        let is_named = |net: &NetName| net == from;
        if !page.labels.iter().any(|label| is_named(&label.net))
            && !page.supplies.iter().any(|item| is_named(&item.net))
        {
            continue;
        }
        let page = Arc::make_mut(page);
        for label in page.labels.iter_mut().filter(|label| is_named(&label.net)) {
            Arc::make_mut(label).net = to.clone();
        }
        for supply in page.supplies.iter_mut().filter(|supply| is_named(&supply.net)) {
            Arc::make_mut(supply).net = to.clone();
        }
    }
    for component in &mut circuit.components {
        if at_pins(component).any(|net| net == from) {
            for usage in Arc::make_mut(component).pins.values_mut() {
                if let PinUse::Net { net, .. } = usage
                    && net == from
                {
                    *net = to.clone();
                }
            }
        }
    }
}
