//! Which layer of a board lies on which, as in KiCad.

use std::fmt;

use allsmith_electronics_model::{CopperLayer, Layer, Side};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Level {
    Layer(Layer),
    Holes,
}

impl fmt::Display for Level {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Layer(layer) => layer.fmt(f),
            Self::Holes => f.write_str("holes"),
        }
    }
}

/// All layers from the bottom to the top. The layer on top brings the others of its side along, and the holes stay
/// above all copper.
pub fn from_below(top: Option<Layer>) -> Vec<Level> {
    let inner = CopperLayer::stack(CopperLayer::MAX_COUNT).filter(|layer| layer.side().is_none()).map(Layer::Copper);
    let above_holes = [Layer::Margin, Layer::Edge, Layer::Eco(2), Layer::Eco(1), Layer::Comments, Layer::Drawings];
    let below_holes = of_side(Side::Back).into_iter().chain(inner.rev()).chain(of_side(Side::Front));
    let mut levels: Vec<Level> = below_holes
        .map(Level::Layer)
        .chain([Level::Holes])
        .chain((1..=45).rev().map(Layer::User).chain(above_holes).map(Level::Layer))
        .collect();

    let Some(top) = top else {
        return levels;
    };
    let its_side = [Side::Front, Side::Back].map(of_side).into_iter().find(|side| side.contains(&top));
    let raised = its_side.map_or(vec![top], Vec::from);
    levels.retain(|level| match level {
        Level::Layer(layer) => !raised.contains(layer),
        Level::Holes => false,
    });
    levels.extend(raised.into_iter().filter(|layer| *layer != top).map(Level::Layer));
    match top {
        Layer::Copper(_) => levels.extend([Level::Layer(top), Level::Holes]),
        _ => levels.extend([Level::Holes, Level::Layer(top)]),
    }
    levels
}

fn of_side(side: Side) -> [Layer; 7] {
    [
        Layer::Body(side),
        Layer::Courtyard(side),
        Layer::Adhesive(side),
        Layer::Paste(side),
        Layer::Print(side),
        Layer::Mask(side),
        Layer::Copper(side.copper()),
    ]
}
