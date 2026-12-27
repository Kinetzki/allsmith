use std::f64::consts::TAU;

use serde_json::json;

use crate::{OP_AMPS, bench::Bench, values};

/// One ampere of each frequency, so the volts are ohms.
const INTO_PINS: &str = "i1@ 0 n@ dc 0 ac 1\nr1@ n@ 0 1e12\n";

#[test]
fn t_makemodel_02_capacitances_and_inductances() {
    let mut bench = Bench::default();
    let two_pins = format!("{INTO_PINS}x1@ n@ 0 part");
    let of_capacitance = |frequency: f64, farads: f64| 1.0 / (TAU * frequency * farads);
    let diode = values(json!({
        "kind": "diode", "forward_voltage": 0.72, "forward_current": 0.01, "capacitance": 4e-12,
    }));
    bench.expect_at(1e6, of_capacitance(1e6, 4e-12), &diode, &two_pins);
    let mut mosfet = json!({
        "kind": "mosfet",
        "channel": "n",
        "threshold_voltage": 1.1,
        "on_resistance": 0.03,
        "gate_voltage": 4.5,
        "input_capacitance": 6.3e-10,
    });
    let gate = format!("{INTO_PINS}x1@ 0 n@ 0 part");
    bench.expect_at(1e6, of_capacitance(1e6, 6.3e-10), &values(mosfet.clone()), &gate);
    (mosfet["gate_drain_charge"], mosfet["drain_voltage"]) = (json!(1.8e-9), json!(15));
    let mosfet = values(mosfet);
    bench.expect_at(1e6, of_capacitance(1e6, 6.3e-10), &mosfet, &gate);
    bench.expect_at(1e6, of_capacitance(1e6, 1.8e-9 / 15.0), &mosfet, &format!("{INTO_PINS}x1@ n@ 0 0 part"));
    let capacitor = values(json!({
        "kind": "capacitor", "capacitance": 1e-4, "series_resistance": 0.2, "series_inductance": 5e-9,
    }));
    bench.expect_at(1e2, of_capacitance(1e2, 1e-4), &capacitor, &two_pins);
    bench.expect_at(1e5, 0.2, &capacitor, &two_pins);
    bench.expect_at(1e9, TAU * 1e9 * 5e-9, &capacitor, &two_pins);
    let plain = values(json!({"kind": "capacitor", "capacitance": 1e-7, "series_resistance": 0}));
    bench.expect_at(1e9, of_capacitance(1e9, 1e-7), &plain, &two_pins);
    let inductor = values(json!({"kind": "inductor", "inductance": 1e-5, "series_resistance": 0.04}));
    bench.expect_at(1e6, TAU * 1e6 * 1e-5, &inductor, &two_pins);
    bench.measure_over_frequency();
}

/// At rest the output is led back to the input, but no other frequency is.
#[test]
fn t_makemodel_02_the_gain_of_op_amps() {
    let mut bench = Bench::default();
    for op_amp in OP_AMPS {
        let supplied = "v1@ s@ 0 2.5\nv2@ t@ 0 -2.5\nv3@ a@ 0 dc 0 ac 1\nl1@ n@ b@ 1e9\nc1@ b@ 0 1e3";
        for gain in [1.0, 100.0] {
            let circuit = format!("{supplied}\nx1@ a@ b@ s@ t@ n@ part");
            bench.expect_at(op_amp.bandwidth / gain, gain, &op_amp.values(), &circuit);
        }
    }
    bench.measure_over_frequency();
}
