use allsmith_electronics_model::DataSheet;
use serde_json::json;

use crate::{COMPARATORS, Comparator, OP_AMPS, OpAmp, bench::over_time, values};

/// The first time after `start` at which the voltage passes this level.
fn passes(level: f64, start: f64, times: &[f64], volts: &[f64]) -> f64 {
    let points: Vec<(f64, f64)> = times.iter().copied().zip(volts.iter().copied()).collect();
    let step = points.windows(2).find(|step| {
        let [(_, before), (time, after)] = step else { return false };
        *time > start && (before - level) * (after - level) <= 0.0 && before != after
    });
    let Some([(from, before), (to, after)]) = step else { panic!("it does not pass {level} V after {start} s") };
    from + (level - before) / (after - before) * (to - from)
}

#[track_caller]
fn assert_met(found: f64, expected: f64) {
    assert!((found / expected - 1.0).abs() <= 0.05, "{found} instead of {expected}");
}

#[test]
fn t_makemodel_02_the_slew_rate_of_op_amps() {
    for op_amp in OP_AMPS {
        let OpAmp { slew_rate, .. } = op_amp;
        let unit = 2.0 / slew_rate;
        let edge = unit / 1e3;
        let input = format!("pulse(0.5 2.5 {unit:e} {edge:e} {edge:e} {:e} {:e})", 5.0 * unit, 20.0 * unit);
        let circuit = format!("v1 s 0 5\nv2 a 0 {input}\nx1 a n1 s 0 n1 part\nr1 n1 0 10k");
        let (times, nets) = over_time(&op_amp.values(), &circuit, 1, &format!("{:e} {:e}", unit / 50.0, 12.0 * unit));
        let at = |level: f64, start: f64| passes(level, start * unit, &times, &nets[0]);
        assert_met(0.8 / (at(1.9, 1.0) - at(1.1, 1.0)), slew_rate);
        assert_met(0.8 / (at(1.1, 6.0) - at(1.9, 6.0)), slew_rate);
    }
}

#[test]
fn t_makemodel_02_the_delay_of_comparators() {
    for comparator in COMPARATORS {
        let Comparator { output, delay, .. } = comparator;
        let edge = delay / 1e3;
        let input = format!("pulse(0.9 1.1 {:e} {edge:e} {edge:e} {:e} 1)", 10.0 * delay, 10.0 * delay);
        let load = if output == "push_pull" { "r1 n1 0 10k" } else { "r1 n1 s 1k" };
        let circuit = format!("v1 s 0 5\nv2 a 0 {input}\nv3 b 0 1\nx1 a b s 0 n1 part\n{load}");
        let (times, nets) =
            over_time(&comparator.values(), &circuit, 1, &format!("{:e} {:e}", delay / 50.0, 30.0 * delay));
        for edge in [10.0, 20.0] {
            assert_met(passes(2.5, edge * delay, &times, &nets[0]) - edge * delay, delay);
        }
    }
}

const INPUT_CAPACITANCE: f64 = 8.77e-9;
const GATE_DRAIN_CHARGE: f64 = 21e-9;
/// With which that charge is measured.
const DRAIN_VOLTAGE: f64 = 20.0;

/// One for motors, with the values of a CSD18510Q5B.
fn mosfet(channel: &str, gate_drain_charge: Option<f64>) -> DataSheet {
    values(json!({
        "kind": "mosfet",
        "channel": channel,
        "threshold_voltage": 1.7,
        "on_resistance": 0.00079,
        "gate_voltage": 10,
        "input_capacitance": INPUT_CAPACITANCE,
        "gate_drain_charge": gate_drain_charge,
        "drain_voltage": gate_drain_charge.map(|_| DRAIN_VOLTAGE),
    }))
}

#[test]
fn t_makemodel_06_a_fast_edge_at_the_drain_lifts_the_gate() {
    let (volts, edge, ohms) = (25.0, 1e-7, 10.0);
    for (channel, sign) in [("n", 1.0), ("p", -1.0)] {
        let circuit =
            format!("v1 d 0 pulse(0 {} 1u {edge:e} {edge:e} 1u)\nx1 d n1 0 part\nr1 n1 0 {ohms}", sign * volts);
        let highest = |charge: Option<f64>| {
            let (_, nets) = over_time(&mosfet(channel, charge), &circuit, 1, "1n 1.5u");
            nets[0].iter().map(|gate| sign * gate).fold(0.0, f64::max)
        };
        // The edge drives a steady current through the resistor, once the gate is charged.
        let amps = GATE_DRAIN_CHARGE / DRAIN_VOLTAGE * volts / edge;
        assert_met(highest(Some(GATE_DRAIN_CHARGE)), amps * ohms * -(-edge / (ohms * INPUT_CAPACITANCE)).exp_m1());
        assert!(highest(None) < 1e-6);
    }
}

