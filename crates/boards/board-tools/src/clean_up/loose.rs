//! Tracks with a loose end, and vias that join no two layers.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::Arc,
};

use allsmith_board_checker::LeadingNowhere;
use allsmith_copper_geometry::{CopperShape, distance};
use allsmith_electronics_model::{Bounds, NetName, Patch, Point, Track, TrackId};
use allsmith_electronics_state::BoardItem;

use super::{is_of, joined::Joined};
use crate::{
    draft::Draft,
    geometry::{Line, SNAP, crossing, is_on, nearest_part, point_at},
    in_the_way::in_the_way,
};

type Found<'a> = (&'a CopperShape, Point);

#[derive(Default)]
pub struct Loose {
    pub gone: Vec<BoardItem>,
    pub shortened: Vec<Arc<Track>>,
    /// Without them, others would come apart.
    pub holding: Vec<BoardItem>,
    /// They could be shorter if they broke no rule of the board.
    pub against_rules: Vec<BoardItem>,
}

/// `doubled` is about to go as well.
pub fn find(draft: &Draft, nets: &BTreeSet<NetName>, doubled: &HashSet<BoardItem>) -> Loose {
    let mut gone = doubled.clone();
    let holding = take_away(draft, nets, &mut gone);
    let tracks: HashMap<TrackId, &Track> =
        draft.state.board.tracks.iter().map(|track| (track.id, track.as_ref())).collect();
    let mut loose = Loose { gone: gone.difference(doubled).copied().collect(), ..Loose::default() };
    for (item, end) in holding {
        let track = if let BoardItem::Track(id) = item { tracks.get(&id) } else { None };
        match track.and_then(|track| cut_back(draft, track, end, &gone)) {
            Some(shorter) => loose.shortened.push(Arc::new(shorter)),
            None => loose.holding.push(item),
        }
    }
    let obstacles = in_the_way(&draft.state, &draft.copper, &loose.shortened, &[]);
    loose.shortened.retain(|track| !obstacles.contains_key(&BoardItem::Track(track.id)));
    loose.against_rules.extend(obstacles.into_keys());
    loose
}

/// Adds whatever nobody misses to what is gone. The others are left, tracks with their loose end.
fn take_away(draft: &Draft, nets: &BTreeSet<NetName>, gone: &mut HashSet<BoardItem>) -> BTreeMap<BoardItem, Point> {
    let finder = LeadingNowhere::new(&draft.state, &draft.copper);
    let mut joined = Joined::new(&draft.copper);
    let mut holding = BTreeMap::new();
    // Only what lies where something went away can have come loose since.
    let mut freed: Option<Vec<Bounds>> = None;
    loop {
        let found = finder.find(
            |shape| {
                is_of(nets, shape)
                    && !gone.contains(&shape.item)
                    && !holding.contains_key(&shape.item)
                    && freed.as_ref().is_none_or(|freed| freed.iter().any(|bounds| bounds.overlaps(&shape.bounds)))
            },
            |item| gone.contains(&item),
        );
        if found.is_empty() {
            return holding;
        }
        let mut of_nets: BTreeMap<&NetName, Vec<Found>> = BTreeMap::new();
        for (shape, end) in &found {
            of_nets.entry(shape.net.as_ref().expect("only those of nets are meant")).or_default().push((*shape, *end));
        }
        for (net, found) in of_nets {
            take(&mut joined, net, &found, gone, &mut holding);
        }
        let went = found.iter().filter(|(shape, _)| gone.contains(&shape.item));
        freed = Some(went.map(|(shape, _)| shape.bounds).collect());
    }
}

/// Takes them all away at once if the rest of the net stays joined, and otherwise as many of them as possible.
fn take<'a>(
    joined: &mut Joined<'a>,
    net: &'a NetName,
    found: &[Found<'a>],
    gone: &mut HashSet<BoardItem>,
    holding: &mut BTreeMap<BoardItem, Point>,
) {
    gone.extend(found.iter().map(|(shape, _)| shape.item));
    if joined.stays(net, gone) {
        return;
    }
    for (shape, _) in found {
        gone.remove(&shape.item);
    }
    if let [(shape, end)] = found {
        holding.insert(shape.item, *end);
        return;
    }
    let (first, second) = found.split_at(found.len() / 2);
    take(joined, net, first, gone, holding);
    take(joined, net, second, gone, holding);
}

