//! Compares tracks and vias with what two tables ask for the current of their net (D157). What the tables do not cover
//! is named, because nothing here means that a board is safe.

mod vias;

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fmt,
};

use allsmith_copper_geometry::{Copper, distance};
use allsmith_electronics_model::{
    Board, CopperLayer, CopperThickness, Layer, Length, NetName, Patch, Point, Quantity, Track, Via,
    limits::MAX_PROBLEM_ITEMS,
};
use allsmith_electronics_state::{BoardItem, BoardRule, BoardState, Sizes};

use crate::{
    findings::{Finding, Findings},
    ground::{Ground, classes_of, is_pad},
    names::{listed, mm},
};
use vias::{Crossing, too_few};

const TABLES: &str = "IPC-2152 and IPC-2221";
/// Where the tables end, in ampere.
const MOST_CURRENT: f64 = 20.0;
/// The same for the width of a track.
const WIDEST: Length = Length::from_um(10_000);
/// What misses by less is large enough, because the tables are no more exact than that.
const NEARLY: f64 = 0.98;

/// Why the tracks of a net cannot be compared with the tables. It goes on from the name of the net.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotJudged {
    NoCurrent,
    TooMuch(Quantity),
}

impl fmt::Display for NotJudged {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoCurrent => write!(f, "has no current in its net class"),
            Self::TooMuch(current) => {
                write!(f, "carries {} A, and {TABLES} end at {MOST_CURRENT} A", current.get())
            }
        }
    }
}

/// Tells which tracks are too narrow, one net after the other.
pub struct Currents<'a>(Ground<'a>);

impl<'a> Currents<'a> {
    /// What the tables know of a track, at the most.
    pub const WIDEST: Length = WIDEST;

    pub fn new(state: &'a BoardState, copper: &'a Copper) -> Self {
        Self(Ground::new(state, copper))
    }

    /// The tracks of a net that are too narrow for its current, the worst first, each with the width that it needs.
    /// `None` stands for more than `WIDEST`. A track that lies in a pad or a copper area of its net is wide enough.
    pub fn too_narrow(&self, net: &NetName) -> Result<Vec<(&'a Track, Option<Length>)>, NotJudged> {
        let state = self.0.state;
        let current = state.board.rules.class_of(Some(net)).current.ok_or(NotJudged::NoCurrent)?;
        let demand = Demand::of(&state.board, net, current).ok_or(NotJudged::TooMuch(current))?;
        let tracks = state.board.tracks.iter().map(AsRef::as_ref);
        Ok(too_narrow(&self.0, &demand, tracks.filter(|track| track.net.as_ref() == Some(net))))
    }
}

/// One finding for the tracks of a net and one for its vias, each at the place that misses the most (A795).
pub fn check(ground: &Ground, findings: &mut Findings) {
    let board = &ground.state.board;
    let demands = currents(board).into_iter().filter_map(|(net, current)| Demand::of(board, net, current));
    let demands: Vec<_> = demands.collect();
    if demands.is_empty() {
        return;
    }
    let mut tracks: HashMap<&NetName, Vec<&Track>> = HashMap::new();
    for track in &board.tracks {
        if let Some(net) = &track.net {
            tracks.entry(net).or_default().push(track);
        }
    }
    let mut vias: HashMap<&NetName, Vec<&Via>> = HashMap::new();
    for via in &board.vias {
        if let Some(net) = &via.net {
            vias.entry(net).or_default().push(via);
        }
    }
    for demand in &demands {
        let narrow = too_narrow(ground, demand, tracks.remove(demand.net).into_iter().flatten());
        if let Some((track, needed)) = narrow.first() {
            findings.add(BoardRule::TrackCurrent, || demand.at_track(ground, track, *needed, narrow.len() - 1));
        }
        let few = too_few(ground, demand, &vias.remove(demand.net).unwrap_or_default());
        if let Some(crossing) = few.first() {
            findings.add(BoardRule::ViaCurrent, || demand.at_vias(crossing, few.len() - 1));
        }
    }
}

