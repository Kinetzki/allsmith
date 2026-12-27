use std::collections::BTreeMap;

/// Those of all nets at the end of a simulation, by their names in the simulator's language. The nets inside models are
/// there, too, so another simulation can begin where this one has ended.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Voltages(pub BTreeMap<String, f64>);
