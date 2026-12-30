//! Tracks that cross a cut in the ground of the next layer. What flows back below a fast signal has to go around it
//! (A796).

use std::collections::{BTreeMap, BTreeSet, HashMap};

use allsmith_copper_geometry::{Copper, RegionMap, Union, distance};
use allsmith_electronics_model::{
    Board, Bounds, CopperLayer, Layer, Length, NetName, Patch, Point, Region, Track, limits::MAX_PROBLEM_ITEMS,
};
use allsmith_electronics_state::{BoardItem, BoardRule, BoardState};

use crate::{
    findings::{Finding, Findings},
    ground::{Ground, SNAP, classes_of},
    names::{about, listed},
};

/// A board with fewer has no layer for the ground alone, and nearly every track on it crosses a cut. Only nets that need
/// the ground count there (A916).
const LAYERS_FOR_GROUND: u8 = 4;
/// Around a shorter cut nothing has to go far (A917).
const LEAST_WAY: f64 = 5e6;
/// From the copper around a hole to the ground, which keeps away from it.
const AROUND_HOLES: i64 = 1_000_000;
/// Of the places where the tracks of one net leave the ground together. All pairs of them are looked at.
const MOST_ENDS: usize = 16;

/// One finding for each net, at the cut with the longest way around it.
pub fn check(ground: &Ground, findings: &mut Findings) {
    let mut of_nets: BTreeMap<&NetName, Vec<Cut>> = BTreeMap::new();
    for cut in cuts(ground) {
        of_nets.entry(cut.net).or_default().push(cut);
    }
    for mut cuts in of_nets.into_values() {
        cuts.sort_by(|a, b| b.way.total_cmp(&a.way));
        findings.add(BoardRule::GroundCut, || cuts[0].describe(cuts.len() - 1));
    }
}

/// Where nobody looks for cuts, in words without a full stop.
pub fn not_judged(board: &Board) -> Option<String> {
    let classes = board.rules.classes.iter().map(|named| &named.class);
    if board.copper_layers < LAYERS_FOR_GROUND && !classes.chain([&board.rules.default]).any(|class| class.needs_ground)
    {
        let nobody = "cuts in the ground, because on a board with two layers a net class has to ask for it";
        return (!board.tracks.is_empty()).then(|| nobody.into());
    }
    let grounds = board.areas.iter().filter(|area| area.kind.net().is_some_and(NetName::is_ground));
    let grounds: Vec<_> = grounds.map(|area| &area.layers).collect();
    let has_ground = |layer| grounds.iter().any(|layers| layers.contains(Layer::Copper(layer)));
    let mut layers: BTreeSet<CopperLayer> = checked(board).map(|(_, track)| track.layer).collect();
    layers.retain(|layer| !next_to(*layer, board).any(has_ground));
    let layers: Vec<_> = layers.into_iter().collect();
    let nobody = || {
        let layers = listed(&layers, "layer");
        format!("cuts in the ground for tracks on {layers}, because the layers next to them have none")
    };
    (!layers.is_empty()).then(nobody)
}

/// The tracks that cuts are looked for below, with their nets.
fn checked<'a>(board: &'a Board) -> impl Iterator<Item = (&'a NetName, &'a Track)> {
    let class_of = classes_of(&board.rules);
    let has_layer = board.copper_layers >= LAYERS_FOR_GROUND;
    // To tell ground by its name takes longer than all that is asked about most tracks.
    let mut known: HashMap<&NetName, bool> = HashMap::new();
    let mut is_checked = move |net: &&'a NetName| {
        let is_checked = || (has_layer || class_of(net).needs_ground) && !net.is_ground();
        *known.entry(*net).or_insert_with(is_checked)
    };
    board.tracks.iter().filter_map(move |track| Some((track.net.as_ref().filter(&mut is_checked)?, &**track)))
}

/// The layers above and below this one.
fn next_to(layer: CopperLayer, board: &Board) -> impl Iterator<Item = CopperLayer> {
    let stack = CopperLayer::stack(board.copper_layers);
    stack
        .clone()
        .zip(stack.skip(1))
        .filter_map(move |(above, below)| if above == layer { Some(below) } else { (below == layer).then_some(above) })
}

fn cuts<'a>(ground: &'a Ground) -> Vec<Cut<'a>> {
    let board = &ground.state.board;
    let mut of_layers: BTreeMap<CopperLayer, Vec<_>> = BTreeMap::new();
    for (net, track) in checked(board) {
        of_layers.entry(track.layer).or_default().push((net, track));
    }
    if of_layers.is_empty() {
        return Vec::new();
    }
    let planes = planes(ground);
    let mut cuts = Vec::new();
    for (layer, tracks) in of_layers {
        let next: Vec<&Plane> = next_to(layer, board).filter_map(|layer| planes.get(&layer)).collect();
        if next.is_empty() {
            continue;
        }
        let gaps: Vec<Gap> = tracks.into_iter().flat_map(|(net, track)| gaps(net, track, &next)).collect();
        let found = joined(&gaps).into_iter().filter_map(|gaps| Cut::below(&gaps, &next));
        cuts.extend(found.filter(|cut| !cut.is_around_own_holes(ground.copper)));
    }
    cuts
}

