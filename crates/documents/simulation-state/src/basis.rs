use allsmith_electronics_model::{ComponentId, NetName};
use serde::Serialize;

/// What has to be known to judge a result, because the circuit was not simulated exactly as it is drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Basis {
    /// The net that counted as 0 V.
    pub zero: NetName,
    /// Components that the simulation does without (D73).
    pub left_out: Vec<LeftOut>,
    /// Nets that no part holds at a voltage. Theirs means nothing (A306).
    pub held: Vec<NetName>,
    /// How many components have nothing to simulate, such as connectors (A305).
    pub nothing_to_simulate: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LeftOut {
    pub component: ComponentId,
    pub reference: String,
    pub reason: WhyLeftOut,
    /// Those that it touches. Its part in their voltages is missing.
    pub nets: Vec<NetName>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum WhyLeftOut {
    NoModel,
    /// Of a resistor, capacitor or inductor. The value is empty, or in doubt.
    ValueUnreadable,
}
