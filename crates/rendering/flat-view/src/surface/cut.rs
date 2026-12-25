//! Cuts the inside of rings into slices with level tops and bottoms.
//!
//! A line moves upwards over all rings. Between two heights where something begins, ends or crosses, the sides that it
//! meets keep their order, and what lies between two of them is inside or outside as a whole. This works for any rings,
//! however degenerate, and joins overlapping ones on the way.

use std::{collections::BTreeMap, mem};

use allsmith_electronics_model::Point;

/// How often the sides of all rings may be looked at, for each of them and in all. Drawings that make sense stay far
/// below, but rings that cross themselves everywhere would take hours and fill the memory.
const LOOKS_PER_SIDE: usize = 200;
const FEWEST_LOOKS: usize = 20_000;
const MOST_LOOKS: usize = 5_000_000;
const SLICES_PER_SIDE: usize = 10;

/// In nanometres. What is thinner is left out.
const THINNEST: f64 = 0.5;
/// By how much sides may be out of order, in nanometres.
const TOLERANCE: f64 = 1.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Slice {
    /// The ring it lies in, as an index.
    pub ring: usize,
    /// In millimetres, counterclockwise from the lower left one.
    pub corners: [[f64; 2]; 4],
}

impl Slice {
    /// Indices into the corners. A slice that ends in a point is a single triangle.
    pub fn triangles(&self) -> impl Iterator<Item = [u32; 3]> + use<> {
        let [lower_left, lower_right, upper_right, upper_left] = self.corners;
        let lower = (lower_left != lower_right).then_some([0, 1, 2]);
        let upper = (upper_left != upper_right).then_some([0, 2, 3]);
        lower.into_iter().chain(upper)
    }
}

/// Everything that at least one ring goes around, without overlaps. What lies in several rings goes to the first of
/// them. Nothing when the rings are too tangled.
pub fn slices(rings: &[Vec<Point>]) -> Option<Vec<Slice>> {
    let mut sides: Vec<Side> =
        rings.iter().enumerate().flat_map(|(ring, corners)| Side::all_of(ring, corners)).collect();
    sides.sort_by_key(|side| side.low.y);
    let mut heights: Vec<i64> = sides.iter().flat_map(|side| [side.low.y, side.high.y]).collect();
    heights.sort_unstable();
    heights.dedup();

    let mut looks = (sides.len() * LOOKS_PER_SIDE).clamp(FEWEST_LOOKS, MOST_LOOKS);
    let most_slices = sides.len() * SLICES_PER_SIDE;
    let mut waiting = sides.iter().enumerate().peekable();
    let mut met: Vec<Meeting> = Vec::new();
    let mut inside = BTreeMap::new();
    let mut growing = Growing::new(&sides);
    for strip in heights.windows(2) {
        let (mut low, high) = (strip[0], strip[1]);
        met.retain(|meeting| sides[meeting.side].high.y > low);
        while let Some((side, start)) = waiting.next_if(|(_, side)| side.low.y == low) {
            met.push(Meeting { side, below: start.low.x as f64, above: 0.0 });
        }
        while low < high {
            looks = looks.checked_sub(met.len())?;
            met.iter_mut().for_each(|meeting| meeting.above = sides[meeting.side].x_at(high));
            met.sort_by(|a, b| a.below.total_cmp(&b.below).then(a.above.total_cmp(&b.above)));
            let next = first_crossing(&met, low, high);
            if next < high {
                met.iter_mut().for_each(|meeting| meeting.above = sides[meeting.side].x_at(next));
            }
            growing.go_on(spans(&sides, &met, &mut inside), low);
            if growing.slices.len() > most_slices {
                return None;
            }
            met.iter_mut().for_each(|meeting| meeting.below = meeting.above);
            low = next;
        }
    }
    if let Some(top) = heights.last() {
        growing.go_on(Vec::new(), *top);
    }
    Some(growing.slices)
}

/// One side of a ring, seen upwards.
struct Side {
    ring: usize,
    low: Point,
    high: Point,
    /// 1 when the ring runs upwards here, otherwise -1.
    winding: i32,
}

impl Side {
    /// Level sides are left out, because they separate nothing within a strip.
    fn all_of(ring: usize, corners: &[Point]) -> impl Iterator<Item = Self> {
        let next = corners.iter().cycle().skip(1);
        corners.iter().zip(next).filter(|(from, to)| from.y != to.y).map(move |(from, to)| {
            if from.y < to.y {
                Self { ring, low: *from, high: *to, winding: 1 }
            } else {
                Self { ring, low: *to, high: *from, winding: -1 }
            }
        })
    }

