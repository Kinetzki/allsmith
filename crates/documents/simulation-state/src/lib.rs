//! What a simulation of a circuit found out, and what that rests on.

mod asked;
mod at_rest;
mod basis;
mod changes;
mod curves;
mod measured;
mod names;
mod role;
mod spread;
mod voltages;

pub use asked::{Asked, PinAt, Subject};
pub use at_rest::AtRest;
pub use basis::{Basis, LeftOut, OldModel, PartInBasis, UsedModel, WhyLeftOut};
pub use changes::{Changes, PartValue};
pub use curves::{Axis, Curves, Values};
pub use measured::{Measured, NoValue, Outcome, Unit, rounded};
pub use names::{Named, Names, ZERO};
pub use role::{Role, SimulatedPart};
pub use spread::{AtValue, ChangedValue, FoundIn, Influence, Spread, Tolerated, UnreadTolerance, Varied};
pub use voltages::Voltages;
