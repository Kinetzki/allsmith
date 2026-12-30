//! Puts single lines together to closed outlines.

use std::{
    collections::{HashMap, HashSet},
    f64::consts::TAU,
    mem,
};

use allsmith_doc_model::Point2;
use allsmith_electronics_model::{Length, Point};
use allsmith_sketch_outline::{Segment, SegmentKind};

use super::{SAME, extent};

/// An end that is this close to another one or to a line belongs there, in nanometres.
const GAP: i64 = 60_000;
/// The same in millimetres.
const NEAR: f64 = GAP as f64 / 1e6;
/// Many lines touch an arc where they end on it. So its direction is that a little behind its start, in millimetres.
const BEHIND: f64 = 1e-3;

/// A straight line, or an arc over a point between its ends.
#[derive(Debug, Clone, Copy)]
pub struct Line {
    pub from: Point,
    pub over: Option<Point>,
    pub to: Point,
}

impl Line {
    /// Both halves of a circle.
    pub fn around(center: Point, radius: Length) -> [Self; 2] {
        let at = |x: i64, y: i64| Point::nm(center.x + x * radius.nm(), center.y + y * radius.nm());
        [1, -1].map(|side| Self { from: at(side, 0), over: Some(at(0, side)), to: at(-side, 0) })
    }

    fn between(&self, from: Point, to: Point) -> Self {
        let middle = || Segment { start: from.mm(), end: to.mm(), ..self.segment() }.middle();
        Self { from, over: self.over.map(|_| whole(middle())), to }
    }

    fn reversed(self) -> Self {
        Self { from: self.to, to: self.from, ..self }
    }

    fn segment(&self) -> Segment {
        let (from, to) = (self.from.mm(), self.to.mm());
        self.over.map_or_else(|| Segment::line(from, to), |over| Segment::through(from, over.mm(), to))
    }

    /// Where it leaves its start, as an angle.
    fn direction(&self) -> f64 {
        let segment = self.segment();
        let [x, y] = segment.direction();
        let turn = match segment.kind {
            SegmentKind::Line => 0.0,
            _ if segment.clockwise => -BEHIND / segment.radius,
            _ => BEHIND / segment.radius,
        };
        (y + turn * x).atan2(x - turn * y)
    }
}

fn whole(place: Point2) -> Point {
    let [x, y] = place.map(|side| (side * 1e6).round() as i64);
    Point::nm(x, y)
}

/// How many lines end at each place.
fn ends(lines: &[Line]) -> HashMap<Point, usize> {
    let mut ends = HashMap::new();
    for end in lines.iter().flat_map(|line| [line.from, line.to]) {
        *ends.entry(end).or_default() += 1;
    }
    ends
}

/// Lines that are drawn twice are one, and those that lead nowhere are none.
fn without_copies(lines: impl Iterator<Item = Line>) -> Vec<Line> {
    let mut known = HashSet::new();
    let is_new = |line: &Line| known.insert((line.from.min(line.to), line.from.max(line.to), line.over));
    lines.filter(|line| line.from != line.to).filter(is_new).collect()
}

/// Brings loose ends to others that they nearly meet, the closest first.
pub fn joined(lines: &[Line]) -> Vec<Line> {
    let lines = without_copies(lines.iter().copied());
    let ends = ends(&lines);
    let is_loose = |end: &Point| ends[end] == 1;
    let mut places: Vec<Point> = ends.keys().copied().collect();
    places.sort_unstable();
    let mut pairs = Vec::new();
    for (index, end) in places.iter().enumerate() {
        let beside = places[index + 1..].iter().take_while(|other| other.x - end.x <= GAP);
        // Where many ends lie in one place, a few of them are enough.
        let close = beside.filter(|other| (other.y - end.y).abs() <= GAP).take(8);
        pairs.extend(close.map(|other| (end.distance(*other), *end, *other)));
    }
    pairs.retain(|(distance, ..)| *distance <= GAP as f64);
    pairs.sort_by(|(one, ..), (other, ..)| one.total_cmp(other));
    let mut moved: HashMap<Point, Point> = HashMap::new();
    for (_, one, other) in pairs {
        let (end, to) = if is_loose(&other) { (other, one) } else { (one, other) };
        if is_loose(&end) && !moved.contains_key(&end) && moved.get(&to).is_none_or(|place| *place == to) {
            moved.extend([(to, to), (end, to)]);
        }
    }
    let place = |end: Point| moved.get(&end).copied().unwrap_or(end);
    without_copies(lines.iter().map(|line| Line { from: place(line.from), to: place(line.to), ..*line }))
}

/// Splits lines where others end on them.
pub fn split(lines: &[Line]) -> Vec<Line> {
    let mut places: Vec<Point> = ends(lines).into_keys().collect();
    places.sort_unstable();
    let places: Vec<(Point2, Point)> = places.into_iter().map(|place| (place.mm(), place)).collect();
    let pieces = lines.iter().flat_map(|line| {
        let segment = line.segment();
        let length = segment.length();
        let [low, high] = extent(&[segment]);
        let first = places.partition_point(|([x, _], _)| *x < low[0] - NEAR);
        let beside = places[first..].iter().take_while(|([x, _], _)| *x <= high[0] + NEAR);
        let beside = beside.filter(|([_, y], _)| (low[1] - NEAR..=high[1] + NEAR).contains(y));
        let mut corners: Vec<(f64, Point)> = Vec::new();
        corners.extend(beside.filter_map(|(at, place)| Some((along(&segment, length, *at)?, *place))));
        corners.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        let mut from = line.from;
        let ends = corners.into_iter().map(|(_, corner)| corner).chain([line.to]);
        ends.map(|to| line.between(mem::replace(&mut from, to), to)).collect::<Vec<_>>()
    });
    without_copies(pieces)
}

