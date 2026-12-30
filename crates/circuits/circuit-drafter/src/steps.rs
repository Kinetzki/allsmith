use std::collections::BTreeMap;

use allsmith_electronics_model::{
    Caption, Length, LibraryRef, NetName, PageId, Point, Size, TestSetup, TestSetupId, Turn,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::NumberOrder;

/// In one change.
pub const MAX_STEPS: usize = 10_000;

/// One step of a change to a schematic, in the words of people. Those of one change apply together or not at all, and
/// each sees what the ones before it have done.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum CircuitStep {
    AddComponents {
        components: Vec<NewComponent>,
    },
    ChangeComponent(ComponentChange),
    /// The names at their pins go with them. Drawn wires stay.
    DeleteComponents {
        /// Each by its reference, such as `R1`, or its id.
        components: Vec<String>,
    },
    /// Puts one unit of a component somewhere else, also one that stands on no page yet. What is left out stays as it
    /// is. What was connected stays connected, and nothing else gets connected: wires follow.
    Place {
        /// Its reference, such as `R1`, or its id.
        component: String,
        /// Counted from 1.
        #[serde(default = "first")]
        unit: u16,
        #[serde(default)]
        page: Option<PageId>,
        #[serde(default)]
        at: Option<Point>,
        #[serde(default)]
        turn: Option<Turn>,
        /// Left to right, after turning.
        #[serde(default)]
        mirrored: Option<bool>,
    },
    /// The same for several things at once: turned counterclockwise around `around`, then mirrored left to right at the
    /// vertical line through it, then moved by `by`.
    Move {
        items: Vec<ItemName>,
        #[serde(default)]
        by: Point,
        #[serde(default)]
        turn: Turn,
        #[serde(default)]
        mirrored: bool,
        /// Needed for turning and mirroring.
        #[serde(default)]
        around: Option<Point>,
    },
    /// Copies things on pages. Copies of components get the next free numbers, in the order of the originals. Nets with
    /// a name stay the same net, all others are new ones. The copies touch nothing that is there already.
    Duplicate {
        /// A component by its reference, such as `R1`, comes with everything that is drawn only for it and for others
        /// that are copied, and each of its pins stays on its net if that has a name. All else is copied just as it is.
        items: Vec<ItemName>,
        /// Without it, the copies go to the nearest free place. If their page is full, that is on another one.
        #[serde(default)]
        #[ts(optional)]
        by: Option<Point>,
        /// Turned and mirrored as by `move`.
        #[serde(default)]
        turn: Turn,
        #[serde(default)]
        mirrored: bool,
        /// Needed for turning and mirroring.
        #[serde(default)]
        #[ts(optional)]
        around: Option<Point>,
        /// Without it, that of the originals.
        #[serde(default)]
        #[ts(optional)]
        page: Option<PageId>,
    },
    /// Numbers components in the order in which they are read, page by page, with 1 at the beginning of each kind of
    /// reference. Boards follow. A reference without a number stays.
    Renumber {
        #[serde(default)]
        order: NumberOrder,
        /// Only these, each by its reference, such as `R1`, or its id. They get numbers that no other component has.
        #[serde(default)]
        #[ts(optional)]
        components: Option<Vec<String>>,
    },
    /// Moves, turns, hides or shows the reference or the value of a component. It still goes along with its symbol.
    /// What is left out stays as it is.
    PlaceText {
        /// Its reference, such as `R1`, or its id.
        component: String,
        /// Counted from 1.
        #[serde(default = "first")]
        unit: u16,
        which: Caption,
        /// On the page.
        #[serde(default)]
        #[ts(optional)]
        at: Option<Point>,
        /// Where it reads to. A text that would stand on its head is turned around.
        #[serde(default)]
        #[ts(optional)]
        turn: Option<Turn>,
        #[serde(default)]
        #[ts(optional)]
        hidden: Option<bool>,
        /// Puts it back to the place that the symbol has for it, before all else.
        #[serde(default)]
        #[ts(optional, as = "Option<bool>")]
        reset: bool,
    },
    /// Writes the net's name at each of the pins, whatever stood there before.
    Connect {
        net: NetName,
        pins: Vec<PinName>,
    },
    /// Takes the names away from the pins, and the marks that they are left open on purpose.
    Disconnect {
        pins: Vec<PinName>,
    },
    /// Marks the pins as left open on purpose. Whatever name they had is gone.
    LeaveOpen {
        pins: Vec<PinName>,
    },
    /// Changes the name wherever it stands.
    RenameNet {
        from: NetName,
        to: NetName,
        /// Allows a name that another net already has: both are one from then on.
        #[serde(default)]
        joins: bool,
    },
    AddPage {
        /// Without it, `Page 2` for the second page, and so on.
        #[serde(default)]
        #[ts(optional)]
        name: Option<String>,
        /// Without it, that of the last page.
        #[serde(default)]
        #[ts(optional)]
        size: Option<Size>,
    },
    /// Changes only what is given.
    ChangePage {
        page: PageId,
        #[serde(default)]
        #[ts(optional)]
        name: Option<String>,
        #[serde(default)]
        #[ts(optional)]
        size: Option<Size>,
    },
    /// With everything on it. A component goes when none of its units stands on another page.
    DeletePage {
        page: PageId,
    },
    AddWires {
        page: PageId,
        /// Each runs from point to point. It connects with its ends and corners, and where something ends on it.
        wires: Vec<Vec<Point>>,
    },
    AddLabels {
        page: PageId,
        labels: Vec<NewLabel>,
    },
    AddSupplies {
        page: PageId,
        supplies: Vec<NewSupply>,
    },
    AddTexts {
        page: PageId,
        texts: Vec<NewText>,
    },
    /// Whatever stands on a page. A component goes when its last unit goes. Its reference and its value are only hidden.
    Delete {
        items: Vec<ItemName>,
    },
    /// Saves with the circuit how it is simulated.
    SetTestSetup {
        /// The one that it takes the place of. Without it, a new one is added.
        #[serde(default)]
        #[ts(optional)]
        id: Option<TestSetupId>,
        name: String,
        setup: TestSetup,
    },
    DeleteTestSetup {
        id: TestSetupId,
    },
    /// Takes the simulation model of the components away.
    SetSimulation {
        /// Each by its reference, such as `R1`, or its id.
        components: Vec<String>,
        simulation: WithoutModel,
    },
}

