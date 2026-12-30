//! New vias of a net: how large they are, where they join something, and what speaks against a place.

use std::{collections::BTreeMap, sync::Arc};

use allsmith_copper_geometry::{Copper, RegionMap, distance};
use allsmith_electronics_model::{
    BoardEdit, Bounds, CopperLayer, Length, Minimums, NetClass, NetName, Patch, Point, Region, Via, ViaId, ViaRings,
};
use allsmith_electronics_state::{BoardItem, BoardState};

use crate::{
    Outcome, Remark, ToolError, extra,
    in_the_way::{Obstacle, in_the_way},
    settled::{SECOND_CHANCES, Settled},
    words::{counted, fitting},
};

/// More are not added at once (A786).
pub const MOST: usize = 2_000;
/// After so many tries more than one via is given up at a time, so that a plane full of holes takes seconds as well.
const CAREFUL_TRIES: usize = 8;
/// Kept free around a pad, so that solder mask fits in between.
const BESIDE_PADS: i64 = 100_000;
/// What misses the wanted distance by less than this has it.
const NEARLY: i64 = 1_000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ViaSize {
    pub diameter: Length,
    pub hole: Length,
}

impl From<&NetClass> for ViaSize {
    fn from(class: &NetClass) -> Self {
        Self { diameter: class.via_diameter, hole: class.via_hole }
    }
}

impl ViaSize {
    /// From middle to middle, where `usual` is taken when nobody asks for anything.
    pub fn spacing(self, minimum: &Minimums, asked: Option<Length>, usual: Length) -> Result<i64, ToolError> {
        let least = self.diameter.max(self.hole + minimum.hole_to_hole);
        match asked {
            Some(asked) if asked < least => {
                let (least, diameter) = (least.mm(), self.diameter.mm());
                Err(ToolError::invalid("spacing", format!("has to be {least} mm or more for vias of {diameter} mm")))
            }
            asked => Ok(asked.unwrap_or(usual.max(least)).nm()),
        }
    }

    fn is_allowed(self, minimum: &Minimums) -> bool {
        let ring = (self.diameter - self.hole).nm() / 2;
        self.diameter >= minimum.via_diameter && self.hole >= minimum.hole && ring >= minimum.ring.nm()
    }
}

/// Why there is no via in a place where one was wanted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Fault {
    HasOne,
    InPad,
    TooClose(Obstacle),
    JoinsNothing,
    CutsOff,
    TooMany,
}

impl Fault {
    fn says(self, net: &NetName, count: usize) -> String {
        let is = fitting(count, "is", "are");
        let has = fitting(count, "has", "have");
        match self {
            Self::HasOne => format!("{has} a via or a pin of {net} nearby already"),
            Self::InPad => format!("{} in a pad, where a via draws solder away", fitting(count, "lies", "lie")),
            Self::TooClose(obstacle) => format!("{is} too close to {}", obstacle.name()),
            Self::JoinsNothing => format!("{has} no copper of {net} on two layers"),
            Self::CutsOff => format!("{is} left free, because a via there would cut something off from a copper area"),
            Self::TooMany => format!("{is} left for the next time, because {MOST} vias at once are the most"),
        }
    }
}

/// How often something spoke against a place.
#[derive(Debug, Default)]
pub struct Tally(BTreeMap<Fault, usize>);

impl Tally {
    pub fn add(&mut self, fault: Fault, count: usize) {
        *self.0.entry(fault).or_default() += count;
    }

    fn remarks(self, net: &NetName) -> Vec<Remark> {
        let remarks = self.0.into_iter().filter(|(_, count)| *count > 0);
        remarks.map(|(fault, count)| Remark::on(&[], counted(count, "place"), fault.says(net, count))).collect()
    }
}

/// The copper areas of a net on one layer.
struct Cover {
    layer: CopperLayer,
    pieces: Vec<RegionMap>,
    /// Pieces that nothing connects. A via can bring them back.
    islands: Vec<RegionMap>,
}

