use std::{collections::BTreeMap, sync::Arc};

use allsmith_ids::{
    AreaId, BoardId, CircuitId, ComponentId, FeatureId, FootprintId, LooseId, MarkId, PartId, TrackId, ViaId,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::{
    AcceptedProblem, Angle, AreaJoin, CopperLayer, CopperThickness, Forbidden, Frame, LayerDrawing, LayerSet,
    LayerText, Length, NetName, Openings, Point, Presence, Rules, Shape, Side, TextPlace, circuit::yes,
};

/// What a circuit becomes in copper. The components and their nets come from the circuit; the board adds places.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Board {
    pub id: BoardId,
    pub name: String,
    /// Whether it gets no files when several boards are exported at once. Only the file of a board that is left out says
    /// so, and all others stay as they are (A588).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    #[ts(optional, as = "Option<bool>")]
    pub left_out_of_export: bool,
    /// A board that was opened without a schematic has none (A152).
    #[serde(default)]
    pub circuit: Option<CircuitId>,
    #[serde(default)]
    pub outline: BoardOutline,
    #[serde(default = "usual_thickness")]
    pub thickness: Length,
    #[serde(default = "usual_layers")]
    pub copper_layers: u8,
    /// The usual one stays out of the file, so that boards from before it do not change (A539).
    #[serde(default, skip_serializing_if = "CopperThickness::is_usual")]
    #[ts(optional, as = "Option<CopperThickness>")]
    pub copper_thickness: CopperThickness,
    #[serde(default)]
    pub rules: Rules,
    #[serde(default)]
    pub openings: Openings,
    #[serde(default)]
    pub placements: Vec<Arc<Placement>>,
    #[serde(default)]
    pub loose: Vec<Arc<LooseFootprint>>,
    #[serde(default)]
    pub tracks: Vec<Arc<Track>>,
    #[serde(default)]
    pub vias: Vec<Arc<Via>>,
    #[serde(default)]
    pub areas: Vec<Arc<Area>>,
    #[serde(default)]
    pub texts: Vec<Arc<BoardText>>,
    #[serde(default)]
    pub drawings: Vec<Arc<BoardDrawing>>,
    #[serde(default)]
    pub accepted: Vec<Arc<AcceptedProblem>>,
}

fn usual_thickness() -> Length {
    Board::USUAL_THICKNESS
}

fn usual_layers() -> u8 {
    2
}

impl Board {
    pub const USUAL_THICKNESS: Length = Length::from_um(1600);

    pub fn new(id: BoardId, name: impl Into<String>, circuit: Option<CircuitId>) -> Self {
        Self {
            id,
            name: name.into(),
            left_out_of_export: false,
            circuit,
            outline: BoardOutline::None,
            thickness: Self::USUAL_THICKNESS,
            copper_layers: usual_layers(),
            copper_thickness: CopperThickness::USUAL,
            rules: Rules::default(),
            openings: Openings::default(),
            placements: Vec::new(),
            loose: Vec::new(),
            tracks: Vec::new(),
            vias: Vec::new(),
            areas: Vec::new(),
            texts: Vec::new(),
            drawings: Vec::new(),
            accepted: Vec::new(),
        }
    }

    pub fn placement(&self, component: ComponentId) -> Option<&Arc<Placement>> {
        self.placements.iter().find(|placement| placement.component == component)
    }

