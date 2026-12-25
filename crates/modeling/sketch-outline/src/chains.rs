use allsmith_doc_model::Point2;

use crate::{
    SketchError,
    curves::Curve,
    points::{SAME_POINT, distance},
    segment::SegmentKind,
};

/// Curves joined end to end.
#[derive(Debug, Clone, PartialEq)]
pub struct Chain {
    pub curves: Vec<Curve>,
    pub is_closed: bool,
}

impl Chain {
    pub fn start(&self) -> Point2 {
        self.curves[0].segment.start
    }

    pub fn end(&self) -> Point2 {
        self.curves[self.curves.len() - 1].segment.end
    }

    pub fn reversed(&self) -> Self {
        Self { curves: self.curves.iter().rev().map(Curve::reversed).collect(), is_closed: self.is_closed }
    }

    /// A closed chain walked from the start of its curve `first`.
    pub fn starting_with(&self, first: usize) -> Self {
        let mut curves = self.curves.clone();
        curves.rotate_left(first);
        Self { curves, is_closed: self.is_closed }
    }

    /// A closed chain walked from a point on its curve `first`. The part of that curve before the
    /// point comes last.
    pub fn starting_within(&self, first: usize, at: Point2) -> Self {
        let mut chain = self.starting_with(first);
        let mut before = chain.curves[0];
        before.segment.end = at;
        chain.curves[0].segment.start = at;
        if before.segment.kind == SegmentKind::Circle {
            chain.curves[0].segment.end = at;
        } else {
            chain.curves.push(before);
        }
        chain
    }
}

/// Joins curves whose ends meet, whether they share a point or two points coincide.
/// Chains come out in the order of their first curve.
pub fn connect(curves: Vec<Curve>) -> Result<Vec<Chain>, SketchError> {
    let ends = Ends::of(&curves);
    for curve in &curves {
        for at in [curve.segment.start, curve.segment.end] {
            if ends.at(at).count() > 2 {
                return Err(SketchError::Branch { at });
            }
        }
    }

    let mut left: Vec<Option<Curve>> = curves.into_iter().map(Some).collect();
    let mut chains = Vec::new();
    for index in 0..left.len() {
        let Some(first) = left[index].take() else { continue };
        let mut chain = Chain { curves: vec![first], is_closed: false };
        extend(&mut chain, &mut left, &ends);
        if !chain.is_closed {
            chain = chain.reversed();
            extend(&mut chain, &mut left, &ends);
            chain = chain.reversed();
        }
        chains.push(chain);
    }
    Ok(chains)
}

/// Follows the end of `chain` until it closes or nothing continues it.
fn extend(chain: &mut Chain, left: &mut [Option<Curve>], ends: &Ends) {
    loop {
        if distance(chain.start(), chain.end()) < SAME_POINT {
            chain.is_closed = true;
            return;
        }
        let end = chain.end();
        let Some(next) = ends.at(end).find_map(|curve| left[curve].take()) else { return };
        let runs_away = distance(next.segment.start, end) < SAME_POINT;
        chain.curves.push(if runs_away { next } else { next.reversed() });
    }
}

/// The ends of all curves from left to right, so that not every curve is compared with every other. Circles have none.
struct Ends(Vec<End>);

struct End {
    at: Point2,
    curve: usize,
}

impl Ends {
    fn of(curves: &[Curve]) -> Self {
        let open = curves.iter().enumerate().filter(|(_, curve)| curve.segment.kind != SegmentKind::Circle);
        let both =
            |(curve, Curve { segment, .. }): (usize, &Curve)| [segment.start, segment.end].map(|at| End { at, curve });
        let mut ends: Vec<End> = open.flat_map(both).collect();
        ends.sort_by(|a, b| a.at[0].total_cmp(&b.at[0]));
        Self(ends)
    }

    /// The curve of each end that lies at `at`.
    fn at(&self, at: Point2) -> impl Iterator<Item = usize> {
        let first = self.0.partition_point(|end| end.at[0] < at[0] - SAME_POINT);
        let level = self.0[first..].iter().take_while(move |end| end.at[0] <= at[0] + SAME_POINT);
        level.filter(move |end| distance(end.at, at) < SAME_POINT).map(|end| end.curve)
    }
}