/// The current of the load has nowhere else to go, so the gate keeps its voltage until the drain has come down.
#[test]
fn t_makemodel_06_the_drain_comes_down_as_fast_as_the_gate_gets_its_charge() {
    let amps = 0.01;
    for (channel, sign, clamp) in [("n", 1.0, "n1 s"), ("p", -1.0, "s n1")] {
        let circuit = format!(
            "\
v1 s 0 {}
i1 s n1 {}
d1 {clamp} clamp
.model clamp d
x1 n1 g 0 part
i2 0 g pulse(0 {} 1u 1n 1n 1)
r1 g 0 1e9",
            sign * DRAIN_VOLTAGE,
            sign * 10.0,
            sign * amps,
        );
        let (times, nets) = over_time(&mosfet(channel, Some(GATE_DRAIN_CHARGE)), &circuit, 1, "5n 8u");
        let at = |part: f64| passes(sign * part * DRAIN_VOLTAGE, 1e-6, &times, &nets[0]);
        assert_met((at(0.1) - at(0.9)) * amps / 0.8, GATE_DRAIN_CHARGE);
    }
}

/// With a coil in its supply, as every board has it.
#[test]
fn t_makemodel_06_a_half_bridge_runs_to_its_end() {
    let circuit = "\
v1 e 0 28
l1 e s 10n
r1 e s 50
x1 s a n1 part
x2 n1 b 0 part
v2 c n1 pulse(0 10 1.1u 10n 10n 0.8u 2u)
r2 c a 5
v3 f 0 pulse(10 0 1u 10n 10n 1u 2u)
r3 f b 5
i1 n1 0 50";
    let (times, nets) = over_time(&mosfet("n", Some(GATE_DRAIN_CHARGE)), circuit, 1, "1n 7u");
    assert!(*times.last().unwrap() > 6.999e-6, "{:?}", times.last());
    let output = |time: f64| nets[0][times.iter().position(|reached| *reached >= time).unwrap()];
    for begins in [0.0, 2e-6, 4e-6] {
        assert_met(output(begins + 1.8e-6), 28.0 - 50.0 * 0.00079);
        assert_met(output(begins + 2.9e-6), -50.0 * 0.00079);
    }
}

/// Before the mains changes its direction all four block, and only their leakage holds the nets of the source.
#[test]
fn t_makemodel_05_a_rectifier_in_which_all_diodes_block() {
    let circuit = "\
v1 s n1 sin(0 17 50)
r1 s n2 0.5
x1 n1 n3 part
x2 n2 n3 part
x3 0 n1 part
x4 0 n2 part
c1 n3 0 1m
r2 n3 0 27";
    let kinds = [("diode", 0.93, 1.0), ("diode", 0.3, 1.0), ("diode", 1.1, 10.0), ("led", 1.6, 0.1), ("led", 3.0, 1.0)];
    for (kind, volts, amps) in kinds {
        let diode = values(json!({ "kind": kind, "forward_voltage": volts, "forward_current": amps }));
        for start in ["", " uic"] {
            let (times, nets) = over_time(&diode, circuit, 3, &format!("100u 0.1 0 100u{start}"));
            let filled = times.iter().position(|time| *time > 0.04).unwrap();
            let lowest = nets[2][filled..].iter().copied().fold(f64::INFINITY, f64::min);
            let highest = nets[2][filled..].iter().copied().fold(0.0, f64::max);
            assert!(highest < 17.0 - volts && lowest > 0.7 * highest, "{kind} {volts}: {lowest} to {highest}");
        }
    }
}

/// Its two op-amps would stay at 0 V if they had no offset at all.
#[test]
fn t_makemodel_05_an_oscillator_that_is_perfectly_balanced() {
    let circuit = "\
v1 s 0 12
v2 t 0 -12
x1 0 m s t n1 part
r1 n2 m 10k
c1 m n1 10n
x2 p 0 s t n2 part
r2 n1 p 10k
r3 n2 p 20k";
    let (_, nets) = over_time(&OP_AMPS[0].values(), circuit, 2, "5u 20m uic");
    let periods = nets[1].windows(2).filter(|step| step[0] < 0.0 && step[1] >= 0.0).count();
    assert!((60..90).contains(&periods), "{periods}");
}

/// Two transistors that switch one another off in turn.
#[test]
fn t_makemodel_05_a_flasher_with_few_steps() {
    let transistor = values(json!({
        "kind": "bipolar_transistor",
        "polarity": "npn",
        "gain": 290,
        "collector_current": 0.002,
        "base_emitter_voltage": 0.66,
    }));
    let circuit = "\
v1 s 0 5
x1 n1 b1 0 part
x2 n2 b2 0 part
r1 s n1 330
r2 s n2 330
r3 s b1 47k
r4 s b2 47k
c1 n1 b2 1u ic=0
c2 n2 b1 1u ic=1";
    let (times, nets) = over_time(&transistor, circuit, 2, "100u 1 0 100u uic");
    let periods = nets[0].windows(2).filter(|step| step[0] < 2.5 && step[1] >= 2.5).count();
    assert!((12..20).contains(&periods), "{periods}");
    assert!(times.len() < 50_000, "{}", times.len());
}
