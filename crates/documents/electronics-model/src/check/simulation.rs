use std::{collections::BTreeSet, sync::Arc};

use allsmith_doc_checks::{Check, Within, ensure, invalid, name, text, unique_ids};

use super::values::at_most;
use crate::{
    Behavior, ComponentSimulation, ModelText, SavedSetup, SimulationModel,
    limits::{MAX_MODEL_TEXT, MAX_MODEL_VALUES, MAX_PINS, MAX_TEST_SETUPS, MAX_UNITS},
};

pub fn simulation_model(model: &SimulationModel) -> Check {
    name("name", &model.name)?;
    match &model.behavior {
        Behavior::File(text) | Behavior::Generic(text) => model_text(text),
        Behavior::DataSheet(values) => values.check(),
    }
    .within("behavior")
}

/// Whether the simulator can be given these lines is not decided here.
fn model_text(text: &ModelText) -> Check {
    text.file.as_ref().map_or(Ok(()), |file| name("file", file))?;
    name("entry", &text.entry)?;
    ensure(!text.pins.is_empty(), "pins", "must hold at least one pin")?;
    at_most("pins of a simulation model", text.pins.len(), MAX_PINS)?;
    let mut known = BTreeSet::new();
    for (index, pin) in text.pins.iter().enumerate() {
        let field = format!("pins[{index}]");
        name(&field, pin)?;
        // The simulator makes no difference between large and small letters.
        ensure(known.insert(pin.to_lowercase()), &field, "is there twice")?;
    }
    at_most("values of a simulation model", text.values.len(), MAX_MODEL_VALUES)?;
    text.values.keys().try_for_each(|key| name("values", key))?;
    at_most("characters of a simulation model", text.lines.iter().map(String::len).sum(), MAX_MODEL_TEXT)?;
    ensure(!text.lines.is_empty(), "lines", "must not be empty")?;
    let broken = text.lines.iter().position(|line| line.contains(char::is_control));
    broken.map_or(Ok(()), |index| Err(invalid(format!("lines[{index}]"), "must be a single line of text")))
}

pub(super) fn component_simulation(simulation: &ComponentSimulation) -> Check {
    let ComponentSimulation::Model { copies, for_value, .. } = simulation else { return Ok(()) };
    for_value.as_ref().map_or(Ok(()), |value| text("for_value", value))?;
    ensure(!copies.is_empty(), "copies", "must hold at least one copy of the model")?;
    at_most("copies of a simulation model", copies.len(), MAX_UNITS)?;
    for (index, copy) in copies.iter().enumerate() {
        at_most("pins of a simulation model", copy.len(), MAX_PINS)?;
        for (pin, number) in copy {
            name("pin", pin).and_then(|()| name(pin, number)).within_item("copies", index)?;
        }
    }
    Ok(())
}

pub(super) fn test_setups(setups: &[Arc<SavedSetup>]) -> Check {
    at_most("test setups", setups.len(), MAX_TEST_SETUPS)?;
    unique_ids("test_setups", setups)?;
    setups.iter().enumerate().try_for_each(|(index, setup)| setup.check().within_item("test_setups", index))
}
