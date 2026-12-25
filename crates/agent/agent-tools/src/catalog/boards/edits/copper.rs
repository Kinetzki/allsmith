//! Tracks, vias and areas.

use allsmith_electronics_model::{
    Area, AreaFill, AreaId, AreaJoin, AreaKind, BoardEdit, CopperLayer, Forbidden, Islands, LayerSet, Length, NetName,
    Point, Track, TrackId, Via, ViaId, ViaRings,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::desk::Desk;
use crate::{errors, tool::Outcome};

/// Copper that leads straight from one point to the next.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct AddTrack {
    net: NetName,
    layer: CopperLayer,
    /// That of the net's class when left out.
    width: Option<Length>,
    points: Vec<Point>,
}

impl AddTrack {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        let Self { net, layer, width, points } = self;
        desk.check_net(&net)?;
        if points.len() < 2 {
            return Err(errors::invalid("points: a track needs at least two"));
        }
        let width = width.unwrap_or(desk.board().rules.class_of(Some(&net)).track_width);
        let piece = |ends: &[Point]| Track {
            id: TrackId::new(),
            net: Some(net.clone()),
            layer,
            width,
            from: ends[0],
            to: ends[1],
        };
        Ok(BoardEdit::Lay { tracks: points.windows(2).map(piece).collect(), vias: Vec::new() })
    }
}

/// Joins layers at a point.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct AddVia {
    net: NetName,
    at: Point,
    /// That of the net's class when left out, as for the hole.
    diameter: Option<Length>,
    hole: Option<Length>,
    /// The outermost layers it joins. Front and back when left out.
    from: Option<CopperLayer>,
    to: Option<CopperLayer>,
    /// On which of these layers it has a ring of copper. Fewer leave more room for other nets.
    #[serde(default)]
    rings: ViaRings,
}

impl AddVia {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        let Self { net, at, diameter, hole, from, to, rings } = self;
        desk.check_net(&net)?;
        let class = desk.board().rules.class_of(Some(&net));
        let via = Via {
            id: ViaId::new(),
            at,
            diameter: diameter.unwrap_or(class.via_diameter),
            hole: hole.unwrap_or(class.via_hole),
            from: from.unwrap_or(CopperLayer::FRONT),
            to: to.unwrap_or(CopperLayer::BACK),
            rings,
            net: Some(net),
        };
        Ok(BoardEdit::Lay { tracks: Vec::new(), vias: vec![via] })
    }
}

/// Copper that fills an outline, such as a ground plane. By itself it keeps away from other nets and from the edge of
/// the board, and joins the pads of its own net.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct AddArea {
    net: NetName,
    /// Copper layers, such as [`B.Cu`]. `*.Cu` stands for all.
    layers: LayerSet,
    /// Its corners. When left out, it covers the whole board.
    #[serde(default)]
    outline: Vec<Point>,
    #[serde(default)]
    cutouts: Vec<Vec<Point>>,
    #[serde(default)]
    name: String,
    /// Where two areas overlap, the higher one gets the space.
    #[serde(default)]
    priority: u32,
    /// 0.5 when left out, as for the gap and width of spokes.
    clearance: Option<Length>,
    /// Thinner pieces are left out. 0.25 when left out.
    min_width: Option<Length>,
    /// How it joins the pads of its net. Spokes keep them easy to solder.
    #[serde(default)]
    pads: AreaJoin,
    spoke_gap: Option<Length>,
    spoke_width: Option<Length>,
    /// What happens to pieces that lead to no pad.
    #[serde(default)]
    islands: Islands,
}

impl AddArea {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        let Self { net, layers, outline, cutouts, name, priority, pads, islands, .. } = self;
        desk.check_net(&net)?;
        let outline = if outline.is_empty() { desk.around_board()? } else { outline };
        let usual = AreaFill::default();
        let fill = AreaFill {
            clearance: self.clearance.unwrap_or(usual.clearance),
            min_width: self.min_width.unwrap_or(usual.min_width),
            pads,
            spoke_gap: self.spoke_gap.unwrap_or(usual.spoke_gap),
            spoke_width: self.spoke_width.unwrap_or(usual.spoke_width),
            islands,
        };
        let kind = AreaKind::Copper { net: Some(net), priority, fill };
        Ok(draw(Area { id: AreaId::new(), name, layers, outline, cutouts, kind }))
    }
}

/// An area that some things have to stay out of.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct AddKeepout {
    layers: LayerSet,
    outline: Vec<Point>,
    #[serde(default)]
    cutouts: Vec<Vec<Point>>,
    #[serde(default)]
    name: String,
    /// `areas` means filled copper.
    forbids: Forbidden,
}

impl AddKeepout {
    pub fn resolve(self) -> BoardEdit {
        let Self { layers, outline, cutouts, name, forbids } = self;
        draw(Area { id: AreaId::new(), name, layers, outline, cutouts, kind: AreaKind::Keepout { forbids } })
    }
}

fn draw(area: Area) -> BoardEdit {
    BoardEdit::Draw { areas: vec![area], texts: Vec::new(), drawings: Vec::new(), loose: Vec::new() }
}
