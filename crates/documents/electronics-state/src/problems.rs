//! What the checks find. Rules that KiCad knows too have its names, because users and agents know those.

use allsmith_electronics_model::{Layer, Length, PageId, Point};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{BoardItem, PageItem};

/// An error keeps the factory files back, a warning does not (A131).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CircuitProblem {
    pub rule: CircuitRule,
    pub severity: Severity,
    /// The one that breaks the rule comes first.
    pub items: Vec<PageItem>,
    /// None for a component that stands on no page.
    pub page: Option<PageId>,
    pub at: Point,
    /// A sentence without a full stop, with references, pins and nets.
    pub text: String,
    /// The user's note, once the problem is accepted.
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardProblem {
    pub rule: BoardRule,
    pub severity: Severity,
    /// The one that breaks the rule comes first. Empty when it is about the board as a whole.
    pub items: Vec<BoardItem>,
    pub at: Point,
    /// None for what concerns no single layer, such as holes.
    pub layer: Option<Layer>,
    /// For rules about a size or a distance.
    pub sizes: Option<Sizes>,
    /// A sentence without a full stop, with references, pads and nets.
    pub text: String,
    /// The user's note, once the problem is accepted.
    pub note: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, TS)]
#[ts(export)]
pub struct Sizes {
    /// Zero for copper that touches.
    pub measured: Length,
    pub needed: Length,
}

macro_rules! rules {
    ($(#[$note:meta])* $name:ident { $($(#[$own:meta])* $rule:ident $key:literal $title:literal,)+ }) => {
        $(#[$note])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
        pub enum $name {
            $($(#[$own])* $rule,)+
        }

        impl $name {
            pub const ALL: &[Self] = &[$(Self::$rule),+];

            /// The name in files and for agents.
            pub const fn key(self) -> &'static str {
                match self { $(Self::$rule => $key),+ }
            }

            /// The name in the window.
            pub const fn title(self) -> &'static str {
                match self { $(Self::$rule => $title),+ }
            }
        }
    };
}

rules! {
    /// What the check of a circuit looks for (A122).
    CircuitRule {
        PinNotConnected "pin_not_connected" "Pin not connected",
        PinNotDriven "pin_not_driven" "Input not driven by an output",
        PowerPinNotDriven "power_pin_not_driven" "Supply pin not fed by a power output",
        PinToPin "pin_to_pin" "Pins that must not be joined",
        NoConnectConnected "no_connect_connected" "Unused pin is connected",
        LabelDangling "label_dangling" "Name not connected",
        IsolatedPinLabel "isolated_pin_label" "Name leads to a single pin",
        SimilarLabels "similar_labels" "Names differ only in case",
        SimilarPower "similar_power" "Supply names differ only in case",
        SimilarLabelAndPower "similar_label_and_power" "Name and supply differ only in case",
        LabelMultipleWires "label_multiple_wires" "Name joins several wires",
        MultipleNetNames "multiple_net_names" "Net has several names",
        DifferentUnitNet "different_unit_net" "Pin connected to several nets",
        WireDangling "wire_dangling" "Wire not connected",
        UnconnectedWireEndpoint "unconnected_wire_endpoint" "Loose wire end",
        EndpointOffGrid "endpoint_off_grid" "Off the grid",
        MissingUnit "missing_unit" "Unit without a place",
        MissingInputPin "missing_input_pin" "Unit with input pins without a place",
        MissingBidiPin "missing_bidi_pin" "Unit with bidirectional pins without a place",
        MissingPowerPin "missing_power_pin" "Unit with supply pins without a place",
        GroundPinNotGround "ground_pin_not_ground" "Ground pin on another net",
        /// Once the circuit has a board.
        PinWithoutPad "pin_without_pad" "Pin without a pad",
        /// Once the circuit has a board.
        NoFootprint "no_footprint" "Component without a footprint",
        /// It was chosen for another value than the one that its component has (A456).
        ModelOfOldValue "model_of_old_value" "Simulation model of the old value",
        /// It names something that the project lacks (A168).
        BrokenLink "broken_link" "Missing in the project",
    }
}

rules! {
    /// What the check of a board looks for (A122).
    BoardRule {
        Clearance "clearance" "Copper too close",
        ShortingItems "shorting_items" "Two nets touch",
        TracksCrossing "tracks_crossing" "Tracks cross",
        CopperEdgeClearance "copper_edge_clearance" "Copper too close to the edge",
        HoleClearance "hole_clearance" "Copper too close to a hole",
        HoleToHole "hole_to_hole" "Holes too close",
        HolesCoLocated "holes_co_located" "Holes in the same place",
        TrackWidth "track_width" "Track too narrow",
        ViaDiameter "via_diameter" "Via too small",
        AnnularWidth "annular_width" "Too little copper around a hole",
        DrillOutOfRange "drill_out_of_range" "Hole too small",
        UnconnectedItems "unconnected_items" "Open connection",
        TrackDangling "track_dangling" "Track leads nowhere",
        ViaDangling "via_dangling" "Via leads nowhere",
        ItemsNotAllowed "items_not_allowed" "Inside a keep-out area",
        ZonesIntersect "zones_intersect" "Copper areas overlap",
        IsolatedCopper "isolated_copper" "Copper without a connection",
        StarvedThermal "starved_thermal" "Too few spokes to a pad",
        CourtyardsOverlap "courtyards_overlap" "Components overlap",
        PthInsideCourtyard "pth_inside_courtyard" "Pin under a component",
        NpthInsideCourtyard "npth_inside_courtyard" "Hole under a component",
        MalformedCourtyard "malformed_courtyard" "Courtyard not closed",
        InvalidOutline "invalid_outline" "No outline",
        /// It lies beside the board until it gets a place (A129).
        NotPlaced "not_placed" "Component without a place",
        OutsideBoard "outside_board" "Component sticks out",
        AreaNotFilled "area_not_filled" "Copper area stays empty",
        /// For the current of its net class (D157).
        TrackCurrent "track_too_narrow_for_current" "Track too narrow for its current",
        /// The same for all vias that work together.
        ViaCurrent "vias_too_few_for_current" "Too few vias for their current",
        /// Of the next copper layer (A796).
        GroundCut "track_crosses_ground_cut" "Track over a cut in the ground",
        /// It names something that the project lacks (A168).
        BrokenLink "broken_link" "Missing in the project",
    }
}