/// How far along a line of this length a place lies, in millimetres, if it is close to the line but not to its ends.
fn along(line: &Segment, length: f64, place: Point2) -> Option<f64> {
    let way = |from: Point2, to: Point2| [to[0] - from[0], to[1] - from[1]];
    let turned = |from: Point2, to: Point2| [from[0] * to[0] + from[1] * to[1], from[0] * to[1] - from[1] * to[0]];
    let along = if line.kind == SegmentKind::Line {
        let [along, beside] = turned(way(line.start, line.end), way(line.start, place));
        (beside.abs() <= NEAR * length).then(|| along / length)
    } else {
        let outwards = way(line.center, place);
        let [x, y] = turned(way(line.center, line.start), outwards);
        let turn = || if line.clockwise { -y } else { y }.atan2(x).rem_euclid(TAU);
        let beside = outwards[0].hypot(outwards[1]) - line.radius;
        (beside.abs() <= NEAR).then(|| turn() * line.radius)
    };
    along.filter(|along| *along > NEAR && *along < length - NEAR)
}

/// Every closed outline that the lines form: around each area between them, and around all of them.
pub fn rings(lines: &[Line]) -> Vec<Vec<Segment>> {
    let lines = without_loose_ends(lines.to_vec());
    let ways: Vec<Line> = lines.iter().flat_map(|line| [*line, line.reversed()]).collect();
    let mut leaving: HashMap<Point, Vec<(f64, usize)>> = HashMap::new();
    for (index, way) in ways.iter().enumerate() {
        leaving.entry(way.from).or_default().push((way.direction(), index));
    }
    // Along both sides of every line, and at each corner to the next line clockwise.
    let mut next = vec![0; ways.len()];
    for around in leaving.values_mut() {
        around.sort_by(|(one, _), (other, _)| one.total_cmp(other));
        for (position, (_, way)) in around.iter().enumerate() {
            let (_, clockwise) = around[(position + around.len() - 1) % around.len()];
            // The way back along a line has the number beside it.
            next[way ^ 1] = clockwise;
        }
    }
    let mut is_done = vec![false; ways.len()];
    let mut rings = Vec::new();
    for start in 0..ways.len() {
        let mut ring = Vec::new();
        let mut way = start;
        while !is_done[way] {
            is_done[way] = true;
            ring.push(ways[way]);
            way = next[way];
        }
        take_apart(ring, &mut rings);
    }
    rings.iter().map(|ring| segments(ring)).collect()
}

/// Only the lines that are part of something closed, or lead from one such thing to another.
fn without_loose_ends(mut lines: Vec<Line>) -> Vec<Line> {
    let mut at: HashMap<Point, Vec<usize>> = HashMap::new();
    for (index, line) in lines.iter().enumerate() {
        for end in [line.from, line.to] {
            at.entry(end).or_default().push(index);
        }
    }
    let mut loose: Vec<Point> = at.iter().filter(|(_, lines)| lines.len() == 1).map(|(end, _)| *end).collect();
    let mut gone = HashSet::new();
    while let Some(end) = loose.pop() {
        let Some(line) = at.get(&end).and_then(|lines| lines.iter().find(|line| !gone.contains(*line))).copied() else {
            continue;
        };
        gone.insert(line);
        let other = if lines[line].from == end { lines[line].to } else { lines[line].from };
        if at[&other].iter().filter(|line| !gone.contains(*line)).count() == 1 {
            loose.push(other);
        }
    }
    let mut index = 0..;
    lines.retain(|_| !gone.contains(&index.next().expect("it never ends")));
    lines
}

/// Where a ring comes back to a corner, one ring ends and another goes on.
fn take_apart(ring: Vec<Line>, rings: &mut Vec<Vec<Line>>) {
    let mut path: Vec<Line> = Vec::new();
    let mut corners: HashMap<Point, usize> = HashMap::new();
    for line in ring {
        if let Some(first) = corners.get(&line.from).copied() {
            let part = path.split_off(first);
            corners.retain(|_, position| *position < first);
            rings.push(part);
        }
        corners.insert(line.from, path.len());
        path.push(line);
    }
    rings.extend((!path.is_empty()).then_some(path));
}

/// Lines that go on in the same way become one, so that no edge is seen between them.
fn segments(ring: &[Line]) -> Vec<Segment> {
    let mut segments: Vec<Segment> = Vec::new();
    for segment in ring.iter().map(Line::segment) {
        match segments.last_mut() {
            Some(last) if goes_on(last, &segment) => last.end = segment.end,
            _ => segments.push(segment),
        }
    }
    if let [first, .., last] = &mut *segments
        && goes_on(last, first)
    {
        first.start = last.start;
        segments.pop();
    }
    match &*segments {
        [round] if round.kind == SegmentKind::Arc => vec![Segment::circle(round.center, round.radius)],
        _ => segments,
    }
}

fn goes_on(line: &Segment, next: &Segment) -> bool {
    let way = |from: Point2, to: Point2| [to[0] - from[0], to[1] - from[1]];
    if line.kind != next.kind {
        return false;
    }
    if line.kind == SegmentKind::Arc {
        let [x, y] = way(line.center, next.center);
        return line.clockwise == next.clockwise && x.hypot(y) < SAME && (line.radius - next.radius).abs() < SAME;
    }
    let (before, after, all) = (way(line.start, line.end), way(next.start, next.end), way(line.start, next.end));
    let beside = (all[0] * before[1] - all[1] * before[0]).abs() / all[0].hypot(all[1]);
    let is_forward = before[0] * after[0] + before[1] * after[1] > 0.0;
    is_forward && beside < SAME
}
