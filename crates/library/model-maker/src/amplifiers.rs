//! Op-amps and comparators.
//!
//! Their outputs are voltages that depend on the current, or resistances. With a current that depends on the voltage, as
//! inside real ones, the simulator often finds no solution.

use std::f64::consts::{LN_2, PI};

use allsmith_electronics_model::OutputStage;

/// Between the inputs, as every real one has some. Without it, an oscillator that is perfectly balanced never starts.
const OFFSET: f64 = 1e-6;

const OP_AMP_GAIN: f64 = 1e5;

/// Volts at the output of an op-amp that its highest current costs, before it corrects them.
const OUTPUT_DROP: f64 = 0.1;

/// Volts beyond the range of the output that stop the inside of an op-amp. So it comes back without delay.
const STOP_WITHIN: f64 = 0.01;

const COMPARATOR_GAIN: f64 = 1e4;

/// Its inside charges a capacitor. The output follows once that has got from one end to the middle, and lets go of one
/// supply before it takes the other.
const SWITCHING: f64 = 50.0;

/// So that its output has a voltage also when nothing is connected.
const OPEN_OUTPUT: f64 = 1e9;

/// `output` are the supply voltage, the highest and the lowest output that belong to it, and the highest current.
///
/// The inside charges a capacitor. How fast that goes at most is the slew rate, and the gain ends where it no longer
/// can follow.
pub fn op_amp([bandwidth, slew_rate]: [f64; 2], output: [f64; 4], own_current: f64) -> Vec<String> {
    let [supply, highest, lowest, most] = output;
    let capacitance = 1e-9;
    let charging = slew_rate * capacitance;
    let steepness = 2.0 * PI * bandwidth * capacitance;
    let top = format!("max(V(V+)-{:e},V(V-))", supply - highest);
    let bottom = format!("min(V(V-)+{lowest:e},{top})");
    let input = format!("{charging:e}*tanh((V(IN+,IN-)+{OFFSET:e})*{:e})", steepness / charging);
    let limit = format!("max(I(Vout)-{most:e},0)+min(I(Vout)+{most:e},0)");
    vec![
        format!("Bin 0 inner I={{{input}-V(inner,wanted)*{:e}}}", charging / STOP_WITHIN),
        format!("Cinner inner 0 {capacitance:e}"),
        format!("Rinner inner 0 {:e}", OP_AMP_GAIN / steepness),
        format!("Bwanted wanted 0 V={{min(max(V(inner),{bottom}),{top})}}"),
        format!("Bout driven 0 V={{V(wanted)-({limit})*{:e}}}", 100.0 * supply / most),
        "Vout driven behind 0".to_owned(),
        format!("Rout behind OUT {:e}", OUTPUT_DROP / most),
        "Bsource V+ 0 I={max(I(Vout),0)}".to_owned(),
        "Bsink 0 V- I={max(-I(Vout),0)}".to_owned(),
        format!("Bown V+ V- I={{{own_current:e}*min(max(V(V+,V-)*{:e},0),1)}}", 1.0 / supply),
    ]
}

/// `low` are a voltage and the current with which the output has it.
pub fn comparator(output: OutputStage, delay: f64, low: [f64; 2], own_current: f64) -> Vec<String> {
    let [voltage, current] = low;
    // Below 1 V of supply it does nothing any more.
    let on = "min(max(V(V+,V-),0),1)";
    let conductance = current / voltage;
    let past_middle = SWITCHING / 2.0 - 0.5;
    let resistance = 1e3;
    let mut lines = vec![
        format!("Bin wanted 0 V={{0.5+0.5*tanh((V(IN+,IN-)+{OFFSET:e})*{COMPARATOR_GAIN:e})}}"),
        format!("Rinner wanted inner {resistance:e}"),
        format!("Cinner inner 0 {:e}", delay / LN_2 / resistance),
        format!(
            "Blow OUT V- I={{V(OUT,V-)*{conductance:e}*{on}*min(max({:e}-{SWITCHING:e}*V(inner),0),1)}}",
            past_middle + 1.0
        ),
    ];
    if output == OutputStage::PushPull {
        lines.push(format!(
            "Bhigh V+ OUT I={{V(V+,OUT)*{conductance:e}*{on}*min(max({SWITCHING:e}*V(inner)-{past_middle:e},0),1)}}"
        ));
    }
    lines.extend([format!("Rout OUT V- {OPEN_OUTPUT:e}"), format!("Bown V+ V- I={{{own_current:e}*{on}}}")]);
    lines
}
