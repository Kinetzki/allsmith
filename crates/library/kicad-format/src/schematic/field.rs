//! Named texts of symbols, sheets and labels: `(property "Value" "10k" (at 1 2 0) (effects ...))`.

use allsmith_electronics_model::{Angle, Point, TextPlace};

use crate::{
    KicadError,
    effects::Effects,
    left_out::{LeftOuts, PRIVATE},
    measures::Editor,
    reader::{List, Word},
};

/// Since this format `~` is a text like any other. Before, it stood for an empty one.
const TILDE_IS_TEXT: u32 = 20_250_318;

#[derive(Debug, Clone)]
pub(super) struct Field {
    pub name: String,
    pub text: String,
    /// As seen from the upper left corner of the page. The angle is that before the symbol is turned.
    pub place: TextPlace,
}

impl Field {
    /// None for one that KiCad keeps to its own editor. The names of those that everything of its kind has are `given`,
    /// in large or small letters. KiCad cuts off the blanks around their texts, which it does not do with others.
    pub fn read(
        list: &mut List<'_, '_>,
        format: u32,
        given: &[&str],
        left_out: &mut LeftOuts,
    ) -> Result<Option<Self>, KicadError> {
        let name = list.word()?;
        if name.is("private") {
            left_out.add(PRIVATE, list);
            return Ok(None);
        }
        if name.raw().is_empty() {
            return Err(list.error_at(name, "a property has no name"));
        }
        let name = name.text().into_owned();
        let is_given = given.iter().any(|given| name.eq_ignore_ascii_case(given));
        let text = typed(list.word()?, format, is_given);
        Ok(Some(Self { name, text, place: read_place(list, left_out)? }))
    }
}

/// A text that somebody typed.
pub(super) fn typed(word: Word<'_>, format: u32, is_trimmed: bool) -> String {
    match word.raw() {
        "~" if format < TILDE_IS_TEXT => String::new(),
        _ if is_trimmed => word.trimmed_text(),
        _ => word.text().into_owned(),
    }
}

fn read_place(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<TextPlace, KicadError> {
    let mut at = Point::ORIGIN;
    let mut angle = Angle::ZERO;
    let mut is_hidden = false;
    let mut effects = Effects::default();
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "at" => (at, angle) = (item.spot()?, item.angle()?),
            "hide" => is_hidden = item.yes()?,
            "effects" => effects = Effects::read(&mut item, Editor::Symbols, left_out)?,
            "show_name" => {
                if item.yes()? {
                    left_out.add("shown names of fields", &item);
                }
            }
            "id" | "do_not_autoplace" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    effects.is_hidden |= is_hidden;
    Ok(effects.placed(at, angle, Editor::Symbols))
}
