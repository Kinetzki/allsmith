//! Lines, shapes and texts of symbols.

use allsmith_electronics_model::{Angle, Length, Point, Shape, SymbolDrawing, SymbolFill, SymbolText, Turn};

use super::EDITOR;
use crate::{
    KicadError,
    effects::{Effects, note_colour},
    escapes::unguarded,
    geometry::Places,
    kinds::Kind,
    left_out::{LeftOuts, PRIVATE},
    reader::{List, shortened},
    stroke,
    text_box::{Margins, lay_out},
};

/// 6 mil, which KiCad draws for a width of 0.
const USUAL_WIDTH: Length = Length::from_nm(152_400);
/// Of text boxes that name no margins, as a part of the height of the letters.
const USUAL_MARGIN: f64 = 0.8;

pub(super) fn read_shape(
    list: &mut List<'_, '_>,
    left_out: &mut LeftOuts,
) -> Result<Option<SymbolDrawing>, KicadError> {
    let mut places = Places::default();
    let mut width = Length::ZERO;
    let mut fill = SymbolFill::None;
    while let Some(mut item) = list.next_list()? {
        if places.takes(&mut item, EDITOR)? {
            continue;
        }
        match item.name() {
            "private" => {
                left_out.add(PRIVATE, list);
                return Ok(None);
            }
            "stroke" => width = stroke::width(&mut item, EDITOR, left_out)?.unwrap_or_default(),
            "fill" => fill = read_fill(&mut item, left_out)?,
            _ => left_out.add_unknown(&item),
        }
    }
    Ok(places.shape(list)?.map(|shape| SymbolDrawing { shape, width: pen(width), fill }))
}

/// KiCad draws no line when the width is below 0.
fn pen(width: Length) -> Length {
    if width == Length::ZERO { USUAL_WIDTH } else { width.max(Length::ZERO) }
}

fn read_fill(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<SymbolFill, KicadError> {
    let mut fill = SymbolFill::None;
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "type" => {
                let word = item.word()?;
                fill = match word.raw() {
                    "color" => SymbolFill::Solid,
                    "hatch" | "reverse_hatch" | "cross_hatch" => {
                        left_out.add("hatched areas", &item);
                        SymbolFill::None
                    }
                    other => SymbolFill::called(other)
                        .ok_or_else(|| item.error_at(word, format!("`{}` is no filling", shortened(other))))?,
                };
            }
            "color" => note_colour(&mut item, left_out)?,
            _ => left_out.add_unknown(&item),
        }
    }
    Ok(fill)
}

pub(super) fn read_text(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<Option<SymbolText>, KicadError> {
    let Some(text) = read_words(list, left_out)? else { return Ok(None) };
    let mut at = Point::ORIGIN;
    let mut angle = Angle::ZERO;
    let mut effects = Effects::default();
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "at" => {
                at = item.point(EDITOR)?;
                // Of these texts alone, KiCad counts the angle in tenths of a degree.
                let tenths = item.next_number()?.unwrap_or_default();
                angle = Angle::try_from(tenths / 10.0).map_err(|error| item.error(format!("an angle {error}")))?;
            }
            "effects" => effects = Effects::read(&mut item, EDITOR, left_out)?,
            _ => left_out.add_unknown(&item),
        }
    }
    Ok((!text.is_empty()).then_some(SymbolText { text, place: effects.placed(at, angle, EDITOR) }))
}

/// None when the text is private.
fn read_words(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<Option<String>, KicadError> {
    let word = list.word()?;
    if word.is("private") {
        left_out.add(PRIVATE, list);
        return Ok(None);
    }
    let text = word.text();
    left_out.add_variables(&text, &[], list);
    Ok(Some(unguarded(&text)))
}

/// A box becomes a rectangle and a text whose lines are broken where KiCad breaks them.
pub(super) fn read_text_box(
    list: &mut List<'_, '_>,
    left_out: &mut LeftOuts,
) -> Result<(Option<SymbolDrawing>, Option<SymbolText>), KicadError> {
    let Some(text) = read_words(list, left_out)? else { return Ok((None, None)) };
    let mut from = Point::ORIGIN;
    let (mut size, mut end) = (None, None);
    let mut angle = Angle::ZERO;
    let mut margins = None;
    let mut width = Length::ZERO;
    let mut fill = SymbolFill::None;
    let mut effects = Effects::default();
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "at" => (from, angle) = (item.point(EDITOR)?, item.angle()?),
            "start" => from = item.point(EDITOR)?,
            "size" => size = Some(item.point(EDITOR)?),
            "end" => end = Some(item.point(EDITOR)?),
            "margins" => margins = Some(item.margins(EDITOR)?),
            "stroke" => width = stroke::width(&mut item, EDITOR, left_out)?.unwrap_or_default(),
            "fill" => fill = read_fill(&mut item, left_out)?,
            "effects" => effects = Effects::read(&mut item, EDITOR, left_out)?,
            _ => left_out.add_unknown(&item),
        }
    }
    let to = end.or(size.map(|size| from + size)).ok_or_else(|| list.error("a text box has no size"))?;
    let width = pen(width);
    let has_border = width > Length::ZERO || fill != SymbolFill::None;
    let border = has_border.then_some(SymbolDrawing { shape: Shape::Rectangle { from, to }, width, fill });
    if text.is_empty() {
        return Ok((border, None));
    }
    let height = effects.size.height.nm() as f64;
    let usual = Margins::all(Length::from_nm((height * USUAL_MARGIN).round() as i64));
    // KiCad names them as they lie on the page, also when the text runs upwards.
    let margins = match (margins, angle.quarters()) {
        (Some(page), Some(Turn::Quarter | Turn::ThreeQuarters)) => page.turned(),
        (margins, _) => margins.unwrap_or(usual),
    };
    list.draws(&text)?;
    let laid_out = lay_out(&text, &[from, to], angle, effects.style(EDITOR), margins);
    let text = laid_out.map(|(text, at)| SymbolText { text, place: effects.placed(at, angle, EDITOR) });
    Ok((border, text))
}
