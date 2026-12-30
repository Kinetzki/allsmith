use allsmith_doc_model::Sketch;

use crate::{
    Loop, Region, SketchError,
    chains::{self, Chain},
    crossing, curves,
    regions::nest,
};

/// The areas enclosed by the sketch's curves, with every loop inside another taken as a hole.
pub fn profile(sketch: &Sketch) -> Result<Vec<Region>, SketchError> {
    Ok(nest(&loops(sketch)?))
}

/// The one outline of a board, with the closed loops in it cut out. Whatever is not exactly that is refused, and so is
/// an outline that crosses or touches itself, because no kernel has a look at it later.
pub fn outline(sketch: &Sketch) -> Result<Region, SketchError> {
    let loops = loops(sketch).map_err(|error| match error {
        SketchError::NoProfile => SketchError::NoOutline,
        SketchError::Open { at } => SketchError::OutlineOpen { at },
        SketchError::Branch { at } => SketchError::OutlineBranch { at },
        other => other,
    })?;
    if let Some(at) = crossing::among(&loops) {
        return Err(SketchError::OutlineCrosses { at });
    }
    let mut regions = nest(&loops).into_iter();
    match (regions.next(), regions.next()) {
        (Some(only), None) => Ok(only),
        (_, Some(another)) => Err(SketchError::SeveralOutlines { at: another.edge.start() }),
        (None, None) => Err(SketchError::NoOutline),
    }
}

/// Every closed line of the sketch, for a machine that follows them. One that crosses or touches itself or another one
/// is refused, because what is cut out would not be what is drawn.
pub fn cut_lines(sketch: &Sketch) -> Result<Vec<Loop>, SketchError> {
    let loops = loops(sketch)?;
    match crossing::among(&loops) {
        Some(at) => Err(SketchError::OutlineCrosses { at }),
        None => Ok(loops),
    }
}

fn loops(sketch: &Sketch) -> Result<Vec<Loop>, SketchError> {
    let chains = chains::connect(curves::of(sketch)?)?;
    if chains.is_empty() {
        return Err(SketchError::NoProfile);
    }
    let closed = |chain: Chain| {
        if chain.is_closed { Ok(Loop { curves: chain.curves }) } else { Err(SketchError::Open { at: chain.start() }) }
    };
    chains.into_iter().map(closed).collect()
}
