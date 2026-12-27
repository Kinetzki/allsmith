//! Names of nets, and texts.

use allsmith_electronics_model::{Angle, Horizontal, Length, Point, TextPlace, Turn};

use super::{field::Field, losses::Origin};
use crate::{
    KicadError,
    effects::Effects,
    left_out::LeftOuts,
    measures::Editor,
    reader::{List, Word, shortened},
    stroke,
    text_box::Margins,
};

/// Of text boxes that name no margins, as a part of the height of the letters.
const USUAL_MARGIN: f64 = 0.8;

/// How far a name reaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reach {
    /// Its own sheet.
    Local,
    /// Also the pin of that name on the sheet above.
    Hierarchical,
    Global,
}

#[derive(Debug, Clone)]
pub(super) struct Label {
    pub origin: Origin,
    pub reach: Reach,
    pub name: String,
    /// As seen from the upper left corner of the page.
    pub at: Point,
    /// Where the text runs, away from `at`.
    pub turn: Turn,
}

#[derive(Clone)]
pub(super) struct Text {
    pub origin: Origin,
    pub text: String,
    /// As seen from the upper left corner of the page.
    pub place: TextPlace,
    /// Of a text in a box, which breaks its lines and says where it stands.
    pub room: Option<Room>,
    /// Whether commands in it are given to the simulator.
    pub is_simulated: bool,
}

#[derive(Clone, Copy)]
pub(super) struct Room {
    pub corners: [Point; 2],
    pub margins: Margins,
}

pub(super) fn read_label(
    list: &mut List<'_, '_>,
    origin: Origin,
    reach: Reach,
    format: u32,
    left_out: &mut LeftOuts,
) -> Result<Label, KicadError> {
    let name = list.text()?.into_owned();
    let (mut at, mut angle) = (Point::ORIGIN, Angle::ZERO);
    let mut effects = Effects::default();
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "at" => (at, angle) = (item.spot()?, item.angle()?),
            "effects" => effects = Effects::read(&mut item, Editor::Symbols, left_out)?,
            "shape" => {
                let direction = item.word()?;
                note_direction(&item, direction, left_out)?;
            }
            "property" => note_field(&mut item, format, left_out)?,
            "exclude_from_sim" | "fields_autoplaced" | "iref" | "uuid" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    let is_upright = matches!(angle.quarters(), Some(Turn::Quarter | Turn::ThreeQuarters));
    let turn = match (is_upright, effects.horizontal == Horizontal::Right) {
        (false, false) => Turn::None,
        (false, true) => Turn::Half,
        (true, false) => Turn::Quarter,
        (true, true) => Turn::ThreeQuarters,
    };
    Ok(Label { origin, reach, name, at, turn })
}

/// Whether a signal goes in or out there, which only a check of the rules asks for.
pub(super) fn note_direction(list: &List<'_, '_>, word: Word<'_>, left_out: &mut LeftOuts) -> Result<(), KicadError> {
    match word.raw() {
        "passive" => {}
        "input" | "output" | "bidirectional" | "tri_state" => left_out.add("directions of labels", list),
        other => return Err(list.error_at(word, format!("`{}` is no direction of a label", shortened(other)))),
    }
    Ok(())
}

fn note_field(list: &mut List<'_, '_>, format: u32, left_out: &mut LeftOuts) -> Result<(), KicadError> {
    let Some(field) = Field::read(list, format, &[], left_out)? else { return Ok(()) };
    let name: String = field.name.chars().filter(|letter| *letter != ' ').collect();
    if name.eq_ignore_ascii_case("netclass") {
        left_out.add("net class marks", list);
    } else if !name.eq_ignore_ascii_case("intersheetrefs") && !name.eq_ignore_ascii_case("intersheetreferences") {
        left_out.add("fields of labels", list);
    }
    Ok(())
}

pub(super) fn read_text(list: &mut List<'_, '_>, origin: Origin, left_out: &mut LeftOuts) -> Result<Text, KicadError> {
    let text = list.text()?.into_owned();
    let (mut at, mut angle) = (Point::ORIGIN, Angle::ZERO);
    let mut effects = Effects::default();
    let mut is_simulated = true;
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "at" => (at, angle) = (item.spot()?, item.angle()?),
            "effects" => effects = Effects::read(&mut item, Editor::Symbols, left_out)?,
            "exclude_from_sim" => is_simulated = !item.yes()?,
            "fields_autoplaced" | "uuid" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    let angle = match angle.quarters() {
        Some(turn) => upright(turn),
        None => angle,
    };
    Ok(Text { origin, text, place: placed(effects, at, angle), room: None, is_simulated })
}

/// KiCad never writes a text of its own on its head, and lets it stand on the same side of its place.
fn upright(turn: Turn) -> Angle {
    match turn {
        Turn::None | Turn::Half => Angle::ZERO,
        Turn::Quarter | Turn::ThreeQuarters => Turn::Quarter.into(),
    }
}

/// KiCad 10 shows all texts of a page.
fn placed(mut effects: Effects, at: Point, angle: Angle) -> TextPlace {
    effects.is_hidden = false;
    effects.placed(at, angle, Editor::Symbols)
}

pub(super) fn read_text_box(
    list: &mut List<'_, '_>,
    origin: Origin,
    left_out: &mut LeftOuts,
) -> Result<Text, KicadError> {
    let text = list.text()?.into_owned();
    let (mut from, mut angle) = (Point::ORIGIN, Angle::ZERO);
    let (mut size, mut end, mut margins) = (None, None, None);
    let mut effects = Effects::default();
    let (mut has_line, mut is_filled, mut is_simulated) = (true, false, true);
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "at" => (from, angle) = (item.spot()?, item.angle()?),
            "start" => from = item.spot()?,
            "size" => size = Some(item.spot()?),
            "end" => end = Some(item.spot()?),
            "margins" => margins = Some(item.margins(Editor::Symbols)?),
            "stroke" => {
                let width = stroke::width(&mut item, Editor::Symbols, left_out)?;
                has_line = width.is_none_or(|width| width >= Length::ZERO);
            }
            "fill" => is_filled = read_is_filled(&mut item)?,
            "effects" => effects = Effects::read(&mut item, Editor::Symbols, left_out)?,
            "exclude_from_sim" => is_simulated = !item.yes()?,
            "uuid" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    if has_line || is_filled {
        left_out.add("frames around texts", list);
    }
    let to = end.or(size.map(|size| from + size)).ok_or_else(|| list.error("a text box has no size"))?;
    let usual = Length::from_nm((effects.size.height.nm() as f64 * USUAL_MARGIN).round() as i64);
    // KiCad names them as they lie on the page, also when the text runs upwards.
    let margins = match (margins, angle.quarters()) {
        (Some(page), Some(Turn::Quarter | Turn::ThreeQuarters)) => page.turned(),
        (margins, _) => margins.unwrap_or(Margins::all(usual)),
    };
    let room = Some(Room { corners: [from, to], margins });
    Ok(Text { origin, text, place: placed(effects, from, angle), room, is_simulated })
}

fn read_is_filled(list: &mut List<'_, '_>) -> Result<bool, KicadError> {
    let mut is_filled = false;
    while let Some(mut item) = list.next_list()? {
        if item.name() == "type" {
            is_filled = item.word()?.raw() != "none";
        }
    }
    Ok(is_filled)
}
