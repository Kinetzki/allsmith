//! Rows of vias on both sides of tracks, which shield them (A787).

use std::sync::Arc;

use allsmith_copper_geometry::{Copper, distance};
use allsmith_electronics_model::{Length, NetName, Patch, Point, Track, Via};
use allsmith_electronics_state::{BoardItem, BoardState};

use crate::{
    Outcome, ToolError,
    geometry::{Line, crossing, turn, vector},
    settled::Settled,
    vias::{Fault, MOST, Places, Tally, ViaSize, is_nearer},
};

const USUAL: Length = Length::from_um(2_000);
/// Places that are looked at between two vias.
const STEPS: i64 = 20;
/// Places on the way are rounded to whole nanometres.
const ROUNDING: f64 = 2.0;

/// A straight piece of track, and how far from its middle the middles of vias lie.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Lined {
    line: Line,
    gap: f64,
}

pub fn line_with_vias(
    board: Settled,
    net: &NetName,
    names: &[String],
    spacing: Option<Length>,
) -> Result<Outcome, ToolError> {
    let Settled { state, copper, .. } = board;
    let rules = &state.board.rules;
    let size = ViaSize::from(rules.class_of(Some(net)));
    let places = Places::new(board, net, size)?;
    places.check_layers()?;
    let spacing = size.spacing(&rules.minimum, spacing, USUAL)?;
    let tracks = named(state, names)?;
    if tracks.iter().any(|track| track.net.as_ref() == Some(net)) {
        return Err(ToolError::invalid("tracks", format!("belong to {net} themselves")));
    }
    let length: f64 = tracks.iter().map(|track| track.from.distance(track.to)).sum();
    if 2.0 * length > MOST as f64 * spacing as f64 {
        let reason = format!("are so long that they would need more than {MOST} vias, which is the most at once");
        return Err(ToolError::invalid("tracks", reason));
    }
    let lined: Vec<_> = tracks.iter().map(|track| Lined::new(copper, track, net, size, state)).collect();
    let mut fence = Fence { places, lined: &lined, spacing, vias: Vec::new(), left_out: Tally::default() };
    for run in runs(&lined) {
        for side in [1.0, -1.0] {
            fence.go_along(&beside(&run, side, spacing as f64 / STEPS as f64));
        }
    }
    let Fence { places, vias, mut left_out, .. } = fence;
    let vias = places.harmless(vias, &mut left_out)?;
    Ok(places.laid(&vias, left_out))
}

/// Each of them once, in the order of the board.
fn named<'a>(state: &'a BoardState, names: &[String]) -> Result<Vec<&'a Track>, ToolError> {
    let tracks = &state.board.tracks;
    let place = |name: &String| {
        let item = name.parse();
        let found = tracks.iter().position(|track| item == Ok(BoardItem::Track(track.id)));
        found.ok_or_else(|| ToolError::NotThere { what: "track", name: name.clone() })
    };
    let mut places = names.iter().map(place).collect::<Result<Vec<_>, _>>()?;
    places.sort_unstable();
    places.dedup();
    if places.is_empty() {
        return Err(ToolError::invalid("tracks", "must name at least one"));
    }
    Ok(places.into_iter().map(|place| &*tracks[place]).collect())
}

impl Lined {
    fn new(copper: &Copper, track: &Track, net: &NetName, size: ViaSize, state: &BoardState) -> Self {
        let (own, other) = (copper.clearance_of(track.net.as_ref()), copper.clearance_of(Some(net)));
        let (needed, to_hole) = (copper.needed(own, other), state.board.rules.minimum.copper_to_hole.nm());
        let beside = (needed + size.diameter.nm() / 2).max(to_hole + size.hole.nm() / 2);
        Self { line: [track.from, track.to], gap: (track.width.nm() / 2 + beside) as f64 }
    }

    fn turned(self) -> Self {
        Self { line: [self.line[1], self.line[0]], ..self }
    }

    /// The way to the left of it that is as long as its gap, or to the right for a side of -1.
    fn aside(self, side: f64) -> [f64; 2] {
        let [x, y] = vector(self.line[1] - self.line[0]);
        let length = x.hypot(y);
        [-y, x].map(|way| way / length * self.gap * side)
    }
}

/// Tracks that lead on from each other, one after the other and all in the same direction.
fn runs(lined: &[Lined]) -> Vec<Vec<Lined>> {
    let mut left: Vec<Lined> = lined.iter().copied().filter(|one| one.line[0] != one.line[1]).collect();
    let mut runs = Vec::new();
    while !left.is_empty() {
        let is_end = |at: Point| left.iter().filter(|other| other.line.contains(&at)).count() == 1;
        let start = left.iter().position(|one| one.line.iter().any(|at| is_end(*at))).unwrap_or(0);
        let begins = is_end(left[start].line[0]);
        let first = left.remove(start);
        let mut run = vec![if begins { first } else { first.turned() }];
        while let Some(next) = left.iter().position(|one| one.line.contains(&run[run.len() - 1].line[1])) {
            let next = left.remove(next);
            run.push(if next.line[0] == run[run.len() - 1].line[1] { next } else { next.turned() });
        }
        runs.push(run);
    }
    runs
}

