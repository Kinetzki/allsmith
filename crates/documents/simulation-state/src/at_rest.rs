use serde::Serialize;
use ts_rs::TS;

/// How the state at rest was found, when the simulator alone can be wrong about it (A353). The most certain way is the
/// first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum AtRest {
    /// The simulator has found it, and switching everything on leads there, too.
    BothWays,
    /// Switching everything on leads to another state than the simulator has found. That one counts.
    SwitchedOnInstead,
    /// The simulator has found none.
    OnlySwitchedOn,
    /// The simulator has found it, but could not follow the circuit until it was there. So nothing confirms it.
    Unconfirmed,
}
