//! What comes out of a file.

use std::{collections::BTreeMap, fmt};

use crate::{LeftOut, Refused};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ModelFile {
    pub models: Vec<Model>,
    /// Models and statements that cannot be used.
    pub refused: Vec<Refused>,
    /// Statements that only matter to whoever simulates the file by itself.
    pub left_out: Vec<LeftOut>,
}

/// Always a part with pins, also when the file has nothing but a `.model`.
#[derive(Debug, Clone, PartialEq)]
pub struct Model {
    pub name: String,
    pub kind: ModelKind,
    /// The order counts.
    pub pins: Vec<String>,
    /// Begins with its `.subckt`. All that it uses stands behind that.
    pub lines: Vec<String>,
    /// Values that it uses and the file does not define (A352). Whoever uses it has to define them around its lines.
    pub needs: Vec<String>,
    /// Values that whoever uses it can set, each with the text of its usual value.
    pub presets: BTreeMap<String, String>,
    /// Whether another model of the file uses it, also one that was refused.
    pub is_used_by_others: bool,
    /// The comments of the file that stand at it, to be shown to somebody who has to know which pin is which.
    pub notes: Vec<String>,
}

/// All but the first have the pins in the order in which the reader gives them to a `.model`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModelKind {
    Part,
    Diode,
    Npn,
    Pnp,
    Nmos,
    Pmos,
    Njf,
    Pjf,
    Resistor,
    Capacitor,
    Inductor,
    Switch,
    CurrentSwitch,
}

impl fmt::Display for ModelKind {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str(match self {
            Self::Part => "part",
            Self::Diode => "diode",
            Self::Npn => "NPN transistor",
            Self::Pnp => "PNP transistor",
            Self::Nmos => "n-channel MOSFET",
            Self::Pmos => "p-channel MOSFET",
            Self::Njf => "n-channel JFET",
            Self::Pjf => "p-channel JFET",
            Self::Resistor => "resistor",
            Self::Capacitor => "capacitor",
            Self::Inductor => "inductor",
            Self::Switch => "switch",
            Self::CurrentSwitch => "switch worked by a current",
        })
    }
}
