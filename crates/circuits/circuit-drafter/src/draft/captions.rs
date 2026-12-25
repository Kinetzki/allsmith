//! The reference and the value of a component can stand elsewhere than its symbol says.

use std::collections::BTreeSet;

use allsmith_doc_model::DocError;
use allsmith_electronics_model::{Angle, Caption, CircuitEdit, ComponentId, Point, TextPlace, Turn, UnitPlace};

use super::Draft;
use crate::{Parts, error::renamed, moving::Shift};

/// One of the texts of one unit.
pub type Written = (ComponentId, u16, Caption);

/// Where a text is to stand. What is left out stays as it is.
pub(super) struct Place {
    pub at: Option<Point>,
    pub turn: Option<Turn>,
    pub hidden: Option<bool>,
    pub reset: bool,
}

impl<P: Parts> Draft<'_, P> {
    pub(super) fn place_text(
        &mut self,
        path: &str,
        name: &str,
        unit: u16,
        caption: Caption,
        to: &Place,
    ) -> Result<(), DocError> {
        let (component, unit) = self.standing(&format!("{path}.unit"), name, unit)?;
        let written = (component, unit, caption);
        if to.reset {
            self.change_caption(written, |_, _| None)?;
        }
        if to.at.is_none() && to.turn.is_none() && to.hidden.is_none() {
            return Ok(());
        }
        let changed = self.change_caption(written, |unit, own| {
            let stands = own.on_page(&unit.frame(), unit.turn).upright();
            let at = to.at.unwrap_or(stands.at);
            let angle = to.turn.map_or(stands.angle, Angle::from);
            let hidden = to.hidden.unwrap_or(stands.hidden);
            Some(TextPlace { at, angle, hidden, ..stands }.off_page(&unit.frame(), unit.turn))
        });
        changed.map_err(|error| renamed(error, |_| format!("{path}.at")))
    }

    pub(super) fn move_captions(&mut self, captions: BTreeSet<Written>, shift: &Shift) -> Result<(), DocError> {
        let mut captions = captions.into_iter();
        captions.try_for_each(|written| self.change_caption(written, |unit, own| Some(shift.caption(own, unit))))
    }

    pub(super) fn hide_captions(&mut self, captions: BTreeSet<Written>) -> Result<(), DocError> {
        let mut captions = captions.into_iter();
        captions.try_for_each(|written| self.change_caption(written, |_, own| Some(TextPlace { hidden: true, ..own })))
    }

    /// `change` gets the unit and where the text stands, seen from the symbol, and gives its new place there. Without
    /// one, the text stands where the symbol has it.
    fn change_caption(
        &mut self,
        (component, unit, caption): Written,
        change: impl Fn(&UnitPlace, TextPlace) -> Option<TextPlace>,
    ) -> Result<(), DocError> {
        let Some(owner) = self.editor.component(component) else { return Ok(()) };
        let symbol = self.copies.catalog().symbol(owner.symbol)?;
        let mut units = owner.units.clone();
        for place in units.iter_mut().filter(|place| place.unit == unit) {
            let new = change(place, place.caption(caption, symbol));
            *caption.of(&mut place.reference_text, &mut place.value_text) = new;
        }
        if units == owner.units {
            return Ok(());
        }
        self.edit(CircuitEdit::SetUnits { component, units })
    }
}
