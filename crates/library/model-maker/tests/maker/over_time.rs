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