/// Where vias of a net can go.
pub struct Places<'a> {
    board: Settled<'a>,
    net: &'a NetName,
    size: ViaSize,
    covers: Vec<Cover>,
}

impl<'a> Places<'a> {
    pub fn new(board: Settled<'a>, net: &'a NetName, size: ViaSize) -> Result<Self, ToolError> {
        let Settled { state, copper, .. } = board;
        check_nets(state, copper, std::slice::from_ref(net))?;
        if !size.is_allowed(&state.board.rules.minimum) {
            let reason = "is in a net class whose vias are smaller than the rules of the board allow";
            return Err(ToolError::invalid("net", reason));
        }
        let layers = CopperLayer::stack(state.board.copper_layers);
        let covers = layers.map(|layer| Cover::new(state, net, layer)).filter(Cover::has_copper).collect();
        Ok(Self { board, net, size, covers })
    }

    /// Without that, vias would lead nowhere.
    pub fn check_layers(&self) -> Result<(), ToolError> {
        if self.covers.len() >= 2 {
            return Ok(());
        }
        Err(ToolError::invalid("net", "has copper areas on fewer than two layers, so vias would join nothing"))
    }

    /// Whether a via here would lie wholly in areas of the net on two layers.
    pub fn is_covered(&self, at: Point) -> bool {
        let radius = self.size.diameter.nm() / 2;
        let around = Bounds { min: at, max: at }.grown(radius);
        let dot = Patch::disc(at, 0);
        let is_clear = |[from, to]: [Point; 2]| distance(&Patch::line(from, to, 0), &dot) >= radius as f64;
        self.joins(|map| map.at(at).is_some() && map.edges_within(around).all(is_clear))
    }

    /// Whether areas of the net on two layers at least reach the hole of a via here.
    pub fn is_reached(&self, at: Point) -> bool {
        self.joins(|map| !map.touched_by(&[at], self.size.hole.nm() / 2).is_empty())
    }

    /// Whether this holds for areas on two layers, of which one is connected already.
    fn joins(&self, holds: impl Fn(&RegionMap) -> bool) -> bool {
        let mut is_connected = false;
        let layers = self.covers.iter().filter(|cover| {
            let has_piece = cover.pieces.iter().any(&holds);
            is_connected |= has_piece;
            has_piece || cover.islands.iter().any(&holds)
        });
        layers.count() >= 2 && is_connected
    }

    /// Whether an area of the net on another layer than these lies here.
    pub fn is_covered_beyond(&self, layers: &[CopperLayer], at: Point) -> bool {
        let mut beyond = self.covers.iter().filter(|cover| !layers.contains(&cover.layer));
        beyond.any(|cover| cover.pieces.iter().chain(&cover.islands).any(|map| map.at(at).is_some()))
    }

    /// The middles of all holes that join the layers for this net and are nearer than this.
    pub fn holes_within(&self, at: Point, reach: i64) -> impl Iterator<Item = Point> {
        let holes = self.board.copper.holes_near(Bounds { min: at, max: at }.grown(reach));
        let own = holes.filter(|hole| hole.is_plated && hole.net.as_ref() == Some(self.net));
        own.filter_map(|hole| hole.patch.bounds())
            .map(|bounds| bounds.center())
            .filter(move |middle| is_nearer(*middle, at, reach))
    }

    /// Whether a via here would lie on a pad of the net or right beside it.
    pub fn is_at_pad(&self, at: Point) -> bool {
        let around = Patch::disc(at, self.size.diameter.nm() / 2 + BESIDE_PADS);
        let Some(bounds) = around.bounds() else { return false };
        [CopperLayer::FRONT, CopperLayer::BACK].into_iter().any(|side| {
            let near = self.board.copper.near(side, bounds);
            let mut pads = near.filter(|shape| matches!(shape.item, BoardItem::Pad { .. }));
            pads.any(|pad| {
                pad.net.as_ref() == Some(self.net) && pad.patches.iter().any(|patch| distance(patch, &around) == 0.0)
            })
        })
    }

