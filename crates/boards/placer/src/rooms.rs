use allsmith_electronics_model::{Bounds, Footprint, Layer, Point, Side};
use allsmith_electronics_state::PlacedFootprint;

use crate::{
    cover::{Edge, around, cover, ring},
    strips::{Strip, surface},
};

/// What KiCad's library leaves between a component and its courtyard.
const USUAL_COURTYARD: i64 = 250_000;
/// Lines whose ends are this near go on in each other, as in KiCad.
const GAP: i64 = 20_000;
/// Courtyards that make sense have far fewer open ends.
const MOST_ENDS: usize = 2_000;
/// A courtyard that fills less of the rectangle around it is taken in pieces, so that others can use the corners.
const FULL: f64 = 0.75;

/// What a footprint needs for itself on the side where it stands and on the opposite one, as closed lines seen from
/// the footprint. Each of them counts on its own.
pub fn outlines(footprint: &Footprint, strips: &[Strip]) -> [Vec<Vec<Edge>>; 2] {
    let own = courtyard(footprint, Side::Front).or_else(|| usual_courtyard(footprint, strips));
    let bounds = own.as_ref().and_then(|own| Bounds::of(own.iter().flatten().copied()));
    let is_within = |strip: &Strip| bounds.is_some_and(|bounds| bounds.and(strip.area) == bounds);
    let sticks_out = strips.iter().filter(|strip| strip.is_on[0] && !is_within(strip));
    let through = strips.iter().filter(|strip| strip.is_on[1]);
    let room = |strip: &Strip| around(strip.area.grown(USUAL_COURTYARD));
    let mut outlines: [Vec<_>; 2] = [
        own.into_iter().chain(sticks_out.map(room)).collect(),
        courtyard(footprint, Side::Back).into_iter().chain(through.map(room)).collect(),
    ];
    for keepout in footprint.keepouts.iter().filter(|keepout| keepout.forbids.components || keepout.forbids.pads) {
        for (outlines, side) in outlines.iter_mut().zip([Side::Front, Side::Back]) {
            if keepout.layers.contains(Layer::Copper(side.copper())) {
                outlines.push(ring(&keepout.outline));
            }
        }
    }
    outlines
}

/// The same as rectangles, where the footprint stands on the board: on the front and on the back.
pub fn rooms(placed: &PlacedFootprint, outlines: &[Vec<Vec<Edge>>; 2]) -> [Vec<Bounds>; 2] {
    let frame = placed.frame();
    let covered = |outlines: &Vec<Vec<Edge>>| {
        let on_board = |outline: &Vec<Edge>| -> Vec<Edge> {
            outline.iter().map(|edge| edge.map(|end| frame.point(end))).collect()
        };
        outlines.iter().flat_map(|outline| pieces(&on_board(outline))).collect()
    };
    let [own, opposite] = outlines.each_ref().map(covered);
    match placed.side {
        Side::Front => [own, opposite],
        Side::Back => [opposite, own],
    }
}

fn pieces(outline: &[Edge]) -> Vec<Bounds> {
    let Some(whole) = Bounds::of(outline.iter().flatten().copied()) else { return Vec::new() };
    let pieces = cover(outline);
    let filled: f64 = pieces.iter().copied().map(surface).sum();
    if filled < FULL * surface(whole) && filled > 0.0 { pieces } else { vec![whole] }
}

/// None when the footprint has none on this side. One that is not closed counts as the rectangle around it.
fn courtyard(footprint: &Footprint, side: Side) -> Option<Vec<Edge>> {
    let (edges, is_closed) = lines(footprint, Layer::Courtyard(side));
    let bounds = Bounds::of(edges.iter().flatten().copied())?;
    Some(if is_closed { edges } else { around(bounds) })
}

/// Whether the edge lines of a footprint (A177) would leave the board without a closed outline, wherever it stands.
pub fn breaks_the_outline(footprint: &Footprint) -> bool {
    let (_, is_closed) = lines(footprint, Layer::Edge);
    !is_closed
}

/// All that a footprint draws on a layer in straight pieces, and whether each line goes on where another one ends.
fn lines(footprint: &Footprint, layer: Layer) -> (Vec<Edge>, bool) {
    let (mut edges, mut ends) = (Vec::new(), Vec::new());
    for drawing in footprint.drawings.iter().filter(|drawing| drawing.layer == layer) {
        let path = drawing.shape.path();
        edges.extend(path.windows(2).map(|pair| [pair[0], pair[1]]));
        if let [first, .., last] = path[..] {
            if drawing.shape.is_closed() { edges.push([last, first]) } else { ends.extend([first, last]) }
        }
    }
    let is_near = |a: Point, b: Point| (a.x - b.x).abs() <= GAP && (a.y - b.y).abs() <= GAP;
    let goes_on = |index: usize| (0..ends.len()).any(|other| other != index && is_near(ends[index], ends[other]));
    let is_closed = ends.len() <= MOST_ENDS && (0..ends.len()).all(goes_on);
    (edges, is_closed)
}

/// Around pads and body, as KiCad's library draws courtyards.
fn usual_courtyard(footprint: &Footprint, strips: &[Strip]) -> Option<Vec<Edge>> {
    let pads = strips.iter().map(|strip| strip.area).reduce(Bounds::and);
    let whole = pads.into_iter().chain(drawn(footprint, Layer::Body(Side::Front))).reduce(Bounds::and);
    let whole = whole.map(|whole| whole.grown(USUAL_COURTYARD));
    whole.or_else(|| drawn(footprint, Layer::Print(Side::Front))).map(around)
}

/// Around everything that the footprint draws on a layer.
pub fn drawn(footprint: &Footprint, layer: Layer) -> Option<Bounds> {
    let drawings = footprint.drawings.iter().filter(|drawing| drawing.layer == layer);
    Bounds::of(drawings.flat_map(|drawing| drawing.shape.path()))
}
