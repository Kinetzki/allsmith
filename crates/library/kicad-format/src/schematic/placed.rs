//! Symbols as they stand on a sheet.

use allsmith_electronics_model::{Point, Presence, Turn, limits::MAX_FIELDS};

use super::{
    field::{Field, typed},
    losses::Origin,
};
use crate::{KicadError, left_out::LeftOuts, reader::List};

/// The fields that KiCad gives to every symbol, by the names it knows them by, large or small.
pub(super) const REFERENCE: &str = "Reference";
pub(super) const VALUE: &str = "Value";
pub(super) const FOOTPRINT: &str = "Footprint";
const GIVEN: [&str; 5] = [REFERENCE, VALUE, FOOTPRINT, "Datasheet", "Description"];
/// Older ways to say whether a symbol takes part in a simulation.
const FOR_SIMULATION: [&str; 2] = ["Sim.Enable", "Spice_Netlist_Enabled"];

/// Whether a field of a symbol can have this name without being one of KiCad's own. It fills in the text of those that
/// are called like a variable.
pub(crate) fn is_free_name(name: &str) -> bool {
    let is_given = GIVEN.iter().any(|given| name.eq_ignore_ascii_case(given));
    let inside = name.strip_prefix("${").and_then(|rest| rest.strip_suffix('}'));
    let is_variable = inside.is_some_and(|name| name.chars().all(|letter| letter.is_alphanumeric() || letter == '_'));
    !is_given && !is_variable && !FOR_SIMULATION.contains(&name)
}

#[derive(Debug)]
pub(super) struct PlacedSymbol {
    pub origin: Origin,
    /// Under which name the file keeps its copy of the symbol.
    pub copy: String,
    /// The symbol in its library, such as `Device:R`.
    pub library: String,
    pub body_style: u32,
    /// Where `instances` do not say otherwise.
    pub unit: u32,
    pub id: String,
    /// As seen from the upper left corner of the page.
    pub at: Point,
    pub turn: Turn,
    /// Left to right, after turning.
    pub is_mirrored: bool,
    pub presence: Presence,
    pub is_fitted: bool,
    pub is_simulated: bool,
    pub instances: Vec<Instance>,
    pub fields: Vec<Field>,
}

/// What a symbol is called on one of the sheets that its file stands for.
#[derive(Debug)]
pub(super) struct Instance {
    pub project: String,
    /// The ids of the sheets, from the top-level one on.
    pub path: String,
    pub reference: String,
    pub unit: u32,
}

impl PlacedSymbol {
    pub fn read(
        list: &mut List<'_, '_>,
        origin: Origin,
        format: u32,
        left_out: &mut LeftOuts,
    ) -> Result<Self, KicadError> {
        let mut symbol = Self {
            origin,
            copy: String::new(),
            library: String::new(),
            body_style: 1,
            unit: 1,
            id: String::new(),
            at: Point::ORIGIN,
            turn: Turn::None,
            is_mirrored: false,
            presence: Presence::default(),
            is_fitted: true,
            is_simulated: true,
            instances: Vec::new(),
            fields: Vec::new(),
        };
        while let Some(mut item) = list.next_list()? {
            symbol.read_part(&mut item, format, left_out)?;
        }
        if symbol.library.is_empty() {
            return Err(list.error("a symbol does not say from which library it is"));
        }
        if symbol.copy.is_empty() {
            symbol.copy.clone_from(&symbol.library);
        }
        Ok(symbol)
    }

    /// The text of one of the fields that every symbol has.
    pub fn text(&self, name: &str) -> &str {
        self.field(name).map_or("", |field| &field.text)
    }

    pub fn field(&self, name: &str) -> Option<&Field> {
        self.fields.iter().find(|field| field.name.eq_ignore_ascii_case(name))
    }

    /// All but those that every symbol of KiCad has for its reference, value and footprint.
    pub fn own_fields(&self) -> impl Iterator<Item = &Field> {
        let is_known =
            |field: &Field| [REFERENCE, VALUE, FOOTPRINT].iter().any(|known| field.name.eq_ignore_ascii_case(known));
        self.fields.iter().filter(move |field| !is_known(field))
    }