    pub fn via(&self, at: Point) -> Arc<Via> {
        let ViaSize { diameter, hole } = self.size;
        let (from, to) = (CopperLayer::FRONT, CopperLayer::BACK);
        Arc::new(Via {
            id: ViaId::new(),
            net: Some(self.net.clone()),
            at,
            diameter,
            hole,
            from,
            to,
            rings: ViaRings::All,
        })
    }

    /// Which rule of the board speaks against each of them. They must not be in the way of each other.
    pub fn faults(&self, vias: &[Arc<Via>]) -> Vec<Option<Fault>> {
        let obstacles = in_the_way(self.board.state, self.board.copper, &[], vias);
        vias.iter().map(|via| obstacles.get(&BoardItem::Via(via.id)).copied().map(Fault::TooClose)).collect()
    }

    /// Those that leave everything connected to the areas of other nets.
    pub fn harmless(&self, mut vias: Vec<Arc<Via>>, left_out: &mut Tally) -> Result<Vec<Arc<Via>>, ToolError> {
        let wanted = vias.len();
        let mut given_up = Vec::new();
        for tries in 0_usize.. {
            let harmful = self.board.harmful(&[], &vias, 1 << tries.saturating_sub(CAREFUL_TRIES))?;
            if harmful.is_empty() {
                break;
            }
            given_up.extend(vias.extract_if(.., |via| harmful.contains(&BoardItem::Via(via.id))));
        }
        if given_up.len() <= SECOND_CHANCES {
            for via in given_up {
                vias.push(via);
                if !self.board.stays_whole(&[], &vias)? {
                    vias.pop();
                }
            }
        }
        left_out.add(Fault::CutsOff, wanted - vias.len());
        Ok(vias)
    }

    /// What comes of these vias, which break no rule.
    pub fn laid(&self, vias: &[Arc<Via>], left_out: Tally) -> Outcome {
        let mut outcome = Outcome { left_out: left_out.remarks(self.net), ..Outcome::default() };
        if vias.is_empty() {
            outcome.summary.push(format!("No via of {} was added", self.net));
            return outcome;
        }
        let count = vias.len();
        let were = fitting(count, "was", "were");
        outcome.summary.push(format!("{} of {} {were} added", counted(count, "via"), self.net));
        outcome.done = vias.iter().map(|via| BoardItem::Via(via.id)).collect();
        if extra::becomes_dense(self.board.state, self.board.copper, count) {
            let reason = "has more than 150,000 holes per square metre now, which costs extra at JLCPCB";
            outcome.to_check.push(Remark::on(&[], "the board", reason));
        }
        let vias = vias.iter().map(|via| Via::clone(via)).collect();
        outcome.edits.push(BoardEdit::Lay { tracks: Vec::new(), vias });
        outcome
    }
}

impl Cover {
    fn new(state: &BoardState, net: &NetName, layer: CopperLayer) -> Self {
        let filled = state.areas.iter().filter(|filled| filled.layer == layer && filled.net.as_ref() == Some(net));
        let (mut pieces, mut islands) = (Vec::new(), Vec::new());
        let map = |regions: &[Region]| (!regions.is_empty()).then(|| RegionMap::new(regions));
        for filled in filled {
            pieces.extend(map(&filled.pieces));
            islands.extend(map(&filled.islands));
        }
        Self { layer, pieces, islands }
    }

    fn has_copper(&self) -> bool {
        !self.pieces.is_empty() || !self.islands.is_empty()
    }
}

/// Whether something on the board belongs to each of them.
pub fn check_nets(state: &BoardState, copper: &Copper, nets: &[NetName]) -> Result<(), ToolError> {
    let is_on_board = |net: &NetName| {
        copper.nets().any(|known| known == net) || state.areas.iter().any(|filled| filled.net.as_ref() == Some(net))
    };
    let missing = nets.iter().find(|net| !is_on_board(net));
    missing.map_or(Ok(()), |net| Err(ToolError::NotThere { what: "net", name: net.to_string() }))
}

pub fn is_nearer(a: Point, b: Point, reach: i64) -> bool {
    a.distance(b) < (reach - NEARLY) as f64
}