/// The ground on one layer.
struct Plane<'a> {
    layer: CopperLayer,
    maps: Vec<&'a RegionMap>,
    /// The edges of its pieces and of the holes in them, the small ones first. Most cuts lie around a hole.
    rings: Vec<(Bounds, &'a [Point])>,
}

/// The layer of each filled area of ground, and its position among the areas.
fn grounds(state: &BoardState) -> impl Iterator<Item = (CopperLayer, usize)> {
    let areas = state.areas.iter().enumerate();
    let grounds =
        areas.filter(|(_, area)| !area.pieces.is_empty() && area.net.as_ref().is_some_and(NetName::is_ground));
    grounds.map(|(index, area)| (area.layer, index))
}

fn planes<'a>(ground: &'a Ground) -> BTreeMap<CopperLayer, Plane<'a>> {
    let mut planes = BTreeMap::new();
    for (layer, index) in grounds(ground.state) {
        let plane = planes.entry(layer).or_insert_with(|| Plane { layer, maps: Vec::new(), rings: Vec::new() });
        let rings = ground.state.areas[index].pieces.iter().flat_map(Region::rings);
        plane.rings.extend(rings.filter_map(|ring| Some((Bounds::of(ring.iter().copied())?.grown(SNAP), ring))));
        plane.maps.push(&ground.fills()[index]);
    }
    for plane in planes.values_mut() {
        plane.rings.sort_by_key(|(Bounds { min, max }, _)| max.x - min.x + max.y - min.y);
    }
    planes
}

impl Plane<'_> {
    /// How far it is at least from one place on the edge of the ground to another one. If the same edge leads there,
    /// it goes around what lies between them, and so does the way, on one side or the other. Infinite if it does not.
    /// A way below `least` can be even shorter than told.
    fn way_around(&self, [from, to]: [Point; 2], least: f64) -> f64 {
        let straight = from.distance(to);
        let around = |corner: &Point| from.distance(*corner) + corner.distance(to);
        let rings = self.rings.iter().filter(|(bounds, _)| bounds.contains(from) && bounds.contains(to));
        let mut ways = rings.filter_map(|(_, ring)| {
            let place = |point| (0..ring.len()).find(|at| lies_on(point, [ring[*at], ring[(at + 1) % ring.len()]]));
            let (one, other) = (place(from)?, place(to)?);
            let (first, last) = (one.min(other), one.max(other));
            // The edge of a large area has thousands of corners, and mostly the few on one side tell enough.
            let mut sides = [[&ring[first + 1..=last], &[]], [&ring[last + 1..], &ring[..=first]]];
            sides.sort_by_key(|side| side.iter().map(|corners| corners.len()).sum::<usize>());
            let [few, mut many] = sides.map(|side| side.into_iter().flatten().map(around));
            let way = few.fold(straight, f64::max);
            let shorter = |far: f64, corner: f64| (corner < way).then_some(far.max(corner));
            Some(if way < least { way } else { many.try_fold(straight, shorter).unwrap_or(way) })
        });
        ways.next().unwrap_or(f64::INFINITY)
    }
}

fn lies_on(point: Point, [a, b]: [Point; 2]) -> bool {
    let is_near = |at: i64, a: i64, b: i64| (a.min(b) - SNAP..=a.max(b) + SNAP).contains(&at);
    is_near(point.x, a.x, b.x)
        && is_near(point.y, a.y, b.y)
        && distance(&Patch::disc(point, SNAP), &Patch::line(a, b, 0)) == 0.0
}

/// A part of a track without ground next to it.
#[derive(Clone, Copy)]
struct Gap<'a> {
    net: &'a NetName,
    track: &'a Track,
    ends: [End; 2],
}

#[derive(Clone, Copy)]
enum End {
    /// Here the ground goes on.
    Ground(Point),
    /// Here the track ends, and another one can go on.
    Track(Point),
}

fn gaps<'a>(net: &'a NetName, track: &'a Track, next: &[&Plane]) -> Vec<Gap<'a>> {
    let (from, to) = (track.from, track.to);
    let Some(bounds) = Bounds::of([from, to]).filter(|_| from != to) else { return Vec::new() };
    let at = |part: f64| {
        let between = |a: i64, b: i64| a + ((b - a) as f64 * part).round() as i64;
        Point::nm(between(from.x, to.x), between(from.y, to.y))
    };
    let maps = || next.iter().flat_map(|plane| &plane.maps);
    let edges = maps().flat_map(|map| map.edges_within(bounds));
    let mut parts: Vec<f64> = edges.filter_map(|edge| crossing([from, to], edge)).chain([0.0, 1.0]).collect();
    parts.sort_by(f64::total_cmp);
    parts.dedup();
    let mut gaps: Vec<[f64; 2]> = Vec::new();
    for part in parts.windows(2) {
        if maps().any(|map| map.at(at(f64::midpoint(part[0], part[1]))).is_some()) {
            continue;
        }
        match gaps.last_mut() {
            Some(last) if last[1] == part[0] => last[1] = part[1],
            _ => gaps.push([part[0], part[1]]),
        }
    }
    let end = |part: f64| if part == 0.0 || part == 1.0 { End::Track(at(part)) } else { End::Ground(at(part)) };
    gaps.into_iter().map(|parts| Gap { net, track, ends: parts.map(end) }).collect()
}

