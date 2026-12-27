//! The text for the simulator, from circuits that are built here.

mod basis;
mod measured;
mod models;
mod old_models;
mod runs;
mod setups;
mod sources;
mod texts;
mod two_ways;
mod unchanged;

use std::sync::Arc;

use allsmith_electronics_model::{
    Calculation, Measurand, Measurement, NetName, Place, Quantity, Reading, Signal, Source, Start, Supplied, TestSetup,
    testing::{Sample, two_pins},
};
use allsmith_electronics_state::CircuitState;

/// With inductors, connectors and test points besides what the sample has.
fn parts() -> Sample {
    let mut sample = Sample::new();
    for (name, prefix) in [("L", "L"), ("Conn", "J")] {
        sample.symbols.push(Arc::new(two_pins(name, prefix)));
    }
    sample
}

fn with_values(mut sample: Sample, values: &[(&str, &str)]) -> Sample {
    for (reference, value) in values {
        let mut components = sample.circuit.components.iter_mut();
        let component = components.find(|component| component.reference == *reference).unwrap();
        Arc::make_mut(component).value = (*value).into();
    }
    sample
}

/// 1 kΩ from `VIN` to `OUT` and 1 µF from there to `GND`.
fn rc() -> Sample {
    let sample = parts().with("R", &["R1"]).with("C", &["C1"]);
    let sample = sample.connect("VIN", &[("R1", "1")]);
    let sample = sample.connect("OUT", &[("R1", "2"), ("C1", "1")]).connect("GND", &[("C1", "2")]);
    with_values(sample, &[("R1", "1k"), ("C1", "1u")])
}

fn state(sample: &Sample) -> CircuitState {
    let symbols = sample.symbols.iter().map(|symbol| (symbol.id, Arc::clone(symbol))).collect();
    let circuit = Arc::new(sample.circuit.clone());
    let netlist = allsmith_netlister::nets(&circuit, &symbols);
    let simulation_models = sample.simulation_models.iter().map(|model| (model.id, Arc::clone(model))).collect();
    CircuitState { circuit, symbols, footprints: None, simulation_models, netlist, problems: Vec::new() }
}

fn quantity(value: f64) -> Quantity {
    value.try_into().unwrap()
}

fn at(net: &str) -> Place {
    Place::Net(NetName::new(net))
}

fn supply(net: &str, volts: f64) -> Source {
    let gives = Supplied::Voltage(Signal::Constant { value: quantity(volts) });
    Source { name: "supply".into(), plus: at(net), minus: None, gives, inner_resistance: None }
}

fn measurement(of: Measurand, value: Reading) -> Measurement {
    Measurement { name: "output".into(), of, value, during: None, at_least: None, at_most: None }
}

fn voltage(plus: Place) -> Measurand {
    Measurand::Voltage { plus, minus: None }
}

/// 5 V at `VIN`, and what is left of them at `OUT` after 1 ms.
fn switched_on() -> TestSetup {
    TestSetup {
        zero: None,
        sources: vec![supply("VIN", 5.0)],
        loads: Vec::new(),
        calculation: Calculation::OverTime { duration: quantity(5e-3), start: Start::FromZero, largest_step: None },
        currents: Vec::new(),
        measurements: vec![measurement(voltage(at("OUT")), Reading::AtTime { time: quantity(1e-3) })],
        variation: None,
    }
}

fn at_rest() -> TestSetup {
    TestSetup { calculation: Calculation::AtRest, measurements: Vec::new(), ..switched_on() }
}
