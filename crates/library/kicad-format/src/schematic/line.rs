//! Wires and buses, and what marks single places on them.

use allsmith_electronics_model::{Length, Point};

use super::losses::Origin;
use crate::{KicadError, effects::note_colour, left_out::LeftOuts, measures::Editor, reader::List, stroke};

/// A wire or a bus, or the short slanted line with which a wire enters a bus. As seen from the upper left corner.
#[derive(Debug, Clone, Copy)]
pub(super) struct Line {
    pub origin: Origin,
    pub from: Point,
    pub to: Point,
}

/// A mark that a pin or wire is left unconnected on purpose.
#[derive(Debug, Clone, Copy)]
pub(super) struct Unused {
    pub origin: Origin,
    pub at: Point,
}

pub(super) fn read_line(list: &mut List<'_, '_>, origin: Origin, left_out: &mut LeftOuts) -> Result<Line, KicadError> {
    let mut ends = None;
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "pts" => ends = Some(read_ends(&mut item)?),
            "stroke" => read_stroke(&mut item, left_out)?,
            "uuid" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    let (from, to) = ends.ok_or_else(|| list.error(format!("a {} has no ends", list.name())))?;
    Ok(Line { origin, from, to })
}

fn read_ends(list: &mut List<'_, '_>) -> Result<(Point, Point), KicadError> {
    let mut points = Vec::with_capacity(2);
    while let Some(mut item) = list.next_list()? {
        if item.name() != "xy" || points.len() == 2 {
            return Err(item.error("a line has to have two ends and nothing between them"));
        }
        points.push(item.spot()?);
    }
    match points.as_slice() {
        [from, to] => Ok((*from, *to)),
        _ => Err(list.error("a line has to have two ends")),
    }
}

pub(super) fn read_entry(list: &mut List<'_, '_>, origin: Origin, left_out: &mut LeftOuts) -> Result<Line, KicadError> {
    let (mut from, mut size) = (Point::ORIGIN, Point::ORIGIN);
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "at" => from = item.spot()?,
            "size" => size = item.spot()?,
            "stroke" => read_stroke(&mut item, left_out)?,
            "uuid" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    Ok(Line { origin, from, to: from + size })
}

fn read_stroke(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<(), KicadError> {
    if stroke::width(list, Editor::Symbols, left_out)?.is_some_and(|width| width > Length::ZERO) {
        left_out.add("widths of wires", list);
    }
    Ok(())
}

/// Where the mark of a net class stands.
pub(super) fn read_class_mark(list: &mut List<'_, '_>) -> Result<Point, KicadError> {
    let mut at = Point::ORIGIN;
    while let Some(mut item) = list.next_list()? {
        if item.name() == "at" {
            at = item.spot()?;
        }
    }
    Ok(at)
}

/// Where a junction or a mark for an unused pin stands.
pub(super) fn read_place(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<Point, KicadError> {
    let mut at = Point::ORIGIN;
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "at" => at = item.spot()?,
            "color" => note_colour(&mut item, left_out)?,
            "diameter" | "uuid" => {}
            _ => left_out.add_unknown(&item),
        }
    }
    Ok(at)
}
