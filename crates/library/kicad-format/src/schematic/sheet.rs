//! Sheets within a sheet.

use allsmith_electronics_model::{Point, Presence, Turn};

use super::{
    field::Field,
    label::note_direction,
    losses::{Numbers, Origin},
};
use crate::{KicadError, left_out::LeftOuts, reader::List};

const MAX_PAGE_NUMBER_CHARS: usize = 100;
/// The fields that every sheet has, by their names of today and of old.
const GIVEN: [&str; 4] = ["Sheetname", "Sheet name", "Sheetfile", "Sheet file"];

/// A sheet within another one.
#[derive(Debug, Clone)]
pub(crate) struct SheetLink {
    /// As it is written there, seen from the file it stands in.
    pub file: String,
    pub line: u32,
}

#[derive(Debug)]
pub(super) struct SheetSymbol {
    pub origin: Origin,
    pub link: SheetLink,
    pub id: String,
    pub name: String,
    /// Beside its name and file.
    pub fields: Vec<(String, String)>,
    /// As seen from the upper left corner of the page.
    pub at: Point,
    pub pins: Vec<SheetPin>,
    pub presence: Presence,
    pub is_fitted: bool,
    pub is_simulated: bool,
    /// The numbers of its page, by the path of the sheet it stands on.
    pub numbers: Vec<(String, String)>,
}

/// Leads to the hierarchical labels of its name within the sheet.
#[derive(Debug)]
pub(super) struct SheetPin {
    pub origin: Origin,
    pub name: String,
    pub is_output: bool,
    pub at: Point,
    /// Where the text runs, which is into the sheet.
    pub turn: Turn,
}

impl SheetSymbol {
    pub fn read(
        list: &mut List<'_, '_>,
        numbers: &mut Numbers,
        format: u32,
        left_out: &mut LeftOuts,
    ) -> Result<Self, KicadError> {
        let origin = numbers.next(list);
        let mut sheet = Self {
            origin,
            link: SheetLink { file: String::new(), line: origin.line },
            id: String::new(),
            name: String::new(),
            fields: Vec::new(),
            at: Point::ORIGIN,
            pins: Vec::new(),
            presence: Presence::default(),
            is_fitted: true,
            is_simulated: true,
            numbers: Vec::new(),
        };
        let mut size = Point::ORIGIN;
        let mut has_name = false;
        while let Some(mut item) = list.next_list()? {
            match item.name() {
                "at" => sheet.at = item.spot()?,
                "size" => size = item.spot()?,
                "in_bom" => sheet.presence.in_bill = item.yes()?,
                "on_board" => sheet.presence.on_board = item.yes()?,
                "dnp" => sheet.is_fitted = !item.yes()?,
                "exclude_from_sim" => sheet.is_simulated = !item.yes()?,
                "uuid" => sheet.id = item.id()?,
                "property" => has_name |= sheet.read_property(&mut item, format, left_out)?,
                "pin" => sheet.pins.push(SheetPin::read(&mut item, numbers, left_out)?),
                "instances" => sheet.read_numbers(&mut item, left_out)?,
                "fields_autoplaced" | "stroke" | "fill" => {}
                _ => left_out.add_unknown(&item),
            }
        }
        if !has_name || sheet.link.file.is_empty() {
            return Err(list.error("a sheet has no name or no file"));
        }
        for pin in &mut sheet.pins {
            pin.move_to_edge(sheet.at, sheet.at + size);
        }
        Ok(sheet)
    }

    /// Whether it is the name of the sheet.
    fn read_property(
        &mut self,
        list: &mut List<'_, '_>,
        format: u32,
        left_out: &mut LeftOuts,
    ) -> Result<bool, KicadError> {
        let Some(field) = Field::read(list, format, &GIVEN, left_out)? else { return Ok(false) };
        match field.name.to_ascii_lowercase().as_str() {
            "sheetname" | "sheet name" => {
                self.name = field.text;
                return Ok(true);
            }
            "sheetfile" | "sheet file" => self.link.file = field.text,
            _ => {
                if !field.text.is_empty() {
                    left_out.add("fields of sheets", list);
                }
                self.fields.push((field.name, field.text));
            }
        }
        Ok(false)
    }

    fn read_numbers(&mut self, list: &mut List<'_, '_>, left_out: &mut LeftOuts) -> Result<(), KicadError> {
        while let Some(mut of_project) = list.next_list()? {
            // The path says enough, whatever the project was called when the sheet got its number.
            of_project.word()?;
            while let Some(mut of_path) = of_project.next_list()? {
                let path = of_path.id()?;
                while let Some(mut item) = of_path.next_list()? {
                    match item.name() {
                        "page" => self.numbers.push((path.clone(), page_number(&mut item)?)),
                        "variant" => left_out.add("variants", &item),
                        _ => left_out.add_unknown(&item),
                    }
                }
            }
        }
        Ok(())
    }
}

/// As KiCad reads it: without blanks. What stands behind the first letters makes no difference to an order.
pub(super) fn page_number(list: &mut List<'_, '_>) -> Result<String, KicadError> {
    Ok(list.text()?.chars().filter(|letter| !letter.is_whitespace()).take(MAX_PAGE_NUMBER_CHARS).collect())
}

impl SheetPin {
    fn read(list: &mut List<'_, '_>, numbers: &mut Numbers, left_out: &mut LeftOuts) -> Result<Self, KicadError> {
        let origin = numbers.next(list);
        let name = list.text()?.into_owned();
        let mut pin = Self { origin, name, is_output: false, at: Point::ORIGIN, turn: Turn::Half };
        let direction = list.word()?;
        pin.is_output = direction.raw() == "output";
        note_direction(list, direction, left_out)?;
        while let Some(mut item) = list.next_list()? {
            match item.name() {
                "at" => {
                    pin.at = item.spot()?;
                    // The angle says at which edge the pin is: 0 is the right one, and it goes on counterclockwise.
                    pin.turn = item.turn()? + Turn::Half;
                }
                "effects" | "uuid" => {}
                _ => left_out.add_unknown(&item),
            }
        }
        Ok(pin)
    }

    /// KiCad puts every pin on the edge that it belongs to, wherever the file says that it is.
    fn move_to_edge(&mut self, corner: Point, opposite: Point) {
        match self.turn {
            Turn::Half => self.at.x = opposite.x,
            Turn::None => self.at.x = corner.x,
            Turn::ThreeQuarters => self.at.y = corner.y,
            Turn::Quarter => self.at.y = opposite.y,
        }
    }
}