/// The same track up to the last thing that it touches.
fn cut_back(draft: &Draft, track: &Track, loose: Point, gone: &HashSet<BoardItem>) -> Option<Track> {
    let is_forward = track.to == loose;
    let line = if is_forward { [track.from, track.to] } else { [track.to, track.from] };
    let end = last_contact(draft, track, line, gone)?;
    if line[0].distance(end) < track.width.nm() as f64 || end.distance(loose) <= SNAP {
        return None;
    }
    let shorter = track.clone();
    Some(if is_forward { Track { to: end, ..shorter } } else { Track { from: end, ..shorter } })
}

/// On the middle of the track. None if there is no telling where it touches something.
fn last_contact(draft: &Draft, track: &Track, line: Line, gone: &HashSet<BoardItem>) -> Option<Point> {
    let (copper, net) = (&draft.copper, track.net.as_ref()?);
    let whole = Patch::line(line[0], line[1], track.width.nm());
    let others = copper.near(track.layer, whole.bounds()?).filter(|other| {
        other.item != BoardItem::Track(track.id) && other.net.as_ref() == Some(net) && !gone.contains(&other.item)
    });
    let mut last = (0.0, line[0]);
    let touching = others.flat_map(|other| &other.patches).filter(|patch| distance(patch, &whole) == 0.0);
    for patch in touching {
        let contact = contact(line, patch)?;
        if distance(patch, &Patch::disc(contact, whole.radius)) > 0.0 {
            return None;
        }
        last = later(line, last, contact);
    }
    let pieces = copper.pieces_touched(net, track.layer, &whole);
    for piece in &pieces {
        let region = &draft.state.areas[piece.area].pieces[piece.piece];
        let edges = region.rings().flat_map(edges_of);
        let is_inside = |at| copper.pieces_touched(net, track.layer, &Patch::disc(at, 0)).contains(piece);
        let corners = || region.rings().flatten().copied();
        let part = last_stretch(line, edges, is_inside).or_else(|| beside(line, corners()))?;
        last = later(line, last, point_at(line, part));
    }
    // It may have touched one more piece of an area only with its side.
    let shorter = Patch::line(line[0], last.1, track.width.nm());
    (copper.pieces_touched(net, track.layer, &shorter) == pieces).then_some(last.1)
}

fn later(line: Line, last: (f64, Point), contact: Point) -> (f64, Point) {
    let part = nearest_part(line, contact);
    if part > last.0 { (part, contact) } else { last }
}

/// Where a line best meets a piece of copper that touches it.
fn contact(line: Line, patch: &Patch) -> Option<Point> {
    let nearest = |points: &[Point]| beside(line, points.iter().copied());
    let corners = &patch.core[..];
    let part = match corners {
        [from, to] => crossing(line, [*from, *to]).or_else(|| nearest(corners)),
        [_, _, ..] => last_stretch(line, edges_of(corners), |at| is_on(std::slice::from_ref(patch), at))
            .or_else(|| nearest(corners)),
        _ => nearest(corners),
    };
    let at = point_at(line, part?);
    // Two tracks that meet in exactly one point can be joined later.
    Some(corners.iter().copied().find(|corner| corner.distance(at) <= SNAP).unwrap_or(at))
}

/// How far along the line the nearest of these points lies. Of two that are as near the farther one.
fn beside(line: Line, points: impl Iterator<Item = Point>) -> Option<f64> {
    let parts = points.map(|point| {
        let part = nearest_part(line, point);
        (point_at(line, part).distance(point), part)
    });
    let better = |a: (f64, f64), b: (f64, f64)| {
        let is_same = (a.0 - b.0).abs() <= SNAP;
        if is_same && b.1 > a.1 || !is_same && b.0 < a.0 { b } else { a }
    };
    parts.reduce(better).map(|(_, part)| part)
}

/// The middle of the last part of the line that lies inside.
fn last_stretch(line: Line, edges: impl Iterator<Item = Line>, is_inside: impl Fn(Point) -> bool) -> Option<f64> {
    let mut parts: Vec<f64> = edges.filter_map(|edge| crossing(line, edge)).chain([0.0, 1.0]).collect();
    parts.sort_by(f64::total_cmp);
    let length = line[0].distance(line[1]);
    let stretches = parts.windows(2).rev().filter(|ends| (ends[1] - ends[0]) * length > SNAP);
    stretches.map(|ends| f64::midpoint(ends[0], ends[1])).find(|part| is_inside(point_at(line, *part)))
}

fn edges_of(corners: &[Point]) -> impl Iterator<Item = Line> {
    corners.iter().zip(corners.iter().cycle().skip(1)).map(|(from, to)| [*from, *to])
}
