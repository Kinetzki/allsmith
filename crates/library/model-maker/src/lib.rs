//! Turns values of a data sheet into the text of a simulation model (A318).
//!
//! A data sheet says how a part behaves at one point, and there the model meets it. Elsewhere it behaves as such parts
//! usually do. It has nothing that would only make it harder for the simulator to find a solution.

mod amplifiers;
mod device;
mod diodes;
mod passive;
mod supplies;
mod transistors;

use allsmith_electronics_model::{DataSheet, Quantity};

/// A part with the pins of the values, in their order. `DataSheet::check` has to accept the values.
pub fn lines(values: &DataSheet) -> Vec<String> {
    let given = Quantity::get;
    let (name, inside) = match *values {
        DataSheet::Diode { forward_voltage, forward_current, breakdown_voltage, capacitance } => {
            let forward = [forward_voltage, forward_current].map(given);
            ("diode", diodes::diode(forward, breakdown_voltage.map(given), capacitance.map(given)))
        }
        DataSheet::ZenerDiode { zener_voltage, zener_current, zener_resistance } => {
            let reverse = [zener_voltage, zener_current].map(given);
            ("zener_diode", diodes::zener_diode(reverse, zener_resistance.map(given)))
        }
        DataSheet::Led { forward_voltage, forward_current } => {
            ("led", diodes::led([forward_voltage, forward_current].map(given)))
        }
        DataSheet::BipolarTransistor { polarity, gain, collector_current, base_emitter_voltage } => {
            let values = [gain, collector_current, base_emitter_voltage].map(given);
            ("bipolar_transistor", transistors::bipolar(polarity, values))
        }
        DataSheet::Mosfet {
            channel,
            threshold_voltage,
            on_resistance,
            gate_voltage,
            input_capacitance,
            gate_drain_charge,
            drain_voltage,
        } => {
            let values = [threshold_voltage, on_resistance, gate_voltage].map(given);
            let to_drain = gate_drain_charge.zip(drain_voltage).map(|(charge, voltage)| charge.get() / voltage.get());
            let of_gate = input_capacitance.map(|whole| [whole.get(), to_drain.unwrap_or(0.0)]);
            ("mosfet", transistors::mosfet(channel, values, of_gate))
        }
        DataSheet::OpAmp {
            gain_bandwidth,
            slew_rate,
            supply_voltage,
            highest_output,
            lowest_output,
            output_current,
            supply_current,
        } => {
            let output = [supply_voltage, highest_output, lowest_output, output_current].map(given);
            ("op_amp", amplifiers::op_amp([gain_bandwidth, slew_rate].map(given), output, supply_current.get()))
        }
        DataSheet::Comparator { output, delay, low_voltage, low_current, supply_current } => {
            let low = [low_voltage, low_current].map(given);
            ("comparator", amplifiers::comparator(output, delay.get(), low, supply_current.get()))
        }
        DataSheet::LinearRegulator { output_voltage, dropout_voltage, output_current, supply_current } => {
            let values = [output_voltage, dropout_voltage, output_current, supply_current].map(given);
            ("linear_regulator", supplies::linear_regulator(values))
        }
        DataSheet::Battery { voltage, inner_resistance } => {
            ("battery", supplies::battery([voltage, inner_resistance].map(given)))
        }
        DataSheet::Capacitor { capacitance, series_resistance, series_inductance } => {
            let losses = [Some(series_resistance), series_inductance].map(|loss| loss.map_or(0.0, given));
            ("capacitor", passive::capacitor(capacitance.get(), losses))
        }
        DataSheet::Inductor { inductance, series_resistance } => {
            ("inductor", passive::inductor([inductance, series_resistance].map(given)))
        }
        DataSheet::Switch { is_closed: false, resistance: _ } => ("switch", passive::open()),
        DataSheet::Switch { is_closed: true, resistance } => ("switch", passive::contact(resistance.get())),
        DataSheet::Fuse { resistance } => ("fuse", passive::contact(resistance.get())),
    };
    let head = format!(".subckt {name} {}", values.pins().join(" "));
    [vec![head], inside, vec![format!(".ends {name}")]].concat()
}
