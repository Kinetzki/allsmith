//! One symbol as a library has it. When it is derived from another, only what differs stands there.

use allsmith_electronics_model::{
    Angle, Length, LibraryRef, PinLabels, Point, SymbolUnit, TextPlace,
    limits::{MAX_MARKS, MAX_PINS, MAX_UNITS},
};

use super::{EDITOR, drawing, pin, typed, typed_field};
use crate::{
    KicadError,
    effects::Effects,
    escapes::unguarded,
    left_out::{LeftOuts, PRIVATE},
    reader::{List, shortened},
    simulation::Fields,
};

#[derive(Default)]
pub(super) struct RawSymbol<'a> {
    pub file: &'a str,
    pub line: u32,
    pub name: String,
    pub parent: Option<String>,
    pub is_supply: bool,
    pub on_board: Option<bool>,
    pub in_bill: Option<bool>,
    pub in_placement: Option<bool>,
    pub pin_labels: PinLabels,
    pub keywords: String,
    /// The first one holds what all units have in common.
    pub units: Vec<SymbolUnit>,
    /// The fields about its simulation, by their names.
    pub simulation: Vec<(String, String)>,
    pub left_out: LeftOuts,
    fields: [Option<Field>; FIELDS.len()],
    format: u32,
    pins: usize,
}

pub(super) struct Field {
    pub text: String,
    pub place: TextPlace,
}

/// The fields that every symbol has.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Known {
    Reference,
    Value,
    Footprint,
    Datasheet,
    Description,
}

const FIELDS: [(&str, Known); 5] = [
    ("Reference", Known::Reference),
    ("Value", Known::Value),
    ("Footprint", Known::Footprint),
    ("Datasheet", Known::Datasheet),
    ("Description", Known::Description),
];

impl<'a> RawSymbol<'a> {
    pub fn read(list: &mut List<'_, 'a>, format: u32) -> Result<Self, KicadError> {
        let (file, line) = (list.file(), list.line());
        let mut symbol = Self { file, line, name: list.word()?.item_name(), format, ..Self::default() };
        while let Some(mut item) = list.next_list()? {
            symbol.read_part(&mut item)?;
        }
        Ok(symbol)
    }

    pub fn field(&self, known: Known) -> Option<&Field> {
        self.fields[known as usize].as_ref()
    }

    fn read_part(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        match list.name() {
            "extends" => self.parent = Some(list.word()?.item_name()),
            "property" => self.read_property(list)?,
            "symbol" => self.read_unit(list)?,
            "power" => {
                self.is_supply = true;
                if list.next_word()?.is_some_and(|word| word.is("local")) {
                    self.left_out.add("supply names that hold on one sheet only", list);
                }
            }
            "in_bom" => self.in_bill = Some(list.yes()?),
            "on_board" => self.on_board = Some(list.yes()?),
            "in_pos_files" => self.in_placement = Some(list.yes()?),
            "pin_numbers" | "pin_names" => self.read_pin_labels(list)?,
            "exclude_from_sim" => self.left_out.add_if_set("marks for simulation", list)?,
            "duplicate_pin_numbers_are_jumpers" => self.left_out.add_if_set("pins joined inside a part", list)?,
            "jumper_pin_groups" => {
                if list.next_list()?.is_some() {
                    self.left_out.add("pins joined inside a part", list);
                }
            }
            "embedded_fonts" => self.left_out.add_if_set("embedded fonts", list)?,
            "embedded_files" => self.left_out.add("embedded files", list),
            // The alternative bodies themselves are noted where they are drawn.
            "body_styles" => {}
            // What is drawn outside of all units belongs to the first.
            _ => self.read_item(1, list)?,
        }
        Ok(())
    }

    fn read_pin_labels(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        let is_about_names = list.name() == "pin_names";
        while let Some(mut item) = list.next_list()? {
            match item.name() {
                "hide" if is_about_names => self.pin_labels.names = !item.yes()?,
                "hide" => self.pin_labels.numbers = !item.yes()?,
                "offset" => self.pin_labels.name_offset = item.length(EDITOR)?.max(Length::ZERO),
                _ => self.left_out.add_unknown(&item),
            }
        }
        Ok(())
    }

