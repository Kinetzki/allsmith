//! Finds the things on pages that a step names.

use std::collections::BTreeSet;

use allsmith_doc_model::DocError;
use allsmith_electronics_model::{ComponentId, LabelId, MarkId, SupplyId, WireId};
use allsmith_electronics_state::PageItem;

use super::{Draft, items};
use crate::{ItemName, Parts, error::invalid};

#[derive(Default)]
pub struct Picked {
    /// Those that are named as a whole.
    pub components: BTreeSet<ComponentId>,
    /// Those that are named one by one. They stand on a page.
    pub units: BTreeSet<(ComponentId, u16)>,
    pub wires: BTreeSet<WireId>,
    pub labels: BTreeSet<LabelId>,
    pub supplies: BTreeSet<SupplyId>,
    pub texts: BTreeSet<MarkId>,
}

impl<P: Parts> Draft<'_, P> {
    pub(super) fn picked(&self, path: &str, names: &[ItemName]) -> Result<Picked, DocError> {
        let mut picked = Picked::default();
        for (path, ItemName(name)) in items(format!("{path}.items"), names)? {
            if !name.contains(':') {
                picked.components.insert(self.component(name)?.id);
                continue;
            }
            match name.parse() {
                Ok(PageItem::Unit { component, unit }) => {
                    let component = self.component(&component.to_string())?;
                    if !component.units.iter().any(|place| place.unit == unit) {
                        let reason = format!("unit {unit} of {} stands on no page", component.reference);
                        return Err(invalid(path, reason));
                    }
                    picked.units.insert((component.id, unit));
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
}
