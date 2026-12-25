//! Where texts stand on a page.

use allsmith_electronics_model::{Angle, Horizontal, Point, TextPlace, TextStyle, Turn, Vertical};

/// How far KiCad draws a name above its wire.
const NAME_ABOVE_WIRE: i64 = 349_250;

/// The name of a net that runs away from this point, as KiCad writes local labels.
pub fn net_name(at: Point, turn: Turn) -> TextPlace {
    let (angle, beside) = match turn {
        Turn::None | Turn::Half => (Angle::ZERO, Point::nm(0, NAME_ABOVE_WIRE)),
        Turn::Quarter | Turn::ThreeQuarters => (Angle::from_degrees(90), Point::nm(-NAME_ABOVE_WIRE, 0)),
    };
    let horizontal = match turn {
        Turn::None | Turn::Quarter => Horizontal::Left,
        Turn::Half | Turn::ThreeQuarters => Horizontal::Right,
    };
    let style = TextStyle { horizontal, vertical: Vertical::Bottom, ..TextStyle::PAGE };
    TextPlace { at: at + beside, angle, style, hidden: false }
}
