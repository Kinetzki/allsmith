use allsmith_electronics_model::{ComponentId, ModelOrigin, NetName};
use serde::Serialize;
use ts_rs::TS;

/// What has to be known to judge a result, because the circuit was not simulated exactly as it is drawn.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct Basis {
    /// The net that counted as 0 V.
    pub zero: NetName,
    /// Components that the simulation does without (D73).
    pub left_out: Vec<LeftOut>,
    /// Who says how the others behave, unless their value says it (D74).
    pub models: Vec<UsedModel>,
    /// Nets that no part holds at a voltage. Theirs means nothing (A306).
    pub held: Vec<NetName>,
    /// How many components have nothing to simulate, such as connectors (A305).
    pub nothing_to_simulate: usize,
    /// Components that were simulated as the part they were before they got another value (A456).
    pub old_models: Vec<OldModel>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct LeftOut {
    #[serde(flatten)]
    pub part: PartInBasis,
    pub reason: WhyLeftOut,
    /// Those that it touches. Its part in their voltages is missing.
    pub nets: Vec<NetName>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct UsedModel {
    pub name: String,
    pub origin: ModelOrigin,
    /// What the values of a data sheet leave out, and what that changes (A458).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[ts(optional)]
    pub lacks: Option<&'static str>,
    pub components: Vec<PartInBasis>,
}

/// A component with a model that was chosen for another value than the one it has.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct OldModel {
    #[serde(flatten)]
    pub part: PartInBasis,
    /// What the model is called.
    pub model: String,
    pub for_value: String,
    pub value: String,
}

/// As it was called when it was simulated.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct PartInBasis {
    pub component: ComponentId,
    pub reference: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum WhyLeftOut {
    NoModel,
    /// Of a resistor, capacitor or inductor. The value is empty, or in doubt.
    ValueUnreadable,
}
