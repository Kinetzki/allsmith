//! Models made of data sheet values, as the reader and the real simulator take them.

mod at_rest;
mod bench;
mod over_frequency;
mod over_time;
mod text;

use allsmith_electronics_model::DataSheet;
use serde_json::{Value, json};

fn values(given: Value) -> DataSheet {
    let values: DataSheet = serde_json::from_value(given).unwrap();
    values.check().unwrap();
    values
}

const OP_AMP_SUPPLY: f64 = 5.0;

struct OpAmp {
    bandwidth: f64,
    slew_rate: f64,
    highest: f64,
    lowest: f64,
    most: f64,
    own: f64,
}

/// A common one, a fast one and one for batteries.
const OP_AMPS: [OpAmp; 3] = [
    OpAmp { bandwidth: 1e6, slew_rate: 6e5, highest: 3.5, lowest: 0.005, most: 0.02, own: 5e-4 },
    OpAmp { bandwidth: 1e9, slew_rate: 1e9, highest: 4.9, lowest: 0.1, most: 0.05, own: 5e-3 },
    OpAmp { bandwidth: 1e4, slew_rate: 5e3, highest: 4.99, lowest: 0.01, most: 0.005, own: 1e-6 },
];

impl OpAmp {
    fn values(&self) -> DataSheet {
        values(json!({
            "kind": "op_amp",
            "gain_bandwidth": self.bandwidth,
            "slew_rate": self.slew_rate,
            "supply_voltage": OP_AMP_SUPPLY,
            "highest_output": self.highest,
            "lowest_output": self.lowest,
            "output_current": self.most,
            "supply_current": self.own,
        }))
    }
}

struct Comparator {
    output: &'static str,
    delay: f64,
    low_voltage: f64,
    low_current: f64,
    own: f64,
}

const COMPARATORS: [Comparator; 2] = [
    Comparator { output: "open_collector", delay: 1.3e-6, low_voltage: 0.25, low_current: 0.004, own: 4e-4 },
    Comparator { output: "push_pull", delay: 4.5e-9, low_voltage: 0.1, low_current: 0.002, own: 4e-3 },
];

impl Comparator {
    fn values(&self) -> DataSheet {
        values(json!({
            "kind": "comparator",
            "output": self.output,
            "delay": self.delay,
            "low_voltage": self.low_voltage,
            "low_current": self.low_current,
            "supply_current": self.own,
        }))
    }
}