/// What nobody has compared with the tables, in words without a full stop.
pub fn not_judged(board: &Board) -> Vec<String> {
    let with_areas: BTreeSet<_> = board.areas.iter().filter_map(|area| area.kind.net()).collect();
    if board.tracks.is_empty() && with_areas.is_empty() {
        return Vec::new();
    }
    let currents = currents(board);
    if currents.is_empty() {
        return vec!["currents, because no net class has one".into()];
    }
    let (mut too_much, mut too_wide): (BTreeMap<String, Vec<_>>, BTreeMap<String, Vec<_>>) = Default::default();
    let mut in_areas = Vec::new();
    for (net, current) in currents {
        let amount = format!("{} A", current.get());
        match Demand::of(board, net, current) {
            None => too_much.entry(amount).or_default().push(net),
            Some(demand) if demand.goes_beyond_tables(board) => too_wide.entry(amount).or_default().push(net),
            Some(_) => {}
        }
        if with_areas.contains(net) {
            in_areas.push(net);
        }
    }
    let too_much = too_much.iter().map(|(amount, nets)| {
        format!("the {amount} of {}, because {TABLES} end at {MOST_CURRENT} A", listed(nets, "net"))
    });
    let too_wide = too_wide.iter().map(|(amount, nets)| {
        let widest = mm(WIDEST);
        format!("whether {widest} are enough for the {amount} of {}, because {TABLES} end there", listed(nets, "net"))
    });
    let in_areas =
        (!in_areas.is_empty()).then(|| format!("narrow places in the copper areas of {}", listed(&in_areas, "net")));
    too_much.chain(too_wide).chain(in_areas).collect()
}

/// Every net with copper on the board whose class has a current.
fn currents(board: &Board) -> Vec<(&NetName, Quantity)> {
    let rules = &board.rules;
    if rules.default.current.is_none() && rules.classes.iter().all(|named| named.class.current.is_none()) {
        return Vec::new();
    }
    let class_of = classes_of(rules);
    let tracks = board.tracks.iter().filter_map(|track| track.net.as_ref());
    let vias = board.vias.iter().filter_map(|via| via.net.as_ref());
    let areas = board.areas.iter().filter_map(|area| area.kind.net());
    let nets: BTreeSet<_> = tracks.chain(vias).chain(areas).collect();
    nets.into_iter().filter_map(|net| Some((net, class_of(net).current?))).collect()
}

/// What the current of a net asks for.
struct Demand<'a> {
    net: &'a NetName,
    current: Quantity,
    warmer_by: u8,
    copper: CopperThickness,
    /// How wide tracks have to be on the front and back, and on the layers between them. `None` where the tables end.
    outer: Option<Length>,
    inner: Option<Length>,
}

impl<'a> Demand<'a> {
    /// `None` for more current than the tables cover.
    fn of(board: &Board, net: &'a NetName, current: Quantity) -> Option<Self> {
        let (copper, warmer_by) = (board.copper_thickness, board.rules.warmer_by);
        let width = |thickness| width_for_current(current, warmer_by, thickness);
        let (outer, inner) = (width(copper.outer), width(copper.inner));
        (current.get() <= MOST_CURRENT).then_some(Self { net, current, warmer_by, copper, outer, inner })
    }

    fn width_on(&self, layer: CopperLayer) -> Option<Length> {
        if layer.side().is_some() { self.outer } else { self.inner }
    }

    /// Whether it has tracks on a layer where nobody knows if 10 mm are enough.
    fn goes_beyond_tables(&self, board: &Board) -> bool {
        let mut tracks = board.tracks.iter().filter(|track| track.net.as_ref() == Some(self.net));
        (self.outer.is_none() || self.inner.is_none()) && tracks.any(|track| self.width_on(track.layer).is_none())
    }

    /// Of such a track, in square millimetres. Vias need as much copper as the track that leads to them.
    fn section_on(&self, layer: CopperLayer) -> f64 {
        section(self.width_on(layer), self.copper.on(layer))
    }

    /// On whatever layer takes the most.
    fn largest_section(&self) -> f64 {
        section(self.outer, self.copper.outer).max(section(self.inner, self.copper.inner))
    }

    fn sentence(&self, what: &str, needed: &str, others: &str) -> String {
        let Self { current, warmer_by, .. } = self;
        format!(
            "{what}, but for {} A it needs {needed} to get no more than {warmer_by} K warmer by {TABLES}{others}",
            current.get()
        )
    }

