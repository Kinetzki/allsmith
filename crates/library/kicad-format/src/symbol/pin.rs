//! Pins of symbols.

use std::ops::RangeInclusive;

use allsmith_electronics_model::{Length, Pin, PinKind, PinShape, Turn};

use super::{EDITOR, typed};
use crate::{
    KicadError,
    effects::{Effects, USUAL_SIZE},
    kinds::Kind,
    left_out::LeftOuts,
    reader::{List, shortened},
};

/// What takes the place of a missing number, as KiCad itself wrote it for a long time.
const NO_NUMBER: &str = "~";

/// Several pins when the number names several, all at the same place.
pub(super) fn read(list: &mut List<'_, '_>, format: u32, left_out: &mut LeftOuts) -> Result<Vec<Pin>, KicadError> {
    let kind = kind(list)?;
    let shape = shape(list)?;
    let mut place = None;
    let mut length = Length::ZERO;
    let mut hidden = false;
    let mut name = String::new();
    let mut number = String::new();
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "at" => place = Some((item.point(EDITOR)?, turn(&mut item)?)),
            "length" => length = item.length(EDITOR)?,
            "hide" => hidden = item.yes()?,
            "name" => name = label(&mut item, format, left_out)?,
            "number" => number = label(&mut item, format, left_out)?,
            "alternate" => left_out.add("alternative functions of pins", &item),
            _ => left_out.add_unknown(&item),
        }
    }
    let (at, turn) = place.ok_or_else(|| list.error("a pin has no place"))?;
    if number.is_empty() {
        left_out.add("missing numbers of pins", list);
        NO_NUMBER.clone_into(&mut number);
    }
    let pin = |number| Pin { number, name: name.clone(), kind, shape, at, turn, length, hidden };
    Ok(numbers(number, list)?.into_iter().map(pin).collect())
}

fn kind(list: &mut List<'_, '_>) -> Result<PinKind, KicadError> {
    let word = list.word()?;
    match word.raw() {
        "unconnected" => Ok(PinKind::NotConnected),
        other => PinKind::called(other)
            .ok_or_else(|| list.error_at(word, format!("`{}` is no kind of pin", shortened(other)))),
    }
}

fn shape(list: &mut List<'_, '_>) -> Result<PinShape, KicadError> {
    let word = list.word()?;
    PinShape::called(word.raw())
        .ok_or_else(|| list.error_at(word, format!("`{}` is no shape of a pin", shortened(word.raw()))))
}

fn turn(list: &mut List<'_, '_>) -> Result<Turn, KicadError> {
    let angle = list.angle()?;
    angle.quarters().ok_or_else(|| list.error("a pin can be turned by 0, 90, 180 or 270 degrees only"))
}

/// The name or number at a pin. Our pins are all labelled in one size.
fn label(list: &mut List<'_, '_>, format: u32, left_out: &mut LeftOuts) -> Result<String, KicadError> {
    let label = typed(list.word()?, format);
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "effects" => {
                // KiCad reads nothing but the height from here.
                let effects = Effects::read(&mut item, EDITOR, &mut LeftOuts::default())?;
                if effects.size.height != USUAL_SIZE {
                    left_out.add("text sizes of pins", &item);
                }
            }
            _ => left_out.add_unknown(&item),
        }
    }
    Ok(label)
}

/// Some of the numbers that stand in brackets.
enum Part<'n> {
    One(&'n str),
    /// With the letters in front of each.
    Range(&'n str, RangeInclusive<u32>),
}

impl<'n> Part<'n> {
    fn read(text: &'n str) -> Option<Self> {
        let Some((first, last)) = text.split_once('-') else { return Some(Self::One(text)) };
        range(first.trim(), last.trim()).map(|(letters, range)| Self::Range(letters, range))
    }
}

/// `[1,3-5]` stands for the pins 1, 3, 4 and 5. What KiCad cannot read in brackets is a number like any other.
fn parts(written: &str) -> Option<Vec<Part<'_>>> {
    let inside = written.strip_prefix('[')?.strip_suffix(']')?;
    let parts = inside.split(',').map(str::trim).filter(|part| !part.is_empty());
    parts.map(Part::read).collect::<Option<Vec<_>>>().filter(|parts| !parts.is_empty())
}

/// Whether KiCad reads other numbers from this one.
pub(crate) fn stands_for_others(number: &str) -> bool {
    parts(number).is_some()
}

fn numbers(written: String, list: &mut List<'_, '_>) -> Result<Vec<String>, KicadError> {
    let mut numbers = Vec::new();
    for part in parts(&written).unwrap_or_default() {
        match part {
            Part::One(number) => numbers.push(number.to_owned()),
            Part::Range(letters, range) => {
                list.makes((range.end() - range.start()) as usize + 1)?;
                numbers.extend(range.map(|number| format!("{letters}{number}")));
            }
        }
    }
    Ok(if numbers.is_empty() { vec![written] } else { numbers })
}

/// `A1` to `A4` are four numbers with the same letters in front.
fn range<'n>(first: &'n str, last: &'n str) -> Option<(&'n str, RangeInclusive<u32>)> {
    let split = |number: &'n str| {
        let letters = number.trim_end_matches(|character: char| character.is_ascii_digit());
        Some((letters, number[letters.len()..].parse().ok()?))
    };
    let ((letters, from), (other_letters, to)) = (split(first)?, split(last)?);
    (letters == other_letters && from <= to).then_some((letters, from..=to))
}
