use std::collections::BTreeMap;

use allsmith_electronics_model::{ComponentId, Passive};

/// What is different in one run of several (D79). Nothing is, when the circuit is simulated as it is drawn.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Changes {
    /// The values of resistors, capacitors and inductors, in ohms, farads and henries.
    pub components: BTreeMap<ComponentId, f64>,
    /// What constant sources give, by their place in the test setup.
    pub sources: BTreeMap<usize, f64>,
    /// In °C. It is 27 °C otherwise (A315).
    pub temperature: Option<f64>,
}

/// A resistor, capacitor or inductor, as it is drawn.
#[derive(Debug, Clone, PartialEq)]
pub struct PartValue {
    pub component: ComponentId,
    pub reference: String,
    pub kind: Passive,
    pub value: f64,
    /// What its field `Tolerance` says (D81).
    pub tolerance: Option<String>,
}
