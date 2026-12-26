//! What is recorded for the measurements of the test setup.

use std::collections::BTreeMap;

use allsmith_doc_checks::DocError;
use allsmith_electronics_model::{Measurand, TestSetup};
use allsmith_electronics_state::{CircuitState, NetPin};
use allsmith_simulation_state::{Asked, PinAt, Subject};

use crate::{
    nets::Nets,
    parts::{Element, Parts},
    pins,
};

/// Pins whose current is recorded.
#[derive(Default)]
pub struct Probes {
    names: Vec<String>,
    places: BTreeMap<NetPin, usize>,
}

impl Probes {
    pub fn count(&self) -> usize {
        self.names.len()
    }

    pub fn into_names(self) -> Vec<String> {
        self.names
    }

    /// Its place among them.
    pub fn at(&self, pin: &NetPin) -> Option<usize> {
        self.places.get(pin).copied()
    }

    fn add(&mut self, name: &str, pin: &NetPin) {
        if self.at(pin).is_none() {
            self.places.insert(pin.clone(), self.names.len());
            self.names.push(name.to_owned());
        }
    }
}

/// Finds the places of all measurements in the circuit, and the pins whose current they need.
pub fn find(
    state: &CircuitState,
    setup: &TestSetup,
    nets: &Nets,
    parts: &Parts,
) -> Result<(Vec<Asked>, Probes), DocError> {
    let mut probes = Probes::default();
    let elements: BTreeMap<_, &Element> = parts.elements.iter().map(|element| (element.component, element)).collect();
    let is_simulated = |pin: &NetPin| elements.contains_key(&pin.component);
    let mut probe = |name: String, pin: &NetPin| {
        probes.add(&name, pin);
        PinAt { pin: name, net: nets.net_of(pin).map(|net| nets.known_as(net).clone()) }
    };
    for (index, name) in setup.currents.iter().enumerate() {
        let (name, pin) = pins::pin(state, name, &format!("currents[{index}]"))?;
        if is_simulated(&pin) {
            probe(name, &pin);
        }
    }
    let mut asked = Vec::new();
    for (index, measurement) in setup.measurements.iter().enumerate() {
        let field = |of: &str| format!("measurements[{index}].of.{of}");
        let subject = match &measurement.of {
            Measurand::Voltage { plus, minus } => {
                let ends = nets.ends_at(plus, minus.as_ref(), &field("voltage"))?;
                let [plus, minus] = ends.map(|net| nets.known_as(net).clone());
                Subject::Voltage { plus, minus }
            }
            Measurand::Current(into) => match pins::pin(state, into, &field("current"))? {
                (name, pin) if is_simulated(&pin) => Subject::Current(probe(name, &pin)),
                _ => Subject::NotSimulated,
            },
            Measurand::Power(of) => {
                let component = pins::component(state, of, &field("power"))?;
                match elements.get(&component.id) {
                    Some(element) => Subject::Power(element.pins().map(|(name, pin)| probe(name, &pin)).into()),
                    None => Subject::NotSimulated,
                }
            }
        };
        asked.push(Asked { measurement: measurement.clone(), subject });
    }
    Ok((asked, probes))
}