/// Places on one side of a run, with this distance from one to the next. Around the outside of a bend they lie on an
/// arc.
fn beside(run: &[Lined], side: f64, step: f64) -> Vec<Point> {
    let mut path = Vec::new();
    for (index, one) in run.iter().enumerate() {
        let (length, [dx, dy]) = (one.line[0].distance(one.line[1]), one.aside(side));
        let count = (length / step).ceil().max(1.0);
        let [x, y] = vector(one.line[1] - one.line[0]);
        path.extend((0..=count as usize).map(|index| {
            let part = index as f64 / count;
            one.line[0] + rounded([x * part + dx, y * part + dy])
        }));
        if let Some(next) = run.get(index + 1) {
            path.extend(around_bend(*one, *next, side, step));
        }
    }
    path
}

/// Nothing on the inside of the bend, where the ways beside both tracks cross.
fn around_bend(one: Lined, next: Lined, side: f64, step: f64) -> Vec<Point> {
    let bend = turn(one.line[1] - one.line[0], next.line[1] - next.line[0]) as f64;
    if bend * side >= 0.0 {
        return Vec::new();
    }
    let gap = one.gap.max(next.gap);
    let angle = |lined: Lined| {
        let [x, y] = lined.aside(side);
        y.atan2(x)
    };
    let (from, to) = (angle(one), angle(next));
    let whole = std::f64::consts::TAU;
    // The shorter way around, which is the one on the outside.
    let way = (to - from + 1.5 * whole).rem_euclid(whole) - 0.5 * whole;
    let count = (way.abs() * gap / step).ceil().max(1.0);
    let place = |index: usize| {
        let angle = from + way * index as f64 / count;
        one.line[1] + rounded([gap * angle.cos(), gap * angle.sin()])
    };
    (0..=count as usize).map(place).collect()
}

fn rounded([x, y]: [f64; 2]) -> Point {
    Point::nm(x.round() as i64, y.round() as i64)
}

struct Fence<'a> {
    places: Places<'a>,
    lined: &'a [Lined],
    spacing: i64,
    vias: Vec<Arc<Via>>,
    left_out: Tally,
}

impl Fence<'_> {
    /// Sets the next via as soon as it is far enough from the last one and nothing speaks against it.
    fn go_along(&mut self, path: &[Point]) {
        let mut missed: Option<(usize, Fault)> = None;
        for (index, at) in path.iter().enumerate().filter(|(_, at)| self.is_beside(**at)).collect::<Vec<_>>() {
            if self.is_taken(*at) {
                missed = None;
                continue;
            }
            let via = self.places.via(*at);
            match (self.fault(&via), missed) {
                (None, _) => {
                    self.vias.push(via);
                    missed = None;
                }
                (Some(fault), None) => missed = Some((index, fault)),
                (Some(fault), Some((since, first))) if index - since >= STEPS as usize => {
                    self.left_out.add(first, 1);
                    missed = Some((index, fault));
                }
                (Some(fault), Some((since, first))) => missed = Some((since, first.min(fault))),
            }
        }
        if let Some((_, first)) = missed {
            self.left_out.add(first, 1);
        }
    }

    /// Whether none of the tracks comes nearer than its gap, as they do on the inside of a bend.
    fn is_beside(&self, at: Point) -> bool {
        let dot = Patch::disc(at, 0);
        self.lined.iter().all(|lined| {
            let line = Patch { core: lined.line.to_vec(), radius: 0 };
            distance(&line, &dot) >= lined.gap - ROUNDING
        })
    }

    /// Whether there is a via or a pin of the net nearby already, on the same side of the tracks.
    fn is_taken(&self, at: Point) -> bool {
        let is_across = |other: Point| self.lined.iter().any(|lined| crossing([at, other], lined.line).is_some());
        let new = self.vias.iter().map(|via| via.at).filter(|other| is_nearer(*other, at, self.spacing));
        new.chain(self.places.holes_within(at, self.spacing)).any(|other| !is_across(other))
    }

    /// An area keeps away from what is in the way, so missing copper is the last reason to name.
    fn fault(&self, via: &Arc<Via>) -> Option<Fault> {
        // A via on the other side of a narrow track can be in the way, too.
        let near = self.vias.iter().filter(|other| is_nearer(other.at, via.at, self.spacing));
        let vias: Vec<_> = std::iter::once(via).chain(near).cloned().collect();
        let in_the_way = self.places.faults(&vias)[0];
        let in_pad = || self.places.is_at_pad(via.at).then_some(Fault::InPad);
        let joins_nothing = || (!self.places.is_reached(via.at)).then_some(Fault::JoinsNothing);
        in_the_way.or_else(in_pad).or_else(joins_nothing)
    }
}
