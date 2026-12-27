use serde_json::json;

use crate::{COMPARATORS, Comparator, OP_AMP_SUPPLY, OP_AMPS, OpAmp, bench::Bench, values};

#[test]
fn t_makemodel_02_diodes() {
    let mut bench = Bench::default();
    for (volts, amps, breakdown) in [(0.72, 0.01, 100.0), (1.1, 1.0, 1000.0), (0.3, 1.0, 40.0)] {
        let diode = values(json!({
            "kind": "diode", "forward_voltage": volts, "forward_current": amps, "breakdown_voltage": breakdown,
        }));
        bench.expect(volts, &diode, &format!("i1@ 0 n@ {amps}\nx1@ n@ 0 part"));
        bench.expect(breakdown, &diode, &format!("i1@ 0 n@ {}\nx1@ 0 n@ part", 0.01 * amps));
        // Just before that it blocks, so that nothing falls across the resistor.
        let (before, ohms) = (0.9 * breakdown, breakdown / amps);
        bench.expect(before, &diode, &format!("v1@ a@ 0 {before}\nr1@ a@ n@ {ohms}\nx1@ 0 n@ part"));
    }
    for (volts, amps) in [(2.0, 0.02), (3.2, 0.02), (12.0, 0.005)] {
        let led = values(json!({"kind": "led", "forward_voltage": volts, "forward_current": amps}));
        bench.expect(volts, &led, &format!("i1@ 0 n@ {amps}\nx1@ n@ 0 part"));
    }
    bench.measure_at_rest();
}

#[test]
fn t_makemodel_02_zener_diodes() {
    let mut bench = Bench::default();
    for (volts, amps, ohms) in [
        (5.1, 0.005, Some(60.0)),
        (5.1, 0.005, None),
        (2.4, 0.005, Some(100.0)),
        // Hardly more than a resistor.
        (2.4, 0.005, Some(479.0)),
        (200.0, 0.002, Some(1500.0)),
        (3.3, 0.1, Some(2.0)),
        (1.8, 5e-5, None),
    ] {
        let zener = values(json!({
            "kind": "zener_diode", "zener_voltage": volts, "zener_current": amps, "zener_resistance": ohms,
        }));
        bench.expect(volts, &zener, &format!("i1@ 0 n@ {amps}\nx1@ 0 n@ part"));
        if let Some(ohms) = ohms {
            let (above, below, per_amp) = (1.001 * amps, 0.999 * amps, 1.0 / (0.002 * amps));
            let two = format!("i1@ 0 a@ {above}\nx1@ 0 a@ part\ni2@ 0 b@ {below}\nx2@ 0 b@ part");
            bench.expect(ohms, &zener, &format!("{two}\ne1@ n@ 0 a@ b@ {per_amp}"));
        }
    }
    bench.measure_at_rest();
}

#[test]
fn t_makemodel_02_bipolar_transistors() {
    let mut bench = Bench::default();
    for (polarity, sign, gain, amps, volts) in [
        ("npn", 1.0, 290.0, 0.002, 0.66),
        ("pnp", -1.0, 200.0, 0.002, 0.65),
        ("npn", 1.0, 40.0, 3.0, 1.8),
        ("npn", 1.0, 5000.0, 0.01, 1.4),
        ("pnp", -1.0, 1000.0, 5.0, 2.8),
    ] {
        let transistor = values(json!({
            "kind": "bipolar_transistor",
            "polarity": polarity,
            "gain": gain,
            "collector_current": amps,
            "base_emitter_voltage": volts,
        }));
        let circuit = format!("v1@ c@ 0 {}\ni1@ 0 b@ {}\nx1@ c@ b@ 0 part\n", 5.0 * sign, sign * amps / gain);
        bench.expect(amps, &transistor, &format!("{circuit}h1@ n@ 0 v1@ {}", -sign));
        bench.expect(volts, &transistor, &format!("{circuit}e1@ n@ 0 b@ 0 {sign}"));
    }
    bench.measure_at_rest();
}