    fn x_at(&self, y: i64) -> f64 {
        if y == self.high.y {
            return self.high.x as f64;
        }
        let part = (y - self.low.y) as f64 / (self.high.y - self.low.y) as f64;
        self.low.x as f64 + part * (self.high.x - self.low.x) as f64
    }
}

/// Where a side passes the bottom and the top of a strip.
struct Meeting {
    side: usize,
    below: f64,
    above: f64,
}

impl Meeting {
    fn coincides_with(&self, other: &Self) -> bool {
        (self.below - other.below).abs() < THINNEST && (self.above - other.above).abs() < THINNEST
    }
}

/// Up to which height the sides keep the order that they have at the bottom of the strip.
fn first_crossing(met: &[Meeting], low: i64, high: i64) -> i64 {
    let crossings = met.windows(2).filter(|pair| pair[0].above > pair[1].above + TOLERANCE).map(|pair| {
        let (below, above) = (pair[1].below - pair[0].below, pair[0].above - pair[1].above);
        below / (below + above)
    });
    match crossings.min_by(f64::total_cmp) {
        Some(part) => (low + (part * (high - low) as f64).round() as i64).clamp(low + 1, high),
        None => high,
    }
}

/// What lies between two sides and belongs to one ring.
#[derive(Clone, Copy, PartialEq)]
struct Span {
    ring: usize,
    left: usize,
    right: usize,
}

/// The inside of the rings within one strip, from left to right. `inside` is empty before and after.
fn spans(sides: &[Side], met: &[Meeting], inside: &mut BTreeMap<usize, i32>) -> Vec<Span> {
    let mut spans: Vec<Span> = Vec::new();
    let mut open: Option<Span> = None;
    for (index, meeting) in met.iter().enumerate() {
        let side = &sides[meeting.side];
        let winding = inside.entry(side.ring).or_insert(0);
        *winding += side.winding;
        if *winding == 0 {
            inside.remove(&side.ring);
        }
        let ring = inside.first_key_value().map(|(ring, _)| *ring);
        if ring == open.map(|span| span.ring) {
            continue;
        }
        spans.extend(
            open.filter(|span| !met[span.left].coincides_with(meeting)).map(|span| Span { right: index, ..span }),
        );
        open = ring.map(|ring| {
            // A cut without width, such as the way to a hole in KiCad's outlines, does not divide anything.
            let goes_on = spans.pop_if(|last| last.ring == ring && met[last.right].coincides_with(meeting));
            goes_on.unwrap_or(Span { ring, left: index, right: index })
        });
    }
    let sides_of = |span: Span| Span { left: met[span.left].side, right: met[span.right].side, ..span };
    spans.into_iter().map(sides_of).collect()
}

/// Spans that go on from strip to strip. Each becomes a slice when it ends.
struct Growing<'a> {
    sides: &'a [Side],
    /// With the height at which they began.
    spans: Vec<(Span, i64)>,
    /// Where in `spans` the one with this left side was last.
    places: Vec<usize>,
    slices: Vec<Slice>,
}

impl<'a> Growing<'a> {
    fn new(sides: &'a [Side]) -> Self {
        Self { sides, spans: Vec::new(), places: vec![usize::MAX; sides.len()], slices: Vec::new() }
    }

    /// `next` lie in the strip that begins at this height.
    fn go_on(&mut self, next: Vec<Span>, height: i64) {
        let mut spans = Vec::with_capacity(next.len());
        for span in next {
            let known = self.spans.get_mut(self.places[span.left]).filter(|(known, _)| *known == span);
            let start = known.map_or(height, |(_, start)| mem::replace(start, height));
            self.places[span.left] = spans.len();
            spans.push((span, start));
        }
        for (span, start) in mem::replace(&mut self.spans, spans) {
            // Those that go on were given this height as their start above.
            if start < height {
                self.slices.push(self.slice(span, start, height));
            }
        }
    }

    fn slice(&self, span: Span, low: i64, high: i64) -> Slice {
        let (left, right) = (&self.sides[span.left], &self.sides[span.right]);
        let corner = |side: &Side, y: i64| [side.x_at(y) / 1e6, y as f64 / 1e6];
        Slice {
            ring: span.ring,
            corners: [corner(left, low), corner(right, low), corner(right, high), corner(left, high)],
        }
    }
}