    fn read_property(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        let name = list.word()?;
        if name.is("private") {
            self.left_out.add(PRIVATE, list);
            return Ok(());
        }
        let (name, text) = (name.text(), list.word()?);
        let Some((_, known)) = FIELDS.iter().find(|(field, _)| name.eq_ignore_ascii_case(field)) else {
            self.read_other_property(&name, typed(text, self.format), list);
            return Ok(());
        };
        let text = typed_field(text, self.format);
        if *known == Known::Footprint && !text.is_empty() && text.parse::<LibraryRef>().is_err() {
            self.left_out.add("footprints without a library", list);
        }
        self.left_out.add_variables(&text, &[], list);
        let place = read_place(list, &mut self.left_out)?;
        let is_drawn = matches!(known, Known::Reference | Known::Value);
        if !is_drawn && !place.hidden && !text.is_empty() {
            self.left_out.add("fields shown besides reference and value", list);
        }
        self.fields[*known as usize] = Some(Field { text: unguarded(&text), place });
        Ok(())
    }

    fn read_other_property(&mut self, name: &str, text: String, list: &List<'_, '_>) {
        match name {
            "ki_keywords" => self.keywords = text,
            // Libraries of KiCad 7 that were only partly rewritten still have it here.
            "ki_description" => {
                let place = Effects::default().placed(Point::ORIGIN, Angle::ZERO, EDITOR);
                self.fields[Known::Description as usize] = Some(Field { text, place });
            }
            "ki_locked" => self.left_out.add("units that must not be swapped", list),
            "ki_fp_filters" if !text.is_empty() => self.left_out.add("footprint filters", list),
            _ if Fields::is_one(name) => self.simulation.push((name.to_owned(), text)),
            _ if !text.is_empty() => self.left_out.add("additional fields", list),
            _ => {}
        }
    }

    fn read_unit(&mut self, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        let name = list.word()?.item_name();
        let Some((number, style)) = unit_and_style(&name, &self.name) else {
            return Err(list.error(format!("`{}` is no unit of `{}`", shortened(&name), shortened(&self.name))));
        };
        list.at_most(MAX_UNITS, number, "units")?;
        self.unit(number);
        if style > 1 {
            self.left_out.add("alternative bodies", list);
            return Ok(());
        }
        while let Some(mut item) = list.next_list()? {
            match item.name() {
                "unit_name" => self.unit(number).name = item.text()?.into_owned(),
                _ => self.read_item(number, &mut item)?,
            }
        }
        Ok(())
    }

    /// There are as many units as the highest number says, also when some of them are missing.
    fn unit(&mut self, number: usize) -> &mut SymbolUnit {
        if self.units.len() <= number {
            self.units.resize_with(number + 1, SymbolUnit::default);
        }
        &mut self.units[number]
    }

    fn read_item(&mut self, number: usize, list: &mut List<'_, '_>) -> Result<(), KicadError> {
        let left_out = &mut self.left_out;
        let (mut pins, mut drawing, mut text) = (Vec::new(), None, None);
        match list.name() {
            // KiCad takes them from the original alone, too.
            _ if self.parent.is_some() => left_out.add("own pins and drawings of derived symbols", list),
            "pin" => pins = pin::read(list, self.format, left_out)?,
            "arc" | "bezier" | "circle" | "polyline" | "rectangle" => drawing = drawing::read_shape(list, left_out)?,
            "text" => text = drawing::read_text(list, left_out)?,
            "text_box" => (drawing, text) = drawing::read_text_box(list, left_out)?,
            _ => left_out.add_unknown(list),
        }
        self.pins += pins.len();
        list.at_most(MAX_PINS, self.pins, "pins")?;
        let unit = self.unit(number);
        unit.pins.extend(pins);
        unit.drawings.extend(drawing);
        unit.texts.extend(text);
        list.at_most(MAX_MARKS, unit.drawings.len(), "shapes in one unit")?;
        list.at_most(MAX_MARKS, unit.texts.len(), "texts in one unit")
    }
}

/// Where a field stands and how it is written.
fn read_place(list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<TextPlace, KicadError> {
    let mut at = Point::ORIGIN;
    let mut angle = Angle::ZERO;
    let mut is_hidden = false;
    let mut effects = Effects::default();
    while let Some(mut item) = list.next_list()? {
        match item.name() {
            "at" => (at, angle) = (item.point(EDITOR)?, item.angle()?),
            "hide" => is_hidden = item.yes()?,
            "effects" => effects = Effects::read(&mut item, EDITOR, left_out)?,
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
    Ok(effects.placed(at, angle, EDITOR))
}

/// The unit `R_2_1` of the symbol `R` has the number 2 and the first body style.
fn unit_and_style(name: &str, symbol: &str) -> Option<(usize, u32)> {
    let (unit, style) = name.strip_prefix(symbol)?.strip_prefix('_')?.split_once('_')?;
    Some((unit.parse().ok()?, style.parse().ok()?))
}
