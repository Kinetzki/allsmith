//! A working scale in which every sketch is about the same size.
//!
//! `kcl-ezpz` uses absolute tolerances, and mixes angles with lengths. Both work well around
//! this size and badly for sketches of a micrometre or a kilometre.

use allsmith_doc_model::Point2;

use crate::{clusters::Cluster, drawn::Shape, rules::Rule};

pub(crate) const WORKING_SIZE: f64 = 1000.0;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Frame {
    origin: Point2,
    /// Working units per millimetre.
    scale: f64,
}

impl Frame {
    pub fn around(shape: &Shape, cluster: &Cluster) -> Self {
        let mut low = [f64::INFINITY; 2];
        let mut high = [f64::NEG_INFINITY; 2];
        let mut size = 0.0_f64;
        let mut include = |at: Point2| {
            for axis in 0..2 {
                low[axis] = low[axis].min(at[axis]);
                high[axis] = high[axis].max(at[axis]);
            }
        };
        for point in &cluster.points {
            include(shape.points[point]);
        }
        for rule in &cluster.rules {
            match rule.rule {
                Rule::Fixed(_, at) => include(at),
                Rule::Distance(_, _, value)
                | Rule::LineDistance(_, _, value)
                | Rule::HorizontalDistance(_, _, value)
                | Rule::VerticalDistance(_, _, value)
                | Rule::Radius(_, value) => size = size.max(value.abs()),
                _ => {}
            }
        }
        size = cluster.radii.iter().map(|round| shape.radii[round]).fold(size, f64::max);
        if cluster.points.is_empty() {
            return Self { origin: [0.0; 2], scale: scale_for(size) };
        }
        size = size.max(high[0] - low[0]).max(high[1] - low[1]);
        Self { origin: [(low[0] + high[0]) / 2.0, (low[1] + high[1]) / 2.0], scale: scale_for(size) }
    }

    pub fn point(&self, at: Point2) -> Point2 {
        [(at[0] - self.origin[0]) * self.scale, (at[1] - self.origin[1]) * self.scale]
    }

    pub fn length(&self, value: f64) -> f64 {
        value * self.scale
    }

    pub fn point_back(&self, at: Point2) -> Point2 {
        [at[0] / self.scale + self.origin[0], at[1] / self.scale + self.origin[1]]
    }

    pub fn length_back(&self, value: f64) -> f64 {
        value / self.scale
    }

    pub fn rule(&self, rule: Rule) -> Rule {
        match rule {
            Rule::Distance(a, b, value) => Rule::Distance(a, b, self.length(value)),
            Rule::LineDistance(point, line, value) => Rule::LineDistance(point, line, self.length(value)),
            Rule::HorizontalDistance(a, b, value) => Rule::HorizontalDistance(a, b, self.length(value)),
            Rule::VerticalDistance(a, b, value) => Rule::VerticalDistance(a, b, self.length(value)),
            Rule::Radius(round, value) => Rule::Radius(round, self.length(value)),
            Rule::Fixed(point, at) => Rule::Fixed(point, self.point(at)),
            _ => rule,
        }
    }
}

fn scale_for(size: f64) -> f64 {
    if size > 0.0 { WORKING_SIZE / size } else { 1.0 }
}
