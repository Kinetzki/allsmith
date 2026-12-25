//! Where texts stand on a page.

use allsmith_electronics_model::{Angle, Frame, Horizontal, Point, TextPlace, TextStyle, Turn, Vertical};

/// How far KiCad draws a name above its wire.
const NAME_ABOVE_WIRE: i64 = 349_250;

/// A text of a symbol that stands on the page. It fills the same place as if it were turned and mirrored with the
/// symbol, but it is never upside down or mirrored: it always reads to the right or upwards.
pub fn readable(place: &TextPlace, at: Point, turn: Turn, mirrored: bool) -> TextPlace {
    let mut placed = *place;
    placed.at = Frame::on_page(at, turn, mirrored).point(place.at);
    placed.angle = Angle::from(turn) + place.angle;
    if mirrored {
        placed.angle = Angle::from_degrees(180) - placed.angle;
        placed.style.vertical = match place.style.vertical {
            Vertical::Top => Vertical::Bottom,
            Vertical::Center => Vertical::Center,
            Vertical::Bottom => Vertical::Top,
        };
    }
    if placed.angle.is_on_its_head() { placed.turned_around() } else { placed }
}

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
