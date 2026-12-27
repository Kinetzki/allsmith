//! How the circuit is simulated.

use allsmith_doc_model::DocError;
use allsmith_electronics_model::{CircuitEdit, ComponentSimulation, SavedSetup, TestSetup, TestSetupId};

use super::{Draft, items};
use crate::{DraftError, Parts, WithoutModel, error::renamed};

impl<P: Parts> Draft<'_, P> {
    /// What the window shows of one that is there already stays.
    pub fn set_test_setup(
        &mut self,
        path: &str,
        id: Option<TestSetupId>,
        name: &str,
        setup: &TestSetup,
    ) -> Result<(), DocError> {
        let known = |id: TestSetupId| {
            let found = self.editor.circuit().test_setups.iter().find(|known| known.id == id);
            found.ok_or_else(|| DocError::NotFound { what: "test setup", id: id.to_string() })
        };
        let shown = id.map(known).transpose()?.map(|known| known.shown.clone()).unwrap_or_default();
        let id = id.unwrap_or_else(TestSetupId::new);
        let test_setup = SavedSetup { id, name: name.to_owned(), setup: setup.clone(), shown };
        let in_step = |field: &str| format!("{path}.{}", field.strip_prefix("test_setup.").unwrap_or(field));
        self.edit(CircuitEdit::SetTestSetup { test_setup }).map_err(|error| renamed(error, in_step))
    }

    pub fn set_simulation(
        &mut self,
        path: &str,
        components: &[String],
        simulation: WithoutModel,
    ) -> Result<(), DraftError<P::Error>> {
        let of_list = items(format!("{path}.components"), components)?;
        let components = of_list.map(|(_, name)| Ok(self.component(name)?.id)).collect::<Result<_, DocError>>()?;
        let simulation = match simulation {
            WithoutModel::ByValue => None,
            WithoutModel::LeftOut => Some(ComponentSimulation::LeftOut),
        };
        Ok(self.edit(CircuitEdit::SetSimulation { components, simulation })?)
    }
}
