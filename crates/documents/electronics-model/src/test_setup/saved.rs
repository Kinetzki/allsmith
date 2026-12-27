//! Test setups that are kept with their circuit, and what they mean there by a name (A308).

use std::sync::Arc;

use allsmith_doc_checks::{Check, Within, name};
use allsmith_ids::TestSetupId;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use super::{Measurand, Place, Swept, TestSetup, Variation, pin};
use crate::{NetName, check};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export, export_to = "simulation/")]
pub struct SavedSetup {
    pub id: TestSetupId,
    pub name: String,
    pub setup: TestSetup,
    /// Whose curves the window begins with. When empty, those that are measured.
    #[serde(default)]
    pub shown: Vec<ShownCurve>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export, export_to = "simulation/")]
pub enum ShownCurve {
    /// The voltage of the net with this name.
    Net(NetName),
    /// The voltage of the net at a pin such as `U1.3`, for a net that nobody has named.
    Pin(String),
    /// The current into a pin such as `R1.1`.
    Current(String),
}

/// Something of the circuit that a test setup means by its name.
enum Meant<'a> {
    Net(&'a mut NetName),
    /// Such as `U1.3`.
    Pin(&'a mut String),
    /// Such as `U1`.
    Component(&'a mut String),
}

impl SavedSetup {
    pub(crate) fn check(&self) -> Check {
        name("name", &self.name)?;
        self.setup.check().within("setup")?;
        for (index, shown) in self.shown.iter().enumerate() {
            match shown {
                ShownCurve::Net(net) => check::net("net", net),
                ShownCurve::Pin(of) => pin("pin", of),
                ShownCurve::Current(into) => pin("current", into),
            }
            .within_item("shown", index)?;
        }
        Ok(())
    }

    pub(crate) fn rename_net(self: &mut Arc<Self>, from: &NetName, to: &NetName) {
        self.each(|meant| {
            if let Meant::Net(net) = meant
                && *net == *from
            {
                *net = to.clone();
            }
        });
    }

    /// Whether the old name is written large or small there.
    pub(crate) fn rename_component(self: &mut Arc<Self>, from: &str, to: &str) {
        self.each(|meant| match meant {
            Meant::Pin(name) => {
                if let Some((reference, pin)) = name.split_once('.')
                    && crate::same_reference(reference, from)
                {
                    *name = format!("{to}.{pin}");
                }
            }
            Meant::Component(reference) if crate::same_reference(reference, from) => *reference = to.to_owned(),
            Meant::Component(_) | Meant::Net(_) => {}
        });
    }

    /// `new` gives the new number of a pin, if it has got one.
    pub(crate) fn renumber_pins<'n>(self: &mut Arc<Self>, of: &str, new: impl Fn(&str) -> Option<&'n str>) {
        self.each(|meant| {
            if let Meant::Pin(name) = meant
                && let Some((reference, pin)) = name.split_once('.')
                && crate::same_reference(reference, of)
                && let Some(new) = new(pin)
            {
                *name = format!("{reference}.{new}");
            }
        });
    }

    /// Stays shared between undo steps when nothing in it changes.
    fn each(self: &mut Arc<Self>, change: impl Fn(Meant)) {
        let mut changed = Self::clone(self);
        changed.meant(&change);
        if changed != **self {
            *self = Arc::new(changed);
        }
    }

    fn meant(&mut self, visit: &impl Fn(Meant)) {
        let TestSetup { zero, sources, loads, calculation: _, currents, measurements, variation } = &mut self.setup;
        let place = |place: &mut Place| match place {
            Place::Net(net) => visit(Meant::Net(net)),
            Place::Pin(pin) => visit(Meant::Pin(pin)),
        };
        zero.iter_mut().for_each(|net| visit(Meant::Net(net)));
        sources.iter_mut().flat_map(|source| [&mut source.plus].into_iter().chain(&mut source.minus)).for_each(place);
        loads.iter_mut().flat_map(|load| [&mut load.plus].into_iter().chain(&mut load.minus)).for_each(place);
        currents.iter_mut().for_each(|pin| visit(Meant::Pin(pin)));
        for measurement in measurements {
            match &mut measurement.of {
                Measurand::Voltage { plus, minus } => [plus].into_iter().chain(minus).for_each(place),
                Measurand::Current(into) => visit(Meant::Pin(into)),
                Measurand::Power(of) => visit(Meant::Component(of)),
            }
        }
        if let Some(Variation::Sweep { of: Swept::Component(reference), .. }) = variation {
            visit(Meant::Component(reference));
        }
        for shown in &mut self.shown {
            match shown {
                ShownCurve::Net(net) => visit(Meant::Net(net)),
                ShownCurve::Pin(pin) | ShownCurve::Current(pin) => visit(Meant::Pin(pin)),
            }
        }
    }
}
