//! Makes up what a part looks like that has no 3D shape (D134): a block with the outline that is drawn for its body, with
//! pins in its holes and feet on its pads. Nothing here performs I/O.

mod kinds;
mod legs;
mod outline;

use allsmith_electronics_model::{Footprint, Length};
use allsmith_sketch_outline::Segment;

/// What is lower than this is a print or a piece of copper and not a part (A573).
const LOWEST: Length = Length::from_um(100);
/// Of a part of a kind that nothing is known about (A572).
const UNKNOWN: Length = Length::from_um(1_000);

/// Lengths are in millimetres and colours in sRGB. The origin is that of the footprint, on the surface of the board, and z
/// leads away from the board.
#[derive(Debug, Clone, PartialEq)]
pub struct SimpleBody {
    /// Checks, drawings and files know only this of the part (A571).
    pub block: Block,
    /// Of the block.
    pub height: Height,
    /// Pins and feet, as far as they can be seen.
    pub legs: Vec<Block>,
    /// A circle on top of the block, in the corner of pad 1 (A574) or in that which the drawing marks (A628).
    pub dot: Option<Dot>,
}

/// Something with upright sides.
#[derive(Debug, Clone, PartialEq)]
pub struct Block {
    /// Runs counter-clockwise and does not cross itself.
    pub outline: Vec<Segment>,
    pub from: f64,
    pub to: f64,
    pub color: [u8; 3],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dot {
    pub circle: Segment,
    pub color: [u8; 3],
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Height {
    pub length: Length,
    pub origin: HeightOrigin,
}

/// How a height is known.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeightOrigin {
    /// Somebody has entered it for the footprint.
    Entered,
    /// It is the one in the middle among KiCad's 3D shapes of this kind of part (A572).
    Usual,
    /// Nothing is known about this kind of part.
    Unknown,
}

/// `None` for what has no body, such as a logo or an antenna that is drawn in copper.
pub fn body(footprint: &Footprint) -> Option<SimpleBody> {
    let (length, origin) = match (footprint.height, kinds::usual_height(footprint)) {
        (Some(entered), _) if entered < LOWEST => return None,
        (Some(entered), _) => (entered, HeightOrigin::Entered),
        (None, _) if !kinds::is_part(footprint) => return None,
        (None, Some(usual)) => (usual, HeightOrigin::Usual),
        (None, None) => (UNKNOWN, HeightOrigin::Unknown),
    };
    let drawn = outline::of_part(footprint);
    let (whole, mark) = outline::without_mark(&drawn).unzip();
    let dot = legs::dot(footprint, whole.as_ref().unwrap_or(&drawn), mark, length.mm());
    // Otherwise the corner that is cut off is the only mark of the first pin.
    let outline = whole.filter(|_| dot.is_some()).unwrap_or(drawn);
    let legs = legs::legs(footprint, &outline, length.mm());
    let block = Block { outline, from: 0.0, to: length.mm(), color: kinds::color(footprint) };
    Some(SimpleBody { block, height: Height { length, origin }, legs, dot })
}
