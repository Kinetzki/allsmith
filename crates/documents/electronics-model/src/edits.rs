use std::collections::BTreeMap;

use allsmith_ids::{
    AreaId, ComponentId, LabelId, LooseId, MarkId, PageId, SupplyId, TestSetupId, TrackId, ViaId, WireId,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    AcceptedProblem, Area, BoardDrawing, BoardOutline, BoardText, Component, ComponentSimulation, CopperThickness,
    Details, Label, Length, LooseFootprint, NetName, Openings, Page, PageText, PinUse, Placement, Rules, SavedSetup,
    Size, Supply, Track, UnitPlace, Via, Wire,
};

/// One step in a schematic. Those of one change apply together or not at all.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum CircuitEdit {
    /// Comes after the others.
    AddPage {
        page: Page,
    },
    SetPage {
        page: PageId,
        name: String,
        size: Size,
    },
    /// With everything that stands on it. A component goes along unless another of its units stands elsewhere.
    DeletePage {
        page: PageId,
    },
    AddComponent {
        component: Component,
    },
    SetDetails {
        component: ComponentId,
        details: Details,
    },
    /// Where the units of a component stand from now on. Wires at its pins stay where they are.
    SetUnits {
        component: ComponentId,
        units: Vec<UnitPlace>,
    },
    /// Changes only the pins that are named. `null` takes away what a pin had.
    SetPins {
        component: ComponentId,
        pins: BTreeMap<String, Option<PinUse>>,
    },
    /// Adds new things to a page. One whose id exists already takes the place of the old one.
    Draw {
        page: PageId,
        #[serde(default)]
        wires: Vec<Wire>,
        #[serde(default)]
        labels: Vec<Label>,
        #[serde(default)]
        supplies: Vec<Supply>,
        #[serde(default)]
        texts: Vec<PageText>,
    },
    /// The names at the pins of a component go with it, drawn wires stay (A120).
    Delete {
        #[serde(default)]
        components: Vec<ComponentId>,
        #[serde(default)]
        wires: Vec<WireId>,
        #[serde(default)]
        labels: Vec<LabelId>,
        #[serde(default)]
        supplies: Vec<SupplyId>,
        #[serde(default)]
        texts: Vec<MarkId>,
    },
    /// Changes a net's name wherever it stands (A183).
    RenameNet {
        from: NetName,
        to: NetName,
        /// Whether another net may have the new name already. Both are one from then on (A118).
        #[serde(default)]
        joins: bool,
    },
    /// What the components are to a simulation. `null` when their value is to say it.
    SetSimulation {
        components: Vec<ComponentId>,
        simulation: Option<ComponentSimulation>,
    },
    /// Adds a test setup, or takes the place of the one with its id.
    SetTestSetup {
        test_setup: SavedSetup,
    },
    DeleteTestSetup {
        test_setup: TestSetupId,
    },
    /// Only for the user (D53). Takes the place of what was accepted about the same problem.
    AcceptProblem {
        problem: AcceptedProblem,
    },
    /// From then on, the problem counts again.
    TakeBackAccepted {
        rule: String,
        items: Vec<String>,
    },
}

/// Names pieces of copper on a board.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(default, deny_unknown_fields)]
#[ts(export)]
pub struct CopperIds {
    pub tracks: Vec<TrackId>,
    pub vias: Vec<ViaId>,
    pub areas: Vec<AreaId>,
    pub drawings: Vec<MarkId>,
    pub pads: Vec<LoosePad>,
}

/// A pad of a footprint that belongs to the board alone.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LoosePad {
    pub footprint: LooseId,
    pub number: String,
}

/// One step on a board. Those of one change apply together or not at all.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum BoardEdit {
    SetOutline {
        outline: BoardOutline,
    },
    /// Refused while a track or via needs a layer that would vanish.
    SetLayers {
        copper_layers: u8,
        /// Of the whole board.
        thickness: Length,
        copper_thickness: CopperThickness,
    },
    SetRules {
        rules: Rules,
    },
    SetOpenings {
        openings: Openings,
    },
    /// Replaces the place that a component had.
    Place {
        placement: Placement,
    },
    /// The components lie beside the board again (A129).
    TakeOff {
        components: Vec<ComponentId>,
    },
    /// Adds tracks and vias. One whose id exists already takes the place of the old one.
    Lay {
        #[serde(default)]
        tracks: Vec<Track>,
        #[serde(default)]
        vias: Vec<Via>,
    },
    /// The same for everything else.
    Draw {
        #[serde(default)]
        areas: Vec<Area>,
        #[serde(default)]
        texts: Vec<BoardText>,
        #[serde(default)]
        drawings: Vec<BoardDrawing>,
        #[serde(default)]
        loose: Vec<LooseFootprint>,
    },
    Delete {
        #[serde(default)]
        tracks: Vec<TrackId>,
        #[serde(default)]
        vias: Vec<ViaId>,
        #[serde(default)]
        areas: Vec<AreaId>,
        #[serde(default)]
        texts: Vec<MarkId>,
        #[serde(default)]
        drawings: Vec<MarkId>,
        #[serde(default)]
        loose: Vec<LooseId>,
    },
    /// Gives nets other names, from old to new. All at once, so two can also swap theirs. When two become one, the
    /// class that comes first keeps it.
    RenameNets {
        names: BTreeMap<NetName, NetName>,
    },
    /// Hands copper over to another net, because the pins of `net` now belong to both.
    SplitNet {
        net: NetName,
        into: NetName,
        /// Then it starts with the net class of the one that it was a part of.
        is_new: bool,
        copper: CopperIds,
    },
    /// Only for the user (D53). Takes the place of what was accepted about the same problem.
    AcceptProblem {
        problem: AcceptedProblem,
    },
    /// From then on, the problem counts again.
    TakeBackAccepted {
        rule: String,
        items: Vec<String>,
    },
}
