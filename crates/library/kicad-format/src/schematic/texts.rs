//! Texts on pages and at symbols.

use std::sync::Arc;

use allsmith_electronics_model::{MarkId, PageText, Point, TextPlace, Turn, check};

use super::{
    UnitTexts,
    label::Text,
    losses::Losses,
    placed::{PlacedSymbol, REFERENCE, VALUE},
    places::on_page,
    tree::{Tree, UNKNOWN_VARIABLES},
    variables::Expanded,
};
use crate::text_box::lay_out;

/// Longer texts are not laid out, because our model refuses them anyway.
const MAX_BYTES: usize = 10_000;

/// What each text on each sheet says, with its variables replaced.
pub(super) fn words(tree: &Tree) -> Vec<Vec<Expanded>> {
    let sheets = tree.sheets.iter().enumerate();
    sheets
        .map(|(index, sheet)| sheet.file.texts.iter().map(|text| tree.expanded(index, &text.text)).collect())
        .collect()
}

/// All texts of a sheet that our model allows. `words` is what they say.
pub(super) fn page_texts<'a>(
    tree: &Tree<'a>,
    sheet: usize,
    words: Vec<Expanded>,
    losses: &mut Losses<'a>,
) -> Vec<Arc<PageText>> {
    let file = tree.sheets[sheet].file;
    let mut texts = Vec::with_capacity(file.texts.len());
    for (text, words) in file.texts.iter().zip(words) {
        if words.is_open {
            losses.add(&file.name, UNKNOWN_VARIABLES, text.origin);
        }
        let note = page_text(text, words.text, on_page(Point::ORIGIN, file.size));
        match check::page_text(&note) {
            Ok(()) => texts.push(note.into()),
            Err(reason) => losses.add(&file.name, &format!("texts: {reason}"), text.origin),
        }
    }
    texts
}

/// `words` is the text with its variables replaced, and `shift` leads from KiCad's origin to ours.
fn page_text(text: &Text, words: String, shift: Point) -> PageText {
    let TextPlace { at, angle, style, .. } = text.place;
    let laid_out = match &text.room {
        Some(room) if words.len() <= MAX_BYTES => lay_out(&words, &room.corners, angle, style, room.margins),
        _ => None,
    };
    let (words, at) = laid_out.unwrap_or((words, at));
    PageText { id: MarkId::new(), text: words, place: TextPlace { at: at + shift, ..text.place } }
}

/// Where the reference and the value stand, if the symbol says so.
pub(super) fn unit_texts(placed: &PlacedSymbol) -> Option<UnitTexts> {
    let seen = |name: &str| {
        let place = placed.field(name)?.place;
        Some(TextPlace { at: seen_from_symbol(placed, place.at), ..place })
    };
    Some(UnitTexts { reference: seen(REFERENCE)?, value: seen(VALUE)? })
}

/// Undoes what `Frame::on_page` does.
fn seen_from_symbol(placed: &PlacedSymbol, point: Point) -> Point {
    let Point { x, y } = point - placed.at;
    let x = if placed.is_mirrored { -x } else { x };
    match placed.turn {
        Turn::None => Point::nm(x, y),
        Turn::Quarter => Point::nm(y, -x),
        Turn::Half => Point::nm(-x, -y),
        Turn::ThreeQuarters => Point::nm(-y, x),
    }
}
