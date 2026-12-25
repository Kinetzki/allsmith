//! The edits that do to the project what the steps have done to a copy of the circuit.

use std::collections::BTreeSet;

use allsmith_electronics_model::{Circuit, CircuitEdit, Component, ComponentId, NetName, PinUse, apply::CircuitEditor};

#[derive(Default)]
pub struct Log {
    done: Vec<CircuitEdit>,
    /// They are added at the end, just as they are then.
    new: BTreeSet<ComponentId>,
}

impl Log {
    /// To be called before the edit is carried out. Whatever changes only new components need not be noted.
    pub fn concerns(&self, edit: &CircuitEdit, circuit: &Circuit) -> bool {
        match edit {
            CircuitEdit::SetDetails { component, .. }
            | CircuitEdit::SetUnits { component, .. }
            | CircuitEdit::SetPins { component, .. } => !self.new.contains(component),
            CircuitEdit::RenameNet { from, .. } => {
                let old = circuit.components.iter().filter(|component| !self.new.contains(&component.id));
                stands_on_page(circuit, from) || old.into_iter().any(|component| stands_at_pin(component, from))
            }
            _ => true,
        }
    }

    /// `editor` holds what the edit has led to.
    pub fn note(&mut self, edit: CircuitEdit, editor: &CircuitEditor) {
        match edit {
            CircuitEdit::AddComponent { component } => {
                self.new.insert(component.id);
            }
            // The number that it has found itself could be another one in the project.
            CircuitEdit::SetDetails { component, details } => {
                let details = editor.component(component).map_or(details, |component| component.details());
                self.done.push(CircuitEdit::SetDetails { component, details });
            }
            CircuitEdit::SetPins { component, pins } => match self.done.last_mut() {
                Some(CircuitEdit::SetPins { component: last, pins: known }) if *last == component => {
                    known.extend(pins);
                }
                _ => self.done.push(CircuitEdit::SetPins { component, pins }),
            },
            CircuitEdit::Delete { mut components, wires, labels, supplies, texts } => {
                components.retain(|component| !self.new.remove(component));
                let is_empty = components.is_empty() && wires.is_empty() && labels.is_empty();
                if !is_empty || !supplies.is_empty() || !texts.is_empty() {
                    self.done.push(CircuitEdit::Delete { components, wires, labels, supplies, texts });
                }
            }
            edit => self.done.push(edit),
        }
    }

    pub fn edits(self, circuit: &Circuit) -> Vec<CircuitEdit> {
        let new = circuit.components.iter().filter(|component| self.new.contains(&component.id));
        let new = new.map(|component| CircuitEdit::AddComponent { component: Component::clone(component) });
        self.done.into_iter().chain(new).collect()
    }
}

fn stands_on_page(circuit: &Circuit, net: &NetName) -> bool {
    circuit.pages.iter().any(|page| {
        page.labels.iter().any(|label| label.net == *net) || page.supplies.iter().any(|supply| supply.net == *net)
    })
}

fn stands_at_pin(component: &Component, net: &NetName) -> bool {
    component.pins.values().any(|usage| matches!(usage, PinUse::Net { net: written, .. } if written == net))
}
