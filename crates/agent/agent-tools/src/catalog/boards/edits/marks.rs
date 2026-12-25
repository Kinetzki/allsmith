//! Texts and drawings.

use allsmith_electronics_model::{
    Angle, BoardDrawing, BoardEdit, BoardText, Horizontal, Layer, LayerDrawing, LayerText, Length, MarkId, NetName,
    Point, Shape, Side, TextPlace, TextStyle, Vertical,
};
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};

use super::desk::Desk;
use crate::tool::Outcome;

const LINE: Length = Length::from_um(100);

#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct AddText {
    text: String,
    at: Point,
    #[serde(default)]
    angle: Angle,
    /// `F.SilkS` when left out, the print on the front.
    layer: Option<Layer>,
    /// Height of a capital letter, 1 when left out.
    size: Option<Length>,
    /// Width of the lines, 15 % of the size when left out.
    pen: Option<Length>,
    /// Which part of the text stands at the point.
    #[serde(default)]
    horizontal: Horizontal,
    #[serde(default)]
    vertical: Vertical,
}

impl AddText {
    pub fn resolve(self) -> BoardEdit {
        let Self { text, at, angle, layer, size, pen, horizontal, vertical } = self;
        let size = size.unwrap_or(TextStyle::BOARD.size.height);
        let pen = pen.unwrap_or_else(|| Length::from_nm(size.nm() * 15 / 100));
        let style = TextStyle { horizontal, vertical, ..TextStyle::plain(size, pen) };
        let place = TextPlace { at, angle, style, hidden: false };
        let text = LayerText { layer: layer.unwrap_or(Layer::Print(Side::Front)), text, place };
        let texts = vec![BoardText { id: MarkId::new(), text }];
        BoardEdit::Draw { areas: Vec::new(), texts, drawings: Vec::new(), loose: Vec::new() }
    }
}

/// Lines or a shape on any layer. Only the edge of the board is made with `set_outline`.
#[derive(Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
#[schemars(inline)]
pub struct AddDrawing {
    layer: Layer,
    shape: Shape,
    /// Of the lines, 0.1 when left out.
    width: Option<Length>,
    #[serde(default)]
    filled: bool,
    /// For copper.
    net: Option<NetName>,
}

impl AddDrawing {
    pub fn resolve(self, desk: &Desk) -> Outcome<BoardEdit> {
        let Self { layer, shape, width, filled, net } = self;
        net.iter().try_for_each(|net| desk.check_net(net))?;
        let drawing = LayerDrawing { layer, shape, width: width.unwrap_or(LINE), filled };
        let drawings = vec![BoardDrawing { id: MarkId::new(), drawing, net }];
        Ok(BoardEdit::Draw { areas: Vec::new(), texts: Vec::new(), drawings, loose: Vec::new() })
    }
}