/// Where a line meets another one, as a part of its length.
fn crossing([from, to]: [Point; 2], [a, b]: [Point; 2]) -> Option<f64> {
    let cross = |a: Point, b: Point| i128::from(a.x) * i128::from(b.y) - i128::from(a.y) * i128::from(b.x);
    let (way, edge, apart) = (to - from, b - a, a - from);
    let turn = cross(way, edge) as f64;
    // Lines beside each other never meet, and those in each other meet the next edge as well.
    let parts = [cross(apart, edge), cross(apart, way)].map(|part| part as f64 / turn);
    let is_met = turn != 0.0 && parts.iter().all(|part| (0.0..=1.0).contains(part));
    is_met.then_some(parts[0])
}

/// Those together that go on in each other.
fn joined<'a>(gaps: &[Gap<'a>]) -> Vec<Vec<Gap<'a>>> {
    let mut union = Union::new(gaps.len());
    let mut known: HashMap<(&NetName, Point), usize> = HashMap::new();
    for (index, gap) in gaps.iter().enumerate() {
        for end in gap.ends {
            if let End::Track(at) = end {
                union.join(index, *known.entry((gap.net, at)).or_insert(index));
            }
        }
    }
    union.groups().into_iter().map(|members| members.into_iter().map(|index| gaps[index]).collect()).collect()
}

/// Where tracks leave the ground and come back to it.
struct Cut<'a> {
    net: &'a NetName,
    tracks: Vec<&'a Track>,
    /// Those of the ground.
    layers: Vec<CopperLayer>,
    ends: [Point; 2],
    /// In nanometres. Infinite if the ground ends in one piece and goes on in another.
    way: f64,
}

impl<'a> Cut<'a> {
    /// `None` if the tracks do not come back, or if there is a short way for what flows back.
    fn below(gaps: &[Gap<'a>], next: &[&Plane]) -> Option<Self> {
        let ends = gaps.iter().flat_map(|gap| gap.ends).filter_map(|end| match end {
            End::Ground(at) => Some(at),
            End::Track(_) => None,
        });
        let ends: Vec<_> = ends.take(MOST_ENDS).collect();
        let pairs =
            ends.iter().enumerate().flat_map(|(index, one)| ends[index + 1..].iter().map(|other| [*one, *other]));
        let longest = pairs.fold(None, |longest, ends| {
            let least = longest.map_or(LEAST_WAY, |(_, way)| way);
            let way = next.iter().map(|plane| plane.way_around(ends, least)).fold(f64::INFINITY, f64::min);
            if way >= least { Some((ends, way)) } else { longest }
        });
        let (ends, way) = longest?;
        let mut tracks: Vec<_> = gaps.iter().map(|gap| gap.track).collect();
        tracks.dedup_by_key(|track| track.id);
        let layers = next.iter().map(|plane| plane.layer).collect();
        Some(Self { net: gaps[0].net, tracks, layers, ends, way })
    }

    /// The ground keeps away from every hole with copper in it. So a track over a row of those of its own net leaves it
    /// there, and nothing else is meant by it.
    fn is_around_own_holes(&self, copper: &Copper) -> bool {
        let layer = self.tracks[0].layer;
        self.ends.iter().all(|end| {
            let around = Patch::disc(*end, AROUND_HOLES);
            let near = around.bounds().into_iter().flat_map(|bounds| copper.near(layer, bounds));
            let mut near = near.filter(|shape| shape.net.as_ref() == Some(self.net));
            near.any(|shape| {
                shape.patches.iter().any(|patch| distance(patch, &around) == 0.0)
                    && copper.holes_near(shape.bounds).any(|hole| hole.is_plated && hole.item == shape.item)
            })
        })
    }

    fn describe(&self, others: usize) -> Finding {
        let Self { net, tracks, layers, ends: [from, to], way } = self;
        let width = about(Length::from_nm(from.distance(*to).round() as i64));
        let layers = layers.iter().map(ToString::to_string).collect::<Vec<_>>().join(" and ");
        let cut = if way.is_finite() {
            let way = format!("what flows back has to go at least {:.1} mm around it", way / 1e6);
            format!("a cut of {width} in the ground on {layers}, and {way}")
        } else {
            format!("a cut of {width} between two pieces of the ground on {layers}")
        };
        let others = match others {
            0 => String::new(),
            1 => "; it crosses another cut, too".into(),
            others => format!("; it crosses {others} other cuts, too"),
        };
        Finding {
            items: tracks.iter().take(MAX_PROBLEM_ITEMS).map(|track| BoardItem::Track(track.id)).collect(),
            at: Point::nm(i64::midpoint(from.x, to.x), i64::midpoint(from.y, to.y)),
            layer: Some(Layer::Copper(tracks[0].layer)),
            sizes: None,
            text: format!("the track of {net} crosses {cut}{others}"),
        }
    }
}