    /// Every mention of a net, also in the rules. The pads of components get theirs from the circuit.
    pub fn nets(&self) -> impl Iterator<Item = &NetName> {
        let tracks = self.tracks.iter().filter_map(|track| track.net.as_ref());
        let vias = self.vias.iter().filter_map(|via| via.net.as_ref());
        let areas = self.areas.iter().filter_map(|area| area.kind.net());
        let drawings = self.drawings.iter().filter_map(|drawing| drawing.net.as_ref());
        let loose = self.loose.iter().flat_map(|loose| loose.pads.values());
        let classes = self.rules.classes.iter().flat_map(|class| &class.nets);
        tracks.chain(vias).chain(areas).chain(drawings).chain(loose).chain(classes)
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum BoardOutline {
    #[default]
    None,
    /// Closed shapes. The one around all others is the edge, those inside are cut out.
    Own { shapes: Vec<Shape> },
    /// The one closed outline in a sketch of a part, with the closed loops inside it cut out. The board follows every
    /// change of the sketch (D50), whose coordinates are those of the board.
    Sketch { part: PartId, sketch: FeatureId },
}

/// Where a component of the circuit stands. One without a placement lies beside the board (A129).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Placement {
    pub component: ComponentId,
    pub at: Point,
    #[serde(default)]
    pub angle: Angle,
    #[serde(default)]
    pub side: Side,
    #[serde(default)]
    pub locked: bool,
    /// Instead of the footprint's own place, seen from the footprint.
    #[serde(default)]
    pub reference_text: Option<TextPlace>,
    #[serde(default)]
    pub value_text: Option<TextPlace>,
}

impl Placement {
    pub fn frame(&self) -> Frame {
        Frame::on_board(self.at, self.angle, self.side)
    }
}

/// A footprint that no component of the circuit stands for, such as a mounting hole.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct LooseFootprint {
    pub id: LooseId,
    #[serde(default)]
    pub reference: String,
    #[serde(default)]
    pub value: String,
    pub footprint: FootprintId,
    pub at: Point,
    #[serde(default)]
    pub angle: Angle,
    #[serde(default)]
    pub side: Side,
    #[serde(default)]
    pub locked: bool,
    #[serde(default = "yes")]
    pub fitted: bool,
    #[serde(default)]
    pub presence: Presence,
    /// The nets of its pads, by number.
    #[serde(default)]
    pub pads: BTreeMap<String, NetName>,
    #[serde(default)]
    pub reference_text: Option<TextPlace>,
    #[serde(default)]
    pub value_text: Option<TextPlace>,
}

impl LooseFootprint {
    pub fn frame(&self) -> Frame {
        Frame::on_board(self.at, self.angle, self.side)
    }
}

/// One straight piece.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Track {
    pub id: TrackId,
    #[serde(default)]
    pub net: Option<NetName>,
    pub layer: CopperLayer,
    pub width: Length,
    pub from: Point,
    pub to: Point,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Via {
    pub id: ViaId,
    #[serde(default)]
    pub net: Option<NetName>,
    pub at: Point,
    pub diameter: Length,
    pub hole: Length,
    /// The outermost layers it joins.
    #[serde(default = "front")]
    pub from: CopperLayer,
    #[serde(default = "back")]
    pub to: CopperLayer,
    #[serde(default)]
    pub rings: ViaRings,
}

/// On which of the layers that a via goes through it has a ring of copper. Without one, other copper may come nearer.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum ViaRings {
    #[default]
    All,
    /// Only where a track, a pad, another via or an area of its net is joined to it.
    Joined,
    /// Those, and its first and last layer.
    JoinedAndEnds,
}

fn front() -> CopperLayer {
    CopperLayer::FRONT
}

fn back() -> CopperLayer {
    CopperLayer::BACK
}

impl Via {
    pub fn reaches(&self, layer: CopperLayer) -> bool {
        (self.from.min(self.to)..=self.from.max(self.to)).contains(&layer)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Area {
    pub id: AreaId,
    #[serde(default)]
    pub name: String,
    pub layers: LayerSet,
    pub outline: Vec<Point>,
    #[serde(default)]
    pub cutouts: Vec<Vec<Point>>,
    pub kind: AreaKind,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export)]
pub enum AreaKind {
    Copper {
        #[serde(default)]
        net: Option<NetName>,
        /// The higher one gets the space where two overlap.
        #[serde(default)]
        priority: u32,
        #[serde(default)]
        fill: AreaFill,
    },
    Keepout {
        forbids: Forbidden,
    },
}

impl AreaKind {
    pub fn net(&self) -> Option<&NetName> {
        match self {
            Self::Copper { net, .. } => net.as_ref(),
            Self::Keepout { .. } => None,
        }
    }
}

/// Starts with KiCad's values (A133).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct AreaFill {
    pub clearance: Length,
    /// Thinner pieces are left out.
    pub min_width: Length,
    pub pads: AreaJoin,
    pub spoke_gap: Length,
    pub spoke_width: Length,
    pub islands: Islands,
}

impl Default for AreaFill {
    fn default() -> Self {
        Self {
            clearance: Length::from_um(500),
            min_width: Length::from_um(250),
            pads: AreaJoin::Spokes,
            spoke_gap: Length::from_um(500),
            spoke_width: Length::from_um(500),
            islands: Islands::Remove,
        }
    }
}

/// What happens to pieces of an area that nothing connects.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(rename_all = "snake_case")]
#[ts(export)]
pub enum Islands {
    #[default]
    Remove,
    Keep,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct BoardText {
    pub id: MarkId,
    pub text: LayerText,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct BoardDrawing {
    pub id: MarkId,
    pub drawing: LayerDrawing,
    /// On a copper layer.
    #[serde(default)]
    pub net: Option<NetName>,
}