    fn at_track(&self, ground: &Ground, track: &Track, needed: Option<Length>, others: usize) -> Finding {
        let item = BoardItem::Track(track.id);
        let what = format!("{} is {} wide", ground.name(item, Some(self.net)), mm(track.width));
        let least =
            needed.map_or_else(|| format!("more than {}", mm(WIDEST)), |needed| format!("at least {}", mm(needed)));
        let others = match others {
            0 => String::new(),
            1 => "; another track of this net is too narrow, too".into(),
            others => format!("; {others} other tracks of this net are too narrow, too"),
        };
        Finding {
            items: vec![item],
            at: Point::nm(i64::midpoint(track.from.x, track.to.x), i64::midpoint(track.from.y, track.to.y)),
            layer: Some(Layer::Copper(track.layer)),
            sizes: Some(Sizes { measured: track.width, needed: needed.unwrap_or(WIDEST) }),
            text: self.sentence(&what, &least, &others),
        }
    }

    fn at_vias(&self, crossing: &Crossing, others: usize) -> Finding {
        let count = crossing.vias.len();
        let what = match count {
            1 => format!("only one via of {} joins its layers here", self.net),
            count => format!("only {count} vias of {} join its layers here", self.net),
        };
        let needed = (count as f64 / crossing.share()).ceil();
        let others = match others {
            0 => String::new(),
            1 => "; there are too few at another place of this net, too".into(),
            others => format!("; there are too few at {others} other places of this net, too"),
        };
        Finding {
            items: crossing.vias.iter().take(MAX_PROBLEM_ITEMS).map(|via| BoardItem::Via(via.id)).collect(),
            at: crossing.vias[0].at,
            layer: None,
            sizes: None,
            text: self.sentence(&what, &format!("at least {needed} of them"), &others),
        }
    }
}

fn section(width: Option<Length>, thickness: Length) -> f64 {
    width.unwrap_or(WIDEST).mm() * thickness.mm()
}

/// How wide a track has to be to get no warmer than that by either table. `None` for more than 10 mm.
fn width_for_current(current: Quantity, warmer_by: u8, thickness: Length) -> Option<Length> {
    let (current, warmer_by, thickness) = (current.get(), f64::from(warmer_by), thickness.mm());
    // A fit of the charts of IPC-2152 by Brooks and Adam. What it says about inner layers asks for less with the copper
    // that manufacturers have there, up to the width where the charts end.
    let by_charts = (0.080_06 * current.powi(2) / (warmer_by * thickness)).powf(1.0 / 1.15);
    let by_formula = (current / (0.048 * warmer_by.powf(0.44))).powf(1.0 / 0.725) / (1550.0 * thickness);
    let width = by_charts.max(by_formula);
    (width <= WIDEST.mm()).then(|| Length::from_um((width * 1_000.0).ceil() as i64))
}

/// The one that misses the most comes first, and of several alike the one that lay there first. So what the user
/// accepted stays accepted when more of them follow.
fn too_narrow<'a>(
    ground: &Ground,
    demand: &Demand,
    tracks: impl Iterator<Item = &'a Track>,
) -> Vec<(&'a Track, Option<Length>)> {
    let share = |track: &Track| {
        let needed = demand.width_on(track.layer).unwrap_or(WIDEST);
        track.width.nm() as f64 / needed.nm() as f64
    };
    let mut narrow: Vec<_> = tracks.filter(|track| share(track) < NEARLY && !lies_in_copper(ground, track)).collect();
    narrow.sort_by(|a, b| share(a).total_cmp(&share(b)));
    narrow.into_iter().map(|track| (track, demand.width_on(track.layer))).collect()
}

/// Whether one pad or copper area of its net lies around all of it, so that its own width does not matter.
fn lies_in_copper(ground: &Ground, track: &Track) -> bool {
    let line = Patch::line(track.from, track.to, 0);
    let Some(bounds) = line.bounds() else { return false };
    let ends = [track.from, track.to].map(|end| Patch::disc(end, 0));
    let holds = |patch: &Patch| ends.iter().all(|end| distance(patch, end) == 0.0);
    let mut near = ground.copper.near(track.layer, bounds).filter(|shape| is_pad(shape.item) && shape.net == track.net);
    if near.any(|pad| pad.patches.iter().any(holds)) {
        return true;
    }
    let areas = ground.state.areas.iter().zip(ground.fills());
    let mut areas = areas.filter(|(area, _)| area.layer == track.layer && area.net == track.net);
    areas.any(|(_, fill)| {
        let mut edges = fill.edges_within(bounds);
        let has_ends = fill.at(track.from).is_some() && fill.at(track.to).is_some();
        has_ends && !edges.any(|[from, to]| distance(&Patch::line(from, to, 0), &line) == 0.0)
    })
}
