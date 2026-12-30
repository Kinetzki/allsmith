//! Finds the things on pages that a step names.

use std::collections::BTreeSet;

use allsmith_doc_model::DocError;
use allsmith_electronics_model::{ComponentId, LabelId, MarkId, SupplyId, WireId};
use allsmith_electronics_state::PageItem;

use super::{Draft, captions::Written, items};
use crate::{ItemName, Parts, error::invalid};

#[derive(Default)]
pub struct Picked {
    /// Those that are named as a whole.
    pub components: BTreeSet<ComponentId>,
    /// Those that are named one by one. They stand on a page.
    pub units: BTreeSet<(ComponentId, u16)>,
    pub captions: BTreeSet<Written>,
    pub wires: BTreeSet<WireId>,
    pub labels: BTreeSet<LabelId>,
    pub supplies: BTreeSet<SupplyId>,
    pub texts: BTreeSet<MarkId>,
}

impl Picked {
    pub fn is_empty(&self) -> bool {
        let Self { components, units, captions, wires, labels, supplies, texts } = self;
        let has_no_symbols = components.is_empty() && units.is_empty() && supplies.is_empty();
        has_no_symbols && captions.is_empty() && wires.is_empty() && labels.is_empty() && texts.is_empty()
    }

    /// The references and values that are named without their unit or component. The others go where that goes.
    pub fn take_captions(&mut self) -> BTreeSet<Written> {
        let mut captions = std::mem::take(&mut self.captions);
        captions.retain(|(component, unit, _)| {
            !self.components.contains(component) && !self.units.contains(&(*component, *unit))
        });
        captions
    }
}

impl<P: Parts> Draft<'_, P> {
    /// Fails if the unit stands on no page.
    pub(super) fn standing(&self, path: &str, component: &str, unit: u16) -> Result<(ComponentId, u16), DocError> {
        let component = self.component(component)?;
        if component.units.iter().any(|place| place.unit == unit) {
            return Ok((component.id, unit));
        }
        Err(invalid(path, format!("unit {unit} of {} stands on no page", component.reference)))
    }

    pub(super) fn picked(&self, path: &str, names: &[ItemName]) -> Result<Picked, DocError> {
        let mut picked = Picked::default();
        for (path, ItemName(name)) in items(format!("{path}.items"), names)? {
            if !name.contains(':') {
                picked.components.insert(self.component(name)?.id);
                continue;
            }
            match name.parse() {
                Ok(PageItem::Unit { component, unit }) => {
                    picked.units.insert(self.standing(&path, &component.to_string(), unit)?);
                }
                Ok(PageItem::Caption { caption, component, unit }) => {
                    let (component, unit) = self.standing(&path, &component.to_string(), unit)?;
                    picked.captions.insert((component, unit, caption));
                }
                Ok(PageItem::Pin { .. }) => {
                    return Err(invalid(path, "is a pin, which goes with its symbol and never on its own"));
                }
                Ok(PageItem::Wire(id)) => picked.wires.extend([id]),
                Ok(PageItem::Label(id)) => picked.labels.extend([id]),
                Ok(PageItem::Supply(id)) => picked.supplies.extend([id]),
                Ok(PageItem::Text(id)) => picked.texts.extend([id]),
                Err(unknown) => return Err(invalid(path, unknown.to_string())),
            }
        }
        Ok(picked)
    }

    /// The same, with the units of the components that are named as a whole. Fails if one of these stands on no page.
    pub(super) fn picked_from_pages(&self, path: &str, names: &[ItemName]) -> Result<Picked, DocError> {
        let mut picked = self.picked(path, names)?;
        for (path, ItemName(name)) in items(format!("{path}.items"), names)? {
            if name.contains(':') {
                continue;
            }
            let component = self.component(name)?;
            if component.units.is_empty() {
                return Err(invalid(path, format!("{} stands on no page yet", component.reference)));
            }
            picked.units.extend(component.units.iter().map(|place| (component.id, place.unit)));
        }
        Ok(picked)
    }
}
