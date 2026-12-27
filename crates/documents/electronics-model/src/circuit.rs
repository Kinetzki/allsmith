use std::{collections::BTreeMap, sync::Arc};

use allsmith_ids::{
    CircuitId, ComponentId, FootprintId, LabelId, MarkId, PageId, SimulationModelId, SupplyId, SymbolId, WireId,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    AcceptedProblem, Catalog, ComponentSimulation, Frame, Length, NetName, Point, Presence, SavedSetup, Size,
    TextPlace, Turn, quantity::is_same_value,
};

/// A schematic on one or more pages. What it holds is shared between undo steps (A160).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Circuit {
    pub id: CircuitId,
    pub name: String,
    pub pages: Vec<Arc<Page>>,
    #[serde(default)]
    pub components: Vec<Arc<Component>>,
    #[serde(default)]
    pub accepted: Vec<Arc<AcceptedProblem>>,
    /// How it can be simulated (D72).
    #[serde(default)]
    pub test_setups: Vec<Arc<SavedSetup>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Page {
    pub id: PageId,
    pub name: String,
    #[serde(default = "a4_landscape")]
    pub size: Size,
    #[serde(default)]
    pub wires: Vec<Arc<Wire>>,
    #[serde(default)]
    pub labels: Vec<Arc<Label>>,
    #[serde(default)]
    pub supplies: Vec<Arc<Supply>>,
    #[serde(default)]
    pub texts: Vec<Arc<PageText>>,
}

/// The origin is the lower left corner of the sheet.
fn a4_landscape() -> Size {
    Size::new(Length::from_um(297_000), Length::from_um(210_000))
}

impl Page {
    pub fn new(id: PageId, name: impl Into<String>) -> Self {
        Self {
            id,
            name: name.into(),
            size: a4_landscape(),
            wires: Vec::new(),
            labels: Vec::new(),
            supplies: Vec::new(),
            texts: Vec::new(),
        }
    }
}

/// It connects with its ends, and with every end of another that lies on it. A mere crossing does not (A116).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Wire {
    pub id: WireId,
    pub from: Point,
    pub to: Point,
}

/// Names the net of the wire or pin it stands at.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Label {
    pub id: LabelId,
    pub net: NetName,
    pub at: Point,
    /// Where the text runs, away from `at`.
    #[serde(default)]
    pub turn: Turn,
}

/// GND, +3V3 and the like. It names the net where its pin ends, unless its symbol is only a mark such as PWR_FLAG.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Supply {
    pub id: SupplyId,
    pub symbol: SymbolId,
    pub net: NetName,
    pub at: Point,
    #[serde(default)]
    pub turn: Turn,
    #[serde(default)]
    pub mirrored: bool,
}

