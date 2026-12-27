//! What edits do to test setups.

use std::sync::Arc;

use allsmith_doc_checks::{Check, DocError, Within, remove};
use allsmith_ids::TestSetupId;

use crate::{Circuit, NetName, SavedSetup, check, limits::MAX_TEST_SETUPS};

pub fn set_test_setup(circuit: &mut Circuit, setup: &SavedSetup) -> Check {
    setup.check().within("test_setup").map_err(|error| match error {
        DocError::InvalidArgs { field, reason } => DocError::SetupInvalid { field, reason },
        other => other,
    })?;
    let new = Arc::new(setup.clone());
    match circuit.test_setups.iter_mut().find(|known| known.id == setup.id) {
        Some(known) => *known = new,
        None => circuit.test_setups.push(new),
    }
    check::at_most("test setups", circuit.test_setups.len(), MAX_TEST_SETUPS)
}

pub fn delete_test_setup(circuit: &mut Circuit, id: TestSetupId) -> Check {
    remove(&mut circuit.test_setups, id).map(drop)
}

pub fn follow_net(circuit: &mut Circuit, from: &NetName, to: &NetName) {
    circuit.test_setups.iter_mut().for_each(|setup| setup.rename_net(from, to));
}

pub fn follow_component(circuit: &mut Circuit, from: &str, to: &str) {
    if from != to {
        circuit.test_setups.iter_mut().for_each(|setup| setup.rename_component(from, to));
    }
}
