//! What meets at each place of a page, by the rules of our netlister (A116).

use std::ops::Range;

use allsmith_electronics_model::Point;

use super::draft::Draft;
use crate::schematic::nets::{Effort, Runs, Touch};

/// Something that connects where it ends, by its index in the draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum End {
    Wire(usize),
    Label(usize),
    Pin(usize),
}

/// All places where something ends. They go by their index.
pub(super) struct Spots {
    /// Sorted by place.
    ends: Vec<(Point, End)>,
    /// Those of each place, among `ends`.
    ranges: Vec<Range<usize>>,
    pub runs: Runs,
    /// Sorted by place.
    touches: Vec<Touch>,
    /// The run of each wire, sorted by run.
    wires: Vec<(usize, usize)>,
    /// How many places lie on each run.
    counts: Vec<usize>,
}

impl Spots {
    /// None when there is too much to compare.
    pub fn new(draft: &Draft<'_>, effort: &mut Effort) -> Option<Self> {
        let mut ends = Vec::new();
        for (index, wire) in draft.wires.iter().enumerate() {
            ends.extend([(wire.wire.from, End::Wire(index)), (wire.wire.to, End::Wire(index))]);
        }
        ends.extend(draft.labels.iter().enumerate().map(|(index, label)| (label.label.at, End::Label(index))));
        ends.extend(draft.pins.iter().enumerate().map(|(index, pin)| (pin.at, End::Pin(index))));
        ends.sort_unstable();
        let (mut ranges, mut places) = (Vec::new(), Vec::new());
        let mut start = 0;
        for same in ends.chunk_by(|a, b| a.0 == b.0) {
            places.push(same[0].0);
            ranges.push(start..start + same.len());
            start += same.len();
        }
        let runs = Runs::new(draft.wires.iter().map(|wire| (wire.wire.from, wire.wire.to)));
        let touches = runs.touches(&places, 0, effort)?;
        let of_lines = runs.of_lines.iter().enumerate();
        let mut wires: Vec<_> = of_lines.filter_map(|(wire, run)| Some(((*run)?, wire))).collect();
        wires.sort_unstable();
        let mut counts = vec![0; runs.len()];
        touches.iter().for_each(|touch| counts[touch.run] += 1);
        Some(Self { ends, ranges, runs, touches, wires, counts })
    }

    pub fn len(&self) -> usize {
        self.ranges.len()
    }

    /// The index of a place where something ends.
    pub fn find(&self, at: Point) -> Option<usize> {
        self.ranges.binary_search_by_key(&at, |range| self.ends[range.start].0).ok()
    }

    pub fn at(&self, spot: usize) -> Point {
        self.ends[self.ranges[spot].start].0
    }

    pub fn ends(&self, spot: usize) -> impl Iterator<Item = End> {
        self.ends[self.ranges[spot].clone()].iter().map(|(_, end)| *end)
    }

    /// The runs that the place lies on.
    pub fn runs_at(&self, spot: usize) -> impl Iterator<Item = usize> {
        let start = self.touches.partition_point(|touch| touch.place < spot);
        self.touches[start..].iter().take_while(move |touch| touch.place == spot).map(|touch| touch.run)
    }

    /// The wire that ends here, if it is a run of its own without anything between its ends, and if there is just one
    /// other end here, which has to be of the right kind.
    pub fn only_wire_at(&self, at: Point, is_right: impl Fn(End) -> bool) -> Option<usize> {
        let spot = self.find(at)?;
        let mut ends = self.ends(spot);
        let (Some(End::Wire(wire)), Some(other), None) = (ends.next(), ends.next(), ends.next()) else { return None };
        let run = self.runs.of_lines[wire]?;
        let is_single = self.wires_of(run).len() == 1 && self.counts[run] == 2 && self.runs_at(spot).count() == 1;
        (is_single && is_right(other)).then_some(wire)
    }

    /// The wires that make up a run.
    pub fn wires_of(&self, run: usize) -> impl ExactSizeIterator<Item = usize> {
        let start = self.wires.partition_point(|(other, _)| *other < run);
        let end = self.wires.partition_point(|(other, _)| *other <= run);
        self.wires[start..end].iter().map(|(_, wire)| *wire)
    }
}