impl Supply {
    pub fn frame(&self) -> Frame {
        Frame::on_page(self.at, self.turn, self.mirrored)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct PageText {
    pub id: MarkId,
    pub text: String,
    pub place: TextPlace,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Component {
    pub id: ComponentId,
    /// Such as `R1`. Unique in its circuit, whether written large or small (A117). A new component without one gets
    /// the first free number.
    #[serde(default)]
    pub reference: String,
    #[serde(default)]
    pub value: String,
    pub symbol: SymbolId,
    #[serde(default)]
    pub footprint: Option<FootprintId>,
    /// The units that stand on a page.
    #[serde(default)]
    pub units: Vec<UnitPlace>,
    /// By number. A pin that is missing here is connected by wires, or not at all.
    #[serde(default)]
    pub pins: BTreeMap<String, PinUse>,
    /// Whether it is assembled. If not, only its pads are on the board.
    #[serde(default = "yes")]
    pub fitted: bool,
    #[serde(default)]
    pub presence: Presence,
    /// Manufacturer, part number and whatever else the bill of materials needs.
    #[serde(default)]
    pub fields: BTreeMap<String, String>,
    /// None when its value says all, or nobody has said anything yet.
    #[serde(default)]
    pub simulation: Option<ComponentSimulation>,
}

/// What a component says about itself, besides its symbol, its pins, its places and its simulation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Details {
    /// Empty for the first free number.
    pub reference: String,
    pub value: String,
    pub footprint: Option<FootprintId>,
    pub fitted: bool,
    pub presence: Presence,
    pub fields: BTreeMap<String, String>,
}

impl Component {
    pub fn details(&self) -> Details {
        Details {
            reference: self.reference.clone(),
            value: self.value.clone(),
            footprint: self.footprint,
            fitted: self.fitted,
            presence: self.presence,
            fields: self.fields.clone(),
        }
    }

    /// None also when it is left out on purpose.
    pub fn simulation_model(&self) -> Option<SimulationModelId> {
        self.simulation.as_ref().and_then(ComponentSimulation::model)
    }

    /// The value for which it got its simulation model, if that may not fit the one it has by now (A456).
    pub fn value_of_model(&self) -> Option<&str> {
        match &self.simulation {
            Some(ComponentSimulation::Model { for_value, .. }) => for_value.as_deref(),
            _ => None,
        }
    }

    /// Its simulation model stays, and with it for which value it was given (A456).
    pub fn set_value(&mut self, new: String, catalog: Catalog) {
        let old = std::mem::replace(&mut self.value, new);
        if is_same_value(&old, &self.value) {
            return;
        }
        let Some(ComponentSimulation::Model { model, for_value, .. }) = &mut self.simulation else { return };
        let first = for_value.take().unwrap_or(old);
        let fits = catalog.simulation_model(*model).is_ok_and(|model| model.also_fits(&self.value));
        // Without a value, there was no other part that the model could belong to.
        if !fits && !is_same_value(&first, &self.value) && !first.trim().is_empty() {
            *for_value = Some(first);
        }
    }
}

pub(crate) fn yes() -> bool {
    true
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum PinUse {
    /// The name stands at the end of a short wire and goes with the pin when the symbol moves (D40).
    Net {
        net: NetName,
        /// Of that wire.
        #[serde(default = "short_wire")]
        length: Length,
    },
    /// Left unconnected on purpose.
    Unused,
}

fn short_wire() -> Length {
    Length::from_um(2540)
}

impl PinUse {
    pub fn net(name: NetName) -> Self {
        Self::Net { net: name, length: short_wire() }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct UnitPlace {
    /// Counted from 1.
    pub unit: u16,
    pub page: PageId,
    pub at: Point,
    #[serde(default)]
    pub turn: Turn,
    /// Left to right, after turning.
    #[serde(default)]
    pub mirrored: bool,
    /// Instead of the symbol's own place, seen from the symbol.
    #[serde(default)]
    pub reference_text: Option<TextPlace>,
    #[serde(default)]
    pub value_text: Option<TextPlace>,
}

impl UnitPlace {
    pub fn frame(&self) -> Frame {
        Frame::on_page(self.at, self.turn, self.mirrored)
    }
}

impl Circuit {
    pub fn new(id: CircuitId, name: impl Into<String>, pages: Vec<Arc<Page>>) -> Self {
        Self { id, name: name.into(), pages, components: Vec::new(), accepted: Vec::new(), test_setups: Vec::new() }
    }

    /// Whether they differ in nothing but what simulations are told. Then the same board comes of both.
    pub fn is_drawn_like(&self, other: &Self) -> bool {
        let is_alike = |(a, b): (&Arc<Component>, &Arc<Component>)| {
            Arc::ptr_eq(a, b)
                || Component { simulation: None, ..Component::clone(a) }
                    == Component { simulation: None, ..Component::clone(b) }
        };
        let Self { id, name, pages, components, accepted, test_setups: _ } = self;
        (id, name, pages, accepted) == (&other.id, &other.name, &other.pages, &other.accepted)
            && components.len() == other.components.len()
            && components.iter().zip(&other.components).all(is_alike)
    }

    pub fn component(&self, id: ComponentId) -> Option<&Arc<Component>> {
        self.components.iter().find(|component| component.id == id)
    }

    pub fn page(&self, id: PageId) -> Option<&Arc<Page>> {
        self.pages.iter().find(|page| page.id == id)
    }

    /// Whether written large or small.
    pub fn by_reference(&self, reference: &str) -> Option<&Arc<Component>> {
        self.components.iter().find(|component| same_reference(&component.reference, reference))
    }
}

pub fn same_reference(a: &str, b: &str) -> bool {
    a.to_lowercase() == b.to_lowercase()
}