#[test]
fn t_makemodel_02_mosfets() {
    let mut bench = Bench::default();
    for (channel, sign, threshold, ohms, gate) in [
        ("n", 1.0, 1.1, 0.03, 4.5),
        ("p", -1.0, 1.6, 0.065, 4.5),
        ("n", 1.0, 2.1, 5.0, 10.0),
        ("n", 1.0, 3.0, 0.0044, 10.0),
        ("n", 1.0, 1.0, 1000.0, 5.0),
    ] {
        let transistor = values(json!({
            "kind": "mosfet",
            "channel": channel,
            "threshold_voltage": threshold,
            "on_resistance": ohms,
            "gate_voltage": gate,
        }));
        let amps = 0.02 * (gate - threshold) / ohms;
        let on = format!("v1@ g@ 0 {}\ni1@ 0 d@ {}\nx1@ d@ g@ 0 part", sign * gate, sign * amps);
        bench.expect(ohms, &transistor, &format!("{on}\ne1@ n@ 0 d@ 0 {}", sign / amps));
        let amps = f64::min(250e-6, 0.01 * (gate - threshold) / ohms);
        let begins = format!("i1@ 0 d@ {}\nx1@ d@ d@ 0 part", sign * amps);
        bench.expect(threshold, &transistor, &format!("{begins}\ne1@ n@ 0 d@ 0 {sign}"));
    }
    bench.measure_at_rest();
}

/// With a small resistance, because that makes it hard to find a solution.
#[test]
fn t_makemodel_02_mosfets_that_are_off() {
    let mut bench = Bench::default();
    for (channel, sign) in [("n", 1.0), ("p", -1.0)] {
        let transistor = values(json!({
            "kind": "mosfet",
            "channel": channel,
            "threshold_voltage": 3,
            "on_resistance": 0.001,
            "gate_voltage": 10,
        }));
        let supplied = format!("v1@ s@ 0 {}\n", 24.0 * sign);
        bench.expect(24.0 * sign, &transistor, &format!("{supplied}x1@ n@ s@ s@ part"));
        bench.expect(12.0 * sign, &transistor, &format!("{supplied}x1@ s@ n@ n@ part\nx2@ n@ 0 0 part"));
    }
    bench.measure_at_rest();
}

#[test]
fn t_makemodel_02_op_amps() {
    let mut bench = Bench::default();
    for op_amp in OP_AMPS {
        let part = op_amp.values();
        let OpAmp { highest, lowest, most, own, .. } = op_amp;
        let supplied = format!("v1@ s@ 0 {OP_AMP_SUPPLY}\nv2@ a@ 0 1\n");
        bench.expect(highest, &part, &format!("{supplied}x1@ a@ 0 s@ 0 n@ part"));
        bench.expect(lowest, &part, &format!("{supplied}x1@ 0 a@ s@ 0 n@ part"));
        bench.expect(most, &part, &format!("{supplied}x1@ a@ 0 s@ 0 o@ part\nv3@ o@ 0 2\nh1@ n@ 0 v3@ 1"));
        bench.expect(most, &part, &format!("{supplied}x1@ 0 a@ s@ 0 o@ part\nv3@ o@ 0 2\nh1@ n@ 0 v3@ -1"));
        bench.expect(own, &part, &format!("{supplied}x1@ a@ o@ s@ 0 o@ part\nh1@ n@ 0 v1@ -1"));
        // The current of a load comes from the supply.
        bench.expect(own + 1e-3, &part, &format!("{supplied}x1@ a@ o@ s@ 0 o@ part\nr1@ o@ 0 1k\nh1@ n@ 0 v1@ -1"));
        bench.expect(1.0, &part, &format!("{supplied}x1@ a@ n@ s@ 0 n@ part\nr1@ n@ 0 1k"));
    }
    bench.measure_at_rest();
}

