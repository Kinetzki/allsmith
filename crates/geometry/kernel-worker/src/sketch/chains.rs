use allsmith_doc_model::Point2;
use allsmith_occt_bridge::SegmentKind;

use super::{SAME_POINT, SketchError, curves::Curve, distance};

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
        let mut before = chain.curves[0].clone();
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
    let mut left: Vec<Option<Curve>> = curves.into_iter().map(Some).collect();
    for curve in left.iter().flatten() {
        for at in [curve.segment.start, curve.segment.end] {
            if left.iter().flatten().map(|other| ends_at(other, at)).sum::<usize>() > 2 {
                return Err(SketchError::Branch { at });
            }
        }
    }

    let mut chains = Vec::new();
    for index in 0..left.len() {
        let Some(first) = left[index].take() else { continue };
        let mut chain = Chain { curves: vec![first], is_closed: false };
        extend(&mut chain, &mut left);
        if !chain.is_closed {
            chain = chain.reversed();
            extend(&mut chain, &mut left);
            chain = chain.reversed();
        }
        chains.push(chain);
    }
    Ok(chains)
}

/// Follows the end of `chain` until it closes or nothing continues it.
fn extend(chain: &mut Chain, left: &mut [Option<Curve>]) {
    loop {
        if distance(chain.start(), chain.end()) < SAME_POINT {
            chain.is_closed = true;
            return;
        }
        let end = chain.end();
        let continues = |curve: &Option<Curve>| curve.as_ref().is_some_and(|curve| ends_at(curve, end) > 0);
        let Some(next) = left.iter_mut().find(|curve| continues(curve)).and_then(Option::take) else { return };
        let runs_away = distance(next.segment.start, end) < SAME_POINT;
        chain.curves.push(if runs_away { next } else { next.reversed() });
    }
}

/// How many ends of an open curve lie at `at`. Circles have none.
fn ends_at(curve: &Curve, at: Point2) -> usize {
    let segment = &curve.segment;
    if segment.start == segment.end {
        return 0;
    }
    [segment.start, segment.end].iter().filter(|end| distance(**end, at) < SAME_POINT).count()
}
