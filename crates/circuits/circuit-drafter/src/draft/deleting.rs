//! Takes things away, together with the names that only they show.

use std::collections::{BTreeMap, BTreeSet};

use allsmith_doc_model::DocError;
use allsmith_electronics_model::{CircuitEdit, ComponentId, PageId, PinUse, UnitPlace};

use super::{Draft, items, picked::Picked};
use crate::{ItemName, Parts, error::renamed, pins::unit_of};

impl<P: Parts> Draft<'_, P> {
    pub(super) fn delete_components(&mut self, path: &str, names: &[String]) -> Result<(), DocError> {
        let mut picked = Picked::default();
        for (_, name) in items(format!("{path}.components"), names)? {
            picked.components.insert(self.component(name)?.id);
        }
        self.delete(picked)
    }

    pub(super) fn delete_items(&mut self, path: &str, names: &[ItemName]) -> Result<(), DocError> {
        let mut picked = self.picked(path, names)?;
        let captions = picked.take_captions();
        self.hide_captions(captions)?;
        self.delete(picked)
    }

    pub(super) fn delete_page(&mut self, path: &str, page: PageId) -> Result<(), DocError> {
        let sheet = self.page(path, page)?;
        let drawn = Picked {
            wires: sheet.wires.iter().map(|wire| wire.id).collect(),
            labels: sheet.labels.iter().map(|label| label.id).collect(),
            supplies: sheet.supplies.iter().map(|supply| supply.id).collect(),
            ..Picked::default()
        };
        self.loosen(&drawn);
        let here = self.editor.circuit().components.iter().map(|component| {
            let units = component.units.iter().filter(|place| place.page == page).map(|place| place.unit);
            (component.id, units.collect())
        });
        let here: Vec<(ComponentId, BTreeSet<u16>)> = here.collect();
        for (component, units) in here.iter().filter(|(_, units)| !units.is_empty()) {
            self.take_off(*component, units)?;
        }
        let edit = CircuitEdit::DeletePage { page };
        self.edit(edit).map_err(|error| renamed(error, |field| format!("{path}.{field}")))
    }

    fn delete(&mut self, mut picked: Picked) -> Result<(), DocError> {
        let mut units: BTreeMap<ComponentId, BTreeSet<u16>> = BTreeMap::new();
        for (component, unit) in std::mem::take(&mut picked.units) {
            units.entry(component).or_default().insert(unit);
        }
        for (component, units) in units {
            let is_last = self.editor.component(component).is_some_and(|it| it.units.len() == units.len());
            if is_last {
                picked.components.insert(component);
            } else if !picked.components.contains(&component) {
                self.take_off(component, &units)?;
            }
        }
        self.loosen(&picked);
        let Picked { components, units: _, captions: _, wires, labels, supplies, texts } = picked;
        self.edit(CircuitEdit::Delete {
            components: components.into_iter().collect(),
            wires: wires.into_iter().collect(),
            labels: labels.into_iter().collect(),
            supplies: supplies.into_iter().collect(),
            texts: texts.into_iter().collect(),
        })
    }

    /// Takes units of a component off their pages, if others stay. A name goes when no other unit shows its pin.
    fn take_off(&mut self, id: ComponentId, units: &BTreeSet<u16>) -> Result<(), DocError> {
        let Some(component) = self.editor.component(id) else { return Ok(()) };
        let others = component.units.iter().filter(|place| !units.contains(&place.unit)).copied();
        let others: Vec<UnitPlace> = others.collect();
        let symbol = self.copies.catalog().symbol(component.symbol).ok();
        let pins_of = |unit: u16| {
            let unit = symbol.and_then(|symbol| unit_of(symbol, unit));
            unit.into_iter().flat_map(|unit| unit.pins.iter().map(|pin| &pin.number))
        };
        let shown: BTreeSet<&String> = others.iter().flat_map(|place| pins_of(place.unit)).collect();
        let hidden = units.iter().flat_map(|unit| pins_of(*unit)).filter(|number| !shown.contains(number));
        let names = hidden.filter(|number| component.pins.contains_key(*number));
        let names: BTreeMap<String, Option<PinUse>> = names.map(|number| (number.clone(), None)).collect();
        self.loosen(&Picked { components: BTreeSet::from([id]), ..Picked::default() });
        if others.is_empty() {
            return Ok(());
        }
        if !names.is_empty() {
            self.edit(CircuitEdit::SetPins { component: id, pins: names })?;
        }
        self.edit(CircuitEdit::SetUnits { component: id, units: others })
    }

    /// What goes may have held its nets together.
    fn loosen(&mut self, picked: &Picked) {
        let circuit = self.editor.circuit();
        picked.wires.iter().for_each(|wire| self.nets.loosen_wire(*wire));
        for page in &circuit.pages {
            let labels = page.labels.iter().filter(|label| picked.labels.contains(&label.id));
            let supplies = page.supplies.iter().filter(|supply| picked.supplies.contains(&supply.id));
            let names = labels.map(|label| &label.net).chain(supplies.map(|supply| &supply.net));
            names.for_each(|net| self.nets.loosen(net));
        }
        for component in picked.components.iter().filter_map(|id| self.editor.component(*id)) {
            for usage in component.pins.values() {
                if let PinUse::Net { net, .. } = usage {
                    self.nets.loosen(net);
                }
            }
            let symbol = self.copies.catalog().symbol(component.symbol).ok();
            let pins = symbol.into_iter().flat_map(|symbol| symbol.pins());
            pins.for_each(|pin| self.nets.loosen_at(component.id, &pin.number));
        }
    }
}