/// How a component without a model is simulated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum WithoutModel {
    /// Like a resistor, capacitor or inductor of this value.
    ByValue,
    /// Not at all, on purpose. Results do not count it as missing.
    LeftOut,
}

/// What is left out comes from the symbol, or finds itself a free number and place.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct NewComponent {
    /// Such as `Device:R`. Copied into the project when it is used for the first time.
    pub symbol: LibraryRef,
    /// Such as `R1`.
    #[serde(default)]
    pub reference: Option<String>,
    #[serde(default)]
    pub value: Option<String>,
    /// Such as `Resistor_SMD:R_0603_1608Metric`.
    #[serde(default)]
    pub footprint: Option<LibraryRef>,
    /// The unit that stands at `at`, counted from 1. The others wait for a `place` of their own.
    #[serde(default = "first")]
    pub unit: u16,
    #[serde(default)]
    pub page: Option<PageId>,
    /// Without it, every unit finds itself a place.
    #[serde(default)]
    pub at: Option<Point>,
    #[serde(default)]
    pub turn: Turn,
    /// Left to right, after turning.
    #[serde(default)]
    pub mirrored: bool,
}

/// Changes only what is given.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
#[ts(export)]
pub struct ComponentChange {
    /// Its reference, such as `R1`, or its id.
    pub component: String,
    /// The new one. If it is empty, the first free number.
    #[serde(default)]
    #[ts(optional)]
    pub reference: Option<String>,
    #[serde(default)]
    #[ts(optional)]
    pub value: Option<String>,
    /// Such as `Resistor_SMD:R_0603_1608Metric`.
    #[serde(default)]
    #[ts(optional)]
    pub footprint: Option<LibraryRef>,
    /// Whether it is assembled. If not, only its pads are on the board.
    #[serde(default)]
    #[ts(optional)]
    pub fitted: Option<bool>,
    #[serde(default)]
    #[ts(optional)]
    pub on_board: Option<bool>,
    /// In the bill of materials.
    #[serde(default)]
    #[ts(optional)]
    pub in_bill: Option<bool>,
    /// In the placement list for the assembly machine.
    #[serde(default)]
    #[ts(optional)]
    pub in_placement: Option<bool>,
    /// Such as the manufacturer and the part number. `null` takes a field away.
    #[serde(default)]
    #[ts(optional, as = "Option<BTreeMap<String, Option<String>>>")]
    pub fields: BTreeMap<String, Option<String>>,
}

/// Names the net of the wire or pin it stands at.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct NewLabel {
    pub net: NetName,
    pub at: Point,
    /// Where the name runs, away from `at`.
    #[serde(default)]
    pub turn: Turn,
}

/// GND, +3V3 and the like.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct NewSupply {
    /// Such as `power:GND`.
    pub symbol: LibraryRef,
    /// Without it, the one that the symbol is made for.
    #[serde(default)]
    pub net: Option<NetName>,
    pub at: Point,
    #[serde(default)]
    pub turn: Turn,
    /// Left to right, after turning.
    #[serde(default)]
    pub mirrored: bool,
}

/// A remark on a page. It connects nothing.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct NewText {
    pub text: String,
    /// The middle of the edge where it begins.
    pub at: Point,
    /// Where the text runs, away from `at`.
    #[serde(default)]
    pub turn: Turn,
    /// Of a capital letter. Without it, that of the names on pages.
    #[serde(default)]
    pub size: Option<Length>,
}

/// A component and one of its pins, by number or by a name that only one pin has: `U1.3` or `U1.PB0`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(transparent)]
#[ts(export)]
pub struct PinName(pub String);

/// Something on a page by its name, such as `wire:<id>`, `label:<id>`, `supply:<id>`, `text:<id>` or
/// `unit:<component>:<unit>`. The reference of a component, such as `R1`, means all of its units. The texts that a unit
/// shows are `reference:<component>:<unit>` and `value:<component>:<unit>`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, JsonSchema, TS)]
#[serde(transparent)]
#[ts(export)]
pub struct ItemName(pub String);

fn first() -> u16 {
    1
}
