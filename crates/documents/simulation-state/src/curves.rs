use std::collections::BTreeMap;

use allsmith_electronics_model::NetName;

/// The voltages of the nets of a circuit, at the points of one run.
#[derive(Debug, Clone, PartialEq)]
pub struct Curves {
    pub axis: Axis,
    /// Against the 0 V net, which is not listed.
    pub nets: BTreeMap<NetName, Voltages>,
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
pub enum Voltages {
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
