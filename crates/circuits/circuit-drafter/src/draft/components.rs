//! Adds components and changes what they say about themselves.

use std::collections::BTreeMap;

use allsmith_electronics_model::{CircuitEdit, Component, ComponentId, Presence, UnitPlace};

use super::Draft;
use crate::{ComponentChange, DraftError, NewComponent, Parts, error::renamed, placing::Wish};

impl<P: Parts> Draft<'_, P> {
    pub(super) fn add_component(&mut self, path: &str, new: &NewComponent) -> Result<(), DraftError<P::Error>> {
        let symbol = self.copies.symbol(&new.symbol).map_err(DraftError::Parts)?;
        let footprint = match &new.footprint {
            Some(name) => Some(self.copies.footprint(name).map_err(DraftError::Parts)?),
            None => symbol.footprint.as_ref().and_then(|name| self.copies.proposed_footprint(name)),
        };
        if let Some(page) = new.page {
            self.page(path, page)?;
        }
        let page = new.page.or(self.editor.circuit().pages.first().map(|page| page.id));
        let place = new.at.zip(page).map(|(at, page)| UnitPlace {
            unit: new.unit,
            page,
            at,
            turn: new.turn,
            mirrored: new.mirrored,
            reference_text: None,
            value_text: None,
        });
        let mut component = Component {
            id: ComponentId::new(),
            reference: new.reference.clone().unwrap_or_default(),
            value: symbol.value.clone(),
            symbol: symbol.id,
            footprint: footprint.as_ref().map(|footprint| footprint.id),
            units: place.into_iter().collect(),
            pins: BTreeMap::new(),
            fitted: true,
            presence: footprint.map_or(symbol.presence, |footprint| symbol.presence.and(footprint.presence)),
            fields: BTreeMap::new(),
            simulation: self.copies.simulation(&new.symbol),
        };
        // The library has its model for the value that the symbol has there (A456).
        if let Some(value) = &new.value {
            component.set_value(value.clone(), self.copies.catalog());
        }
        let id = component.id;
        self.edit(CircuitEdit::AddComponent { component }).map_err(|error| {
            renamed(error, |field| match field.strip_prefix("component.").unwrap_or(field) {
                // The number of a unit that the symbol does not have.
                "units" => format!("{path}.unit"),
                field => format!("{path}.{}", field.strip_prefix("units[0].").unwrap_or(field)),
            })
        })?;
        if place.is_none() {
            self.wishes.insert(id, Wish { page: new.page, turn: new.turn, mirrored: new.mirrored });
        }
        Ok(())
    }

    pub(super) fn change_component(
        &mut self,
        path: &str,
        change: &ComponentChange,
    ) -> Result<(), DraftError<P::Error>> {
        let ComponentChange { component, reference, value, footprint, fitted, on_board, in_bill, in_placement, fields } =
            change;
        let footprint = match footprint {
            Some(name) => Some(self.copies.footprint(name).map_err(DraftError::Parts)?.id),
            None => None,
        };
        let component = self.component(component)?;
        let (id, before) = (component.id, component.details());
        let mut details = before.clone();
        details.reference = reference.clone().unwrap_or(details.reference);
        details.value = value.clone().unwrap_or(details.value);
        details.footprint = footprint.or(details.footprint);
        details.fitted = fitted.unwrap_or(details.fitted);
        details.presence = Presence {
            on_board: on_board.unwrap_or(before.presence.on_board),
            in_bill: in_bill.unwrap_or(before.presence.in_bill),
            in_placement: in_placement.unwrap_or(before.presence.in_placement),
        };
        for (name, text) in fields {
            match text {
                Some(text) => details.fields.insert(name.clone(), text.clone()),
                None => details.fields.remove(name),
            };
        }
        if details == before {
            return Ok(());
        }
        let in_step = |field: &str| format!("{path}.{}", field.strip_prefix("details.").unwrap_or(field));
        Ok(self.edit(CircuitEdit::SetDetails { component: id, details }).map_err(|error| renamed(error, in_step))?)
    }
}
