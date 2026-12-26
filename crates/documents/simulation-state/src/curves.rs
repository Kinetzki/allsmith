use std::collections::BTreeMap;

use allsmith_electronics_model::NetName;

/// What was recorded of a circuit, at the points of one run.
#[derive(Debug, Clone, PartialEq)]
pub struct Curves {
    pub axis: Axis,
    /// In volts, against the 0 V net, which is not listed.
    pub nets: BTreeMap<NetName, Values>,
    /// In amperes, into pins such as `R1.1`.
    pub currents: BTreeMap<String, Values>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Axis {
    /// There is a single point.
    AtRest,
    /// In seconds, going up in uneven steps.
    Time(Vec<f64>),
    /// In hertz, going up.
    Frequency(Vec<f64>),
}

/// One for each point of the axis.
#[derive(Debug, Clone, PartialEq)]
pub enum Values {
    Real(Vec<f64>),
    /// Real and imaginary part, as seen from the input. Over frequency only.
    Complex(Vec<[f64; 2]>),
}

impl Axis {
    pub fn points(&self) -> usize {
        match self {
            Self::AtRest => 1,
            Self::Time(points) | Self::Frequency(points) => points.len(),
        }
    }
}

impl Curves {
    /// What they take up in memory.
    pub fn bytes(&self) -> usize {
        let of_a_value = match self.axis {
            Axis::Frequency(_) => size_of::<[f64; 2]>(),
            Axis::AtRest | Axis::Time(_) => size_of::<f64>(),
        };
        self.axis.points() * (size_of::<f64>() + (self.nets.len() + self.currents.len()) * of_a_value)
    }
}