    fn read_part(&mut self, list: &mut List<'_, '_>, format: u32, left_out: &mut LeftOuts) -> Result<(), KicadError> {
        match list.name() {
            "lib_name" => self.copy = list.text()?.into_owned(),
            "lib_id" => self.library = list.text()?.into_owned(),
            "at" => {
                self.at = list.spot()?;
                self.turn = self.turn + list.turn()?;
            }
            "mirror" => {
                let axis = list.word()?;
                self.is_mirrored = true;
                match axis.raw() {
                    // Upside down is the same as left to right after another half turn.
                    "x" => self.turn = self.turn + Turn::Half,
                    "y" => {}
                    _ => return Err(list.error_at(axis, "a symbol can be mirrored at x or y alone")),
                }
            }
            "unit" => self.unit = list.count()?,
            "convert" | "body_style" => self.body_style = list.count()?.max(1),
            "in_bom" => self.presence.in_bill = list.yes()?,
            "on_board" => self.presence.on_board = list.yes()?,
            "in_pos_files" => self.presence.in_placement = list.yes()?,
            "dnp" => self.is_fitted = !list.yes()?,
            "exclude_from_sim" => self.is_simulated &= !list.yes()?,
            "uuid" => self.id = list.id()?,
            "property" => self.read_property(list, format, left_out)?,
            "instances" => self.read_instances(list, format, left_out)?,
            "default_instance" => {
                while let Some(mut item) = list.next_list()? {
                    self.read_overwritten(&mut item, format)?;
                }
            }
            "pin" => {
                while let Some(item) = list.next_list()? {
                    if item.name() == "alternate" {
                        left_out.add("alternative pin functions", &item);
                    }
                }
            }
            "fields_autoplaced" => {}
            _ => left_out.add_unknown(list),
        }
        Ok(())
    }

    fn read_property(
        &mut self,
        list: &mut List<'_, '_>,
        format: u32,
        left_out: &mut LeftOuts,
    ) -> Result<(), KicadError> {
        let Some(field) = Field::read(list, format, &GIVEN, left_out)? else { return Ok(()) };
        if FOR_SIMULATION.contains(&field.name.as_str()) {
            // `0`, `N`, `no` or `false`.
            self.is_simulated &= !field.text.starts_with(['0', 'N', 'n', 'F', 'f']);
            return Ok(());
        }
        let is_named = |name: &str| field.name.eq_ignore_ascii_case(name);
        let is_drawn = !field.place.hidden && !field.text.is_empty();
        if is_drawn && !is_named(REFERENCE) && !is_named(VALUE) {
            left_out.add("fields shown besides reference and value", list);
        }
        if let Some(name) = GIVEN.iter().find(|name| is_named(name)) {
            self.set(Field { name: (*name).to_owned(), ..field });
        } else if !field.text.is_empty() {
            // Our model says what is wrong with a symbol that has more than it allows.
            if self.fields.len() <= MAX_FIELDS + GIVEN.len() {
                let name = self.free_name(&field.name);
                self.fields.push(Field { name, ..field });
            }
        }
        Ok(())
    }

    fn set(&mut self, field: Field) {
        match self.fields.iter_mut().find(|known| known.name == field.name) {
            Some(known) => *known = field,
            None => self.fields.push(field),
        }
    }

    /// As KiCad names a second field of the same name.
    fn free_name(&self, name: &str) -> String {
        let is_free = |name: &str| self.fields.iter().all(|field| field.name != name);
        let numbered = (1..=self.fields.len()).map(|number| format!("{name}_{number}"));
        let mut names = std::iter::once(name.to_owned()).chain(numbered);
        names.find(|name| is_free(name)).unwrap_or_else(|| name.to_owned())
    }

    fn read_instances(
        &mut self,
        list: &mut List<'_, '_>,
        format: u32,
        left_out: &mut LeftOuts,
    ) -> Result<(), KicadError> {
        while let Some(mut of_project) = list.next_list()? {
            if of_project.name() != "project" {
                return Err(of_project.error("only projects can stand in `instances`"));
            }
            let project = of_project.text()?.into_owned();
            while let Some(mut of_path) = of_project.next_list()? {
                if of_path.name() != "path" {
                    return Err(of_path.error("only paths can stand in a project of `instances`"));
                }
                let mut instance =
                    Instance { project: project.clone(), path: of_path.id()?, reference: String::new(), unit: 1 };
                while let Some(mut item) = of_path.next_list()? {
                    match item.name() {
                        "reference" => instance.reference = item.text()?.into_owned(),
                        "unit" => instance.unit = item.count()?,
                        "variant" => left_out.add("variants", &item),
                        _ => self.read_overwritten(&mut item, format)?,
                    }
                }
                self.instances.push(instance);
            }
        }
        Ok(())
    }

    /// KiCad knows only one value and one footprint for all sheets, and takes those that it reads last.
    fn read_overwritten(&mut self, list: &mut List<'_, '_>, format: u32) -> Result<(), KicadError> {
        let name = match list.name() {
            "value" => VALUE,
            "footprint" => FOOTPRINT,
            _ => return Ok(()),
        };
        let text = typed(list.word()?, format, true);
        if let Some(field) = self.fields.iter_mut().find(|field| field.name == name) {
            field.text = text;
        }
        Ok(())
    }
}
