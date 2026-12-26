//! Components and pins by the names that a test setup has for them, such as `U1` and `U1.3` (A308).

use std::collections::BTreeSet;

use allsmith_doc_checks::{DocError, invalid};
use allsmith_electronics_model::Component;
use allsmith_electronics_state::{CircuitState, NetPin};

/// The first text is the reference as the circuit writes it, with the number of the pin.
pub fn pin(state: &CircuitState, name: &str, field: &str) -> Result<(String, NetPin), DocError> {
    let (reference, wanted) =
        name.split_once('.').ok_or_else(|| invalid(field, "must be a reference and a pin, such as U1.3"))?;
    let component = component(state, reference, field)?;
    let reference = &component.reference;
    let pins = || state.symbol_of(component).into_iter().flat_map(|symbol| symbol.pins());
    if pins().any(|pin| pin.number == wanted) {
        let number = wanted.to_owned();
        return Ok((format!("{reference}.{number}"), NetPin { component: component.id, number }));
    }
    // The units of a symbol can share a pin.
    let called: BTreeSet<String> =
        pins().filter(|pin| pin.name == wanted).map(|pin| format!("{reference}.{}", pin.number)).collect();
    let called = called.into_iter().collect::<Vec<_>>().join(", ");
    let reason = if called.is_empty() {
        format!("{reference} has no pin with the number {wanted}")
    } else {
        format!("needs the number of the pin. {reference} has {wanted} at {called}")
    };
    Err(invalid(field, reason))
}

pub fn component<'a>(state: &'a CircuitState, reference: &str, field: &str) -> Result<&'a Component, DocError> {
    let found = state.circuit.by_reference(reference).map(|component| &**component);
    found.ok_or_else(|| invalid(field, format!("the circuit has no component {reference}")))
}
