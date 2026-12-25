//! Every colour of pages and boards. They are those of KiCad's default theme, which engineers know.

use allsmith_electronics_model::{CopperLayer, Layer, Side};
use allsmith_flat_scene::Color;

#[cfg(test)]
mod tests;

/// Also around the paper, as in KiCad.
pub const PAPER: Color = opaque([245, 244, 239]);
pub const PAPER_EDGE: Color = opaque([181, 181, 181]);
pub const SYMBOL_BODY: Color = opaque([255, 255, 194]);
pub const SYMBOL: Color = opaque([132, 0, 0]);
pub const PIN: Color = opaque([132, 0, 0]);
pub const PIN_NAME: Color = opaque([0, 100, 100]);
pub const PIN_NUMBER: Color = opaque([169, 0, 0]);
pub const REFERENCE: Color = opaque([0, 100, 100]);
pub const VALUE: Color = opaque([0, 100, 100]);
pub const WIRE: Color = opaque([0, 150, 0]);
pub const DOT: Color = opaque([0, 150, 0]);
pub const NET_NAME: Color = opaque([15, 15, 15]);
pub const UNUSED_PIN: Color = opaque([0, 0, 132]);
pub const TEXT: Color = opaque([0, 0, 194]);
/// KiCad's translucent red as it looks on paper. The two lines of the mark cross, which would show.
pub const UNFITTED_MARK: Color = opaque([224, 44, 47]);

/// Behind a board.
pub const BOARD: Color = opaque([0, 16, 35]);
/// KiCad's translucent cyan as it looks behind a board. The lines cross each other, which would show.
pub const OPEN_CONNECTION: Color = opaque([0, 97, 112]);
pub const UNPLATED_HOLE: Color = opaque([26, 196, 210]);
pub const PAD_HOLE: Color = BOARD;
pub const PAD_HOLE_WALL: Color = VIA_HOLE;
pub const VIA_HOLE: Color = opaque([227, 183, 46]);
pub const VIA_HOLE_WALL: Color = opaque([236, 236, 236]);
/// KiCad's are translucent, which is harder to read.
pub const PAD_NUMBER: Color = opaque([255, 255, 255]);

/// Copper areas let the board behind them through, as in KiCad, so that tracks and pads stand out from them.
const AREA_OPACITY: u8 = 153;

/// The copper layers from the front: `F.Cu`, `In1.Cu` and so on. The last seven repeat up to `In30.Cu`.
const COPPER: [[u8; 3]; 17] = [
    [200, 52, 52],
    [127, 200, 127],
    [206, 125, 44],
    [79, 203, 203],
    [219, 98, 139],
    [167, 165, 198],
    [40, 204, 217],
    [232, 178, 167],
    [242, 237, 161],
    [141, 203, 129],
    [237, 124, 51],
    [91, 195, 235],
    [247, 111, 142],
    [167, 165, 198],
    [40, 204, 217],
    [232, 178, 167],
    [242, 237, 161],
];
const REPEATED: usize = 7;

/// `User.4`, `User.1`, `User.2`, `User.3`, and so on in turn.
const USER: [[u8; 3]; 4] = [[216, 200, 82], [194, 194, 194], [89, 148, 220], [180, 219, 210]];

const fn opaque([red, green, blue]: [u8; 3]) -> Color {
    [red, green, blue, 255]
}

/// The colour that something on a page gets when it belongs to a component that is not fitted: KiCad takes its
/// grey and mixes it with that of the paper.
pub fn unfitted([red, green, blue, alpha]: Color) -> Color {
    let channels = [red, green, blue].map(u16::from);
    let twice_grey = channels.into_iter().max().unwrap_or(0) + channels.into_iter().min().unwrap_or(0);
    let [red, green, blue, _] = PAPER.map(|paper| ((twice_grey + 2 * u16::from(paper) + 2) / 4) as u8);
    [red, green, blue, alpha]
}

/// What copper areas are filled with. All else on the layer has its full colour.
pub fn area(layer: CopperLayer) -> Color {
    let [red, green, blue] = copper(layer);
    [red, green, blue, AREA_OPACITY]
}

pub fn layer(layer: Layer) -> Color {
    use Side::{Back, Front};
    match layer {
        Layer::Copper(layer) => opaque(copper(layer)),
        Layer::Adhesive(Front) => opaque([132, 0, 132]),
        Layer::Adhesive(Back) => opaque([0, 0, 132]),
        Layer::Paste(Front) => [180, 160, 154, 230],
        Layer::Paste(Back) => [0, 194, 194, 230],
        Layer::Print(Front) => opaque([242, 237, 161]),
        Layer::Print(Back) => opaque([232, 178, 167]),
        Layer::Mask(Front) => [216, 100, 255, 102],
        Layer::Mask(Back) => [2, 255, 238, 102],
        Layer::Courtyard(Front) | Layer::Margin => opaque([255, 38, 226]),
        Layer::Courtyard(Back) => opaque([38, 233, 255]),
        Layer::Body(Front) => opaque([175, 175, 175]),
        Layer::Body(Back) => opaque([88, 93, 132]),
        Layer::Edge => opaque([208, 210, 205]),
        Layer::Drawings => opaque([194, 194, 194]),
        Layer::Comments => opaque([89, 148, 220]),
        Layer::Eco(1) => opaque([180, 219, 210]),
        Layer::Eco(_) => opaque([216, 200, 82]),
        Layer::User(9) => opaque([232, 178, 167]),
        Layer::User(number) => opaque(USER[usize::from(number) % USER.len()]),
    }
}

fn copper(layer: CopperLayer) -> [u8; 3] {
    if layer == CopperLayer::BACK {
        return [77, 127, 196];
    }
    let from_front = CopperLayer::stack(CopperLayer::MAX_COUNT).take_while(|above| *above != layer).count();
    let first_repeated = COPPER.len() - REPEATED;
    match from_front.checked_sub(first_repeated) {
        Some(further) => COPPER[first_repeated + further % REPEATED],
        None => COPPER[from_front],
    }
}
