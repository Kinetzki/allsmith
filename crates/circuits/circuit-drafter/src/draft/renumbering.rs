//! Gives components other numbers.

use std::{collections::BTreeSet, sync::Arc};

use allsmith_doc_model::DocError;
use allsmith_electronics_model::{CircuitEdit, ComponentId, Details};

use super::{Draft, items};
use crate::{
    NumberOrder, Parts,
    error::renamed,
    numbering::{one_by_one, renumbered},
};

impl<P: Parts> Draft<'_, P> {
    pub(super) fn renumber(
        &mut self,
        path: &str,
        order: NumberOrder,
        components: Option<&[String]>,
    ) -> Result<(), DocError> {
        let only: Option<BTreeSet<ComponentId>> = match components {
            Some(names) => {
                let found = items(format!("{path}.components"), names)?.map(|(_, name)| Ok(self.component(name)?.id));
                Some(found.collect::<Result<_, DocError>>()?)
            }
            None => None,
        };
        let new = renumbered(self.editor.circuit(), order, only.as_ref());
        let mut numbers = 0..;
        let between = || {
            let mut names = numbers.by_ref().map(|number: u32| format!("~{number}"));
            names.find(|name| self.editor.by_reference(name).is_none()).unwrap_or_default()
        };
        for (component, reference) in one_by_one(new, between) {
            let Some(details) = self.editor.component(component).map(Arc::as_ref).map(|it| it.details()) else {
                continue;
            };
            let edit = CircuitEdit::SetDetails { component, details: Details { reference, ..details } };
            self.edit(edit).map_err(|error| renamed(error, |_| path.to_owned()))?;
        }
        Ok(())
    }
}