#[test]
fn t_makemodel_02_comparators() {
    let mut bench = Bench::default();
    for comparator in COMPARATORS {
        let part = comparator.values();
        let Comparator { output, low_voltage, low_current, own, .. } = comparator;
        let supplied = "v1@ s@ 0 5\nv2@ a@ 0 1\n";
        let low = format!("{supplied}x1@ 0 a@ s@ 0 n@ part");
        let high = format!("{supplied}x1@ a@ 0 s@ 0 n@ part");
        bench.expect(low_voltage, &part, &format!("{low}\ni1@ 0 n@ {low_current}"));
        if output == "push_pull" {
            bench.expect(5.0 - low_voltage, &part, &format!("{high}\ni1@ n@ 0 {low_current}"));
        } else {
            bench.expect(12.0, &part, &format!("{high}\nr1@ n@ b@ 10k\nv3@ b@ 0 12"));
        }
        bench.expect(own, &part, &format!("{supplied}x1@ 0 a@ s@ 0 o@ part\nh1@ n@ 0 v1@ -1"));
    }
    bench.measure_at_rest();
}

#[test]
fn t_makemodel_02_linear_regulators() {
    let mut bench = Bench::default();
    for (volts, dropout, most, own) in [(3.3, 1.1, 0.8, 0.005), (5.0, 2.0, 1.0, 0.005), (1.8, 0.28, 0.15, 8.5e-4)] {
        let regulator = values(json!({
            "kind": "linear_regulator",
            "output_voltage": volts,
            "dropout_voltage": dropout,
            "output_current": most,
            "supply_current": own,
        }));
        let supplied = format!("v1@ s@ 0 {}\nx1@ s@ 0", volts + dropout + 1.0);
        bench.expect(volts, &regulator, &format!("{supplied} n@ part"));
        bench.expect(volts, &regulator, &format!("{supplied} n@ part\ni1@ n@ 0 {most}"));
        bench.expect(most, &regulator, &format!("{supplied} o@ part\nv2@ o@ 0 0\nh1@ n@ 0 v2@ 1"));
        bench.expect(own, &regulator, &format!("{supplied} o@ part\nh1@ n@ 0 v1@ -1"));
        bench.expect(own + most, &regulator, &format!("{supplied} o@ part\ni1@ o@ 0 {most}\nh1@ n@ 0 v1@ -1"));
        let too_low = format!("v1@ s@ 0 {}\nx1@ s@ 0 o@ part", volts + 0.5 * dropout);
        bench.expect(dropout, &regulator, &format!("{too_low}\ni1@ o@ 0 {most}\ne1@ n@ 0 s@ o@ 1"));
    }
    bench.measure_at_rest();
}

#[test]
fn t_makemodel_02_batteries_coils_switches_and_fuses() {
    let mut bench = Bench::default();
    let battery = values(json!({"kind": "battery", "voltage": 3, "inner_resistance": 15}));
    bench.expect(3.0, &battery, "x1@ n@ 0 part");
    bench.expect(1.5, &battery, "x1@ n@ 0 part\ni1@ n@ 0 0.1");
    let ideal = values(json!({"kind": "battery", "voltage": 1.5, "inner_resistance": 0}));
    bench.expect(1.5, &ideal, "x1@ n@ 0 part\ni1@ n@ 0 10");
    for (part, ohms) in [
        (json!({"kind": "inductor", "inductance": 1e-5, "series_resistance": 0.04}), 0.04),
        (json!({"kind": "switch", "is_closed": true, "resistance": 0.05}), 0.05),
        (json!({"kind": "switch", "is_closed": true, "resistance": 0}), 0.001),
        (json!({"kind": "fuse", "resistance": 0.0005}), 0.0005),
    ] {
        bench.expect(ohms, &values(part), "i1@ 0 n@ 1\nx1@ n@ 0 part");
    }
    let open = values(json!({"kind": "switch", "is_closed": false, "resistance": 0.05}));
    bench.expect(1.0, &open, "i1@ 0 n@ 1p\nx1@ n@ 0 part");
    bench.measure_at_rest();
}
