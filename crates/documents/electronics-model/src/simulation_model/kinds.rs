//! What somebody is asked for to describe a part by its data sheet (A318).

use serde::Serialize;
use serde_json::{Map, Value};
use ts_rs::TS;

use super::DataSheet;

/// For a form that knows neither kinds nor fields by itself.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct DataSheetKind {
    pub kind: &'static str,
    /// What holds for all of them, whatever their values are.
    pub hint: Option<&'static str>,
    pub pins: &'static [&'static str],
    pub fields: Vec<DataSheetField>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "simulation/")]
pub struct DataSheetField {
    pub name: &'static str,
    /// None for what is no number, and for a number that has none.
    pub unit: Option<&'static str>,
    /// What the name alone does not say.
    pub hint: Option<&'static str>,
    pub is_optional: bool,
    /// Of a common part.
    #[ts(type = "number | string | boolean")]
    pub usual: Value,
    /// Empty unless it is one of a few words.
    pub choices: &'static [&'static str],
}

impl DataSheetKind {
    fn new(kind: &'static str, fields: Vec<DataSheetField>) -> Self {
        let mut found = Self { kind, hint: None, pins: &[], fields };
        found.pins = found.usual().pins();
        found
    }

    fn hint(self, hint: &'static str) -> Self {
        Self { hint: Some(hint), ..self }
    }

    /// A common part of this kind.
    pub fn usual(&self) -> DataSheet {
        let fields = self.fields.iter().map(|field| (field.name.to_owned(), field.usual.clone()));
        let values: Map<_, _> = fields.chain([("kind".to_owned(), self.kind.into())]).collect();
        serde_json::from_value(Value::Object(values)).expect("a common part can exist")
    }
}

impl DataSheetField {
    fn new(name: &'static str, usual: impl Into<Value>) -> Self {
        Self { name, unit: None, hint: None, is_optional: false, usual: usual.into(), choices: &[] }
    }

    fn number(name: &'static str, unit: &'static str, usual: f64) -> Self {
        Self { unit: Some(unit), ..Self::new(name, usual) }
    }

    /// The first word is the usual one.
    fn choice(name: &'static str, choices: &'static [&'static str]) -> Self {
        Self { choices, ..Self::new(name, choices[0]) }
    }

    fn optional(self) -> Self {
        Self { is_optional: true, ..self }
    }

    fn hint(self, hint: &'static str) -> Self {
        Self { hint: Some(hint), ..self }
    }
}

/// All of them, with the fields in the order in which a data sheet is read.
pub fn data_sheet_kinds() -> Vec<DataSheetKind> {
    let (kind, number, choice) = (DataSheetKind::new, DataSheetField::number, DataSheetField::choice);
    vec![
        kind(
            "diode",
            vec![
                number("forward_voltage", "V", 0.72),
                number("forward_current", "A", 0.01).hint("With which the forward voltage was measured"),
                number("breakdown_voltage", "V", 100.0)
                    .optional()
                    .hint("From here on it conducts backwards. Without it, it never does"),
                number("capacitance", "F", 4e-12).optional(),
            ],
        ),
        kind(
            "zener_diode",
            vec![
                number("zener_voltage", "V", 5.1),
                number("zener_current", "A", 0.005).hint("With which the Zener voltage was measured"),
                number("zener_resistance", "Ω", 60.0)
                    .optional()
                    .hint("How much the voltage rises with the current, there"),
            ],
        ),
        kind(
            "led",
            vec![
                number("forward_voltage", "V", 2.0),
                number("forward_current", "A", 0.02).hint("With which the forward voltage was measured"),
            ],
        ),
        kind(
            "bipolar_transistor",
            vec![
                choice("polarity", &["npn", "pnp"]),
                DataSheetField::new("gain", 290.0)
                    .hint("The current of the collector is this many times that of the base"),
                number("collector_current", "A", 0.002).hint("With which gain and voltage were measured"),
                number("base_emitter_voltage", "V", 0.66).hint("Without its sign for a PNP transistor"),
            ],
        ),
        kind(
            "mosfet",
            vec![
                choice("channel", &["n", "p"]),
                number("threshold_voltage", "V", 1.1).hint("Without its sign for a P-channel transistor"),
                number("on_resistance", "Ω", 0.03),
                number("gate_voltage", "V", 4.5)
                    .hint("Between gate and source, with which the resistance was measured"),
                number("input_capacitance", "F", 6.3e-10).optional().hint("Of the gate, called Ciss"),
                number("gate_drain_charge", "C", 1.8e-9).optional().hint(
                    "Called Qgd. Without it, the transistor switches too fast, and a fast edge at its drain does not \
                     lift its gate",
                ),
                number("drain_voltage", "V", 15.0)
                    .optional()
                    .hint("With which that charge was measured, or the supply of the circuit if that is lower"),
            ],
        )
        .hint(
            "Its diode stores no charge, there is no capacitance between drain and source, and the resistance inside \
             its gate (Rg) is missing. So how far a fast edge at its drain lifts its gate is a rough estimate even \
             with the gate-drain charge: mostly too much, by up to three times, but too little where Rg is not small \
             beside the resistor at the gate",
        ),
        kind(
            "op_amp",
            vec![
                number("gain_bandwidth", "Hz", 1e6).hint("The frequency at which it no longer amplifies"),
                number("slew_rate", "V/s", 6e5).hint("How fast the output can change. 1 V/µs is 1 MV/s"),
                number("supply_voltage", "V", 5.0).hint("From V- to V+, with which the next two were measured"),
                number("highest_output", "V", 3.5).hint("The output reaches this at most, seen from V-"),
                number("lowest_output", "V", 0.005).hint("Seen from V-"),
                number("output_current", "A", 0.02).hint("That the output gives or takes up at most"),
                number("supply_current", "A", 5e-4).hint("That it takes itself"),
            ],
        ),
        kind(
            "comparator",
            vec![
                choice("output", &["open_collector", "push_pull"])
                    .hint("An open collector only pulls down, so it needs a resistor to a supply"),
                number("delay", "s", 1.3e-6).hint("Until the output follows the inputs"),
                number("low_voltage", "V", 0.25).hint("Of the output while it is low, seen from V-"),
                number("low_current", "A", 0.004).hint("That the output takes up then"),
                number("supply_current", "A", 4e-4).hint("That it takes itself"),
            ],
        ),
        kind(
            "linear_regulator",
            vec![
                number("output_voltage", "V", 3.3),
                number("dropout_voltage", "V", 1.1).hint("By how much the input has to be higher than the output"),
                number("output_current", "A", 0.8).hint("The highest one, at which the dropout voltage was measured"),
                number("supply_current", "A", 0.005).hint("That it takes itself"),
            ],
        ),
        kind("battery", vec![number("voltage", "V", 3.0), number("inner_resistance", "Ω", 15.0)]),
        kind(
            "capacitor",
            vec![
                number("capacitance", "F", 1e-4),
                number("series_resistance", "Ω", 0.2),
                number("series_inductance", "H", 5e-9).optional(),
            ],
        ),
        kind(
            "inductor",
            vec![number("inductance", "H", 1e-5), number("series_resistance", "Ω", 0.04).hint("Of the winding")],
        ),
        kind(
            "switch",
            vec![
                DataSheetField::new("is_closed", true).hint("It stays like this during a simulation"),
                number("resistance", "Ω", 0.05).hint("While it is closed"),
            ],
        ),
        kind("fuse", vec![number("resistance", "Ω", 0.1).hint("It does not blow")]),
    ]
}
