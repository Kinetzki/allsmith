//! Tracks and vias that lead nowhere, found as in KiCad. What they touch counts, whatever its net is.

use allsmith_copper_geometry::{Copper, CopperShape, distance};
use allsmith_electronics_model::{CopperLayer, Layer, Patch, Point};
use allsmith_electronics_state::{BoardItem, BoardRule, BoardState};

use crate::{
    findings::{Finding, Findings},
    ground::{Ground, can_have_net, touch},
};

/// Looks for such tracks and vias as often as somebody takes some of them away.
pub struct LeadingNowhere<'a>(Ground<'a>);

impl<'a> LeadingNowhere<'a> {
    pub fn new(state: &'a BoardState, copper: &'a Copper) -> Self {
        Self(Ground::new(state, copper))
    }

    /// Tracks with their loose end and vias with their middle. Only those that are meant, and as if what is gone did not
    /// lie on the board.
    pub fn find(
        &self,
        is_meant: impl Fn(&CopperShape) -> bool,
        is_gone: impl Fn(BoardItem) -> bool,
    ) -> Vec<(&'a CopperShape, Point)> {
        let meant = self.0.copper.shapes().iter().filter(|shape| is_meant(shape));
        meant.filter_map(|shape| Some((shape, dead_end(&self.0, shape, &is_gone)?))).collect()
    }
}

pub fn check(ground: &Ground, findings: &mut Findings) {
    for shape in ground.copper.shapes() {
        if let Some(at) = dead_end(ground, shape, &|_| false) {
            let (rule, what) = match shape.item {
                BoardItem::Track(_) => (BoardRule::TrackDangling, "has a loose end"),
                _ => (BoardRule::ViaDangling, "joins no two layers"),
            };
            findings.add(rule, || finding(ground, shape, at, what));
        }
    }
}

fn dead_end(ground: &Ground, shape: &CopperShape, is_gone: &dyn Fn(BoardItem) -> bool) -> Option<Point> {
    match shape.item {
        BoardItem::Track(_) => loose_end(ground, shape, is_gone),
        BoardItem::Via(_) if leads_nowhere(ground, shape, is_gone) => Some(shape.bounds.center()),
        _ => None,
    }
}

fn finding(ground: &Ground, shape: &CopperShape, at: Point, what: &str) -> Finding {
    let is_track = matches!(shape.item, BoardItem::Track(_));
    Finding {
        items: vec![shape.item],
        at,
        layer: shape.layers.iter().next().filter(|_| is_track),
        sizes: None,
        text: format!("{} {what}", ground.name(shape.item, shape.net.as_ref())),
    }
}

fn loose_end(ground: &Ground, track: &CopperShape, is_gone: &dyn Fn(BoardItem) -> bool) -> Option<Point> {
    let line = track.patches.first()?;
    let layer = first_layer(track)?;
    let ends = [*line.core.first()?, *line.core.last()?];
    let dots = ends.map(|end| Patch::disc(end, line.radius));
    let mut is_held = [false, false];
    for other in touching(ground, track, layer).filter(|other| !is_gone(other.item)) {
        let mut holds = dots.each_ref().map(|dot| other.patches.iter().any(|patch| distance(patch, dot) == 0.0));
        if holds == [true, true] && matches!(other.item, BoardItem::Track(_) | BoardItem::Drawing(_)) {
            // A short track can lie completely within the end of another one. That does not connect both of its ends.
            let nearer = usize::from(!is_nearer(other, ends));
            holds[1 - nearer] = false;
        }
        is_held = [is_held[0] || holds[0], is_held[1] || holds[1]];
        if is_held == [true, true] {
            return None;
        }
    }
    let areas = ground.state.areas.iter().enumerate();
    for (index, _) in areas.filter(|(_, filled)| filled.layer == layer && filled.net == track.net) {
        for (end, is_held) in ends.iter().zip(&mut is_held).filter(|(_, is_held)| !**is_held) {
            *is_held = !ground.fills()[index].touched_by(&[*end], line.radius).is_empty();
        }
    }
    is_held.iter().position(|is_held| !is_held).map(|end| ends[end])
}

/// Whether the corners of something come closer to the first of two ends.
fn is_nearer(shape: &CopperShape, ends: [Point; 2]) -> bool {
    let corners = || shape.patches.iter().flat_map(|patch| &patch.core);
    let [first, second] = ends.map(|end| corners().map(|corner| corner.distance(end)).fold(f64::INFINITY, f64::min));
    first < second
}

fn leads_nowhere(ground: &Ground, via: &CopperShape, is_gone: &dyn Fn(BoardItem) -> bool) -> bool {
    // As in KiCad, whatever goes through several layers itself stands for the first of them.
    let mut found: Option<CopperLayer> = None;
    let mut is_second = |layer: CopperLayer| *found.get_or_insert(layer) != layer;
    for layer in via.layers.iter().filter_map(Layer::copper) {
        let mut others = touching(ground, via, layer).filter(|other| !is_gone(other.item));
        if others.any(|other| touch(via, other) && first_layer(other).is_some_and(&mut is_second)) {
            return false;
        }
    }
    let areas = ground.state.areas.iter().zip(0..).filter(|(filled, _)| filled.net == via.net);
    for (filled, index) in areas.filter(|(filled, _)| via.layers.contains(Layer::Copper(filled.layer))) {
        let mut patches = via.patches.iter();
        let fill = || &ground.fills()[index];
        if patches.any(|patch| !fill().touched_by(&patch.core, patch.radius).is_empty()) && is_second(filled.layer) {
            return false;
        }
    }
    found.is_some() || via.net.is_some()
}

/// Everything on the layer that could touch it.
fn touching<'a>(ground: &Ground<'a>, shape: &CopperShape, layer: CopperLayer) -> impl Iterator<Item = &'a CopperShape> {
    let item = shape.item;
    ground.copper.near(layer, shape.bounds).filter(move |other| other.item != item && can_have_net(other.item))
}

fn first_layer(shape: &CopperShape) -> Option<CopperLayer> {
    shape.layers.iter().find_map(Layer::copper)
}
