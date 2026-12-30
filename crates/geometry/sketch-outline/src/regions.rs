use allsmith_doc_model::Point2;

use crate::{
    bounds::Bounds,
    crossing,
    curves::Curve,
    inside::{contains, moment, signed_area},
    points::moved,
    segment::Segment,
};

/// Curves that lead back to where the first one starts.
#[derive(Debug, Clone, PartialEq)]
pub struct Loop {
    pub curves: Vec<Curve>,
}

/// `edge` runs counter-clockwise, the others clockwise.
#[derive(Debug, Clone, PartialEq)]
pub struct Region {
    pub edge: Loop,
    pub cutouts: Vec<Loop>,
}

impl Loop {
    pub(crate) fn start(&self) -> Point2 {
        self.curves[0].segment.start
    }

    pub fn segments(&self) -> impl Iterator<Item = &Segment> {
        self.curves.iter().map(|curve| &curve.segment)
    }

    pub(crate) fn bounds(&self) -> Bounds {
        let start = Bounds::around(self.start(), self.start());
        self.segments().fold(start, |bounds, segment| bounds.and(segment.bounds()))
    }

    pub(crate) fn running(&self, counter_clockwise: bool) -> Self {
        if (signed_area(self.segments()) > 0.0) == counter_clockwise {
            return self.clone();
        }
        Self { curves: self.curves.iter().rev().map(Curve::reversed).collect() }
    }
}

impl Region {
    /// The area inside `edge` and outside of all `cutouts`, in whichever direction they run.
    pub fn new(edge: &Loop, cutouts: &[Loop]) -> Self {
        Self { edge: edge.running(true), cutouts: cutouts.iter().map(|cutout| cutout.running(false)).collect() }
    }

    /// The edge first.
    pub fn loops(&self) -> impl Iterator<Item = &Loop> {
        std::iter::once(&self.edge).chain(&self.cutouts)
    }

    /// Without what is cut out.
    pub fn area(&self) -> f64 {
        self.loops().map(|line| signed_area(line.segments())).sum()
    }

    /// Where it would balance, without what is cut out.
    pub fn center(&self) -> Point2 {
        let moment = self.loops().fold([0.0; 2], |sum, line| moved(sum, moment(line.segments()), 1.0));
        moment.map(|along| along / self.area())
    }

    /// Where one of its lines crosses or touches itself or another one.
    pub fn crossing(&self) -> Option<Point2> {
        let lines: Vec<Loop> = self.loops().cloned().collect();
        crossing::among(&lines)
    }
}

/// Sorts loops into edges and what is cut out of them. A loop inside a cut-out is an edge again.
pub fn nest(loops: &[Loop]) -> Vec<Region> {
    let bounds: Vec<Bounds> = loops.iter().map(Loop::bounds).collect();
    let holds = |outer: usize, inner: usize| {
        let start = loops[inner].start();
        outer != inner && bounds[outer].contains(start) && contains(loops[outer].segments(), start)
    };
    let around: Vec<Vec<usize>> =
        (0..loops.len()).map(|inner| (0..loops.len()).filter(|outer| holds(*outer, inner)).collect()).collect();
    let is_edge = |index: &usize| around[*index].len().is_multiple_of(2);
    // The loop directly around a cut-out is the one with one loop fewer around it.
    let is_cut_out_of =
        |cutout: usize, edge: usize| around[cutout].contains(&edge) && around[cutout].len() == around[edge].len() + 1;
    let region = |edge: usize| {
        let cutouts = (0..loops.len()).filter(|cutout| is_cut_out_of(*cutout, edge));
        Region {
            edge: loops[edge].running(true),
            cutouts: cutouts.map(|cutout| loops[cutout].running(false)).collect(),
        }
    };
    (0..loops.len()).filter(is_edge).map(region).collect()
}
