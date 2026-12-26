use allsmith_electronics_model::{Measurement, NetName};

/// A measurement of the test setup, with its places found in the circuit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Asked {
    pub measurement: Measurement,
    pub subject: Subject,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Voltage {
        plus: NetName,
        minus: NetName,
    },
    /// Into this pin.
    Current(PinAt),
    /// Taken up through all these pins of a component together.
    Power(Vec<PinAt>),
    /// It is asked about a component that the simulation does without.
    NotSimulated,
}

/// A pin whose current is recorded.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PinAt {
    /// Such as `R1.1`.
    pub pin: String,
    /// None when nothing is connected to it.
    pub net: Option<NetName>,
}
