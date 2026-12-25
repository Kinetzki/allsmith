//! Writes the numbers of pins as KiCad does.

use allsmith_electronics_model::{Bounds, Frame, Horizontal, Point, Shape, TextPlace, TextStyle, Turn};

use super::{
    MIL, PEN,
    pin::{PlacedPin, TEXT_DISTANCE},
    sheet::Figure,
};

const LINE_PITCH: i64 = 65 * MIL;
const COLUMN_DISTANCE: i64 = 14 * MIL;
/// A third of the height of a letter.
const BRACE: i64 = 423_300;

/// The numbers of pins that are drawn as one, each with its own pin. If they do not fit on the pin in one line, they
/// stand below each other between braces.
pub fn numbers(pins: &[&PlacedPin], has_name_beside: bool) -> Vec<Figure> {
    let [first, others @ ..] = pins else {
        return Vec::new();
    };
    let side = if has_name_beside { first.side() + Turn::Half } else { first.side() };
    let in_line = first.text_beside(side, TEXT_DISTANCE);
    if others.is_empty() {
        return vec![Figure::written(&first.item, &in_line, &first.pin.number)];
    }
    let mut parts = vec![(*first, format!("[{}", first.pin.number))];
    parts.extend(others.iter().map(|pin| (*pin, format!(",{}", pin.pin.number))));
    parts.push((*first, "]".into()));
    let line: String = parts.iter().map(|(_, part)| part.as_str()).collect();
    if width(&line) > first.pin.length.nm() {
        // KiCad keeps a column on the side that it has in the symbol, where there is room for it.
        return column(pins, first, if has_name_beside { side } else { first.side_in_symbol });
    }
    let mut strokes = in_line.patches(&line);
    let mut drawn = Vec::with_capacity(parts.len());
    for (pin, part) in parts {
        let further = strokes.split_off(TextStyle::PAGE.patches(&part).len().min(strokes.len()));
        drawn.push(Figure { words: Some((part, in_line.angle)), ..Figure::drawn(&pin.item, strokes) });
        strokes = further;
    }
    drawn
}

fn column(pins: &[&PlacedPin], first: &PlacedPin, side: Turn) -> Vec<Figure> {
    let height = pins.len() as i64 * LINE_PITCH;
    let place = first.text_beside(side, height / 2 + COLUMN_DISTANCE);
    let frame = Frame::new(place.at, place.angle);
    let first_line = (height - LINE_PITCH) / 2;
    let mut drawn = Vec::with_capacity(pins.len() + 2);
    let mut widest = 0;
    for (index, pin) in pins.iter().enumerate() {
        let at = frame.point(Point::nm(0, first_line - index as i64 * LINE_PITCH));
        drawn.push(Figure::written(&pin.item, &TextPlace { at, ..place }, &pin.pin.number));
        widest = widest.max(width(&pin.pin.number));
    }
    // In KiCad the braces reach beyond the first line, but not beyond the last one.
    let (top, bottom) = (first_line + 2 * BRACE, -first_line);
    for side in [-1, 1] {
        let at = |outward: i64, y: i64| frame.point(Point::nm(side * (widest / 2 + BRACE + outward), y));
        let tip = at(BRACE, (top + bottom) / 2);
        let points = vec![at(0, top), at(BRACE / 2, top), tip, at(BRACE / 2, bottom), at(0, bottom)];
        drawn.push(Figure::drawn(&first.item, Shape::Lines { points }.patches(PEN, false)));
    }
    drawn
}

/// How much room a line of text takes up: by so much it moves when its end stands where its beginning was.
fn width(text: &str) -> i64 {
    let left = |horizontal| {
        let patches = TextStyle { horizontal, ..TextStyle::PAGE }.patches(text);
        Bounds::around(&patches).map_or(0, |bounds| bounds.min.x)
    };
    left(Horizontal::Left) - left(Horizontal::Right)
}
