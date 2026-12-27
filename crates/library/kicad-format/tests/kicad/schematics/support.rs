//! Writes small schematics as KiCad 10 does, and reads them.
//!
//! Places are counted in steps of 1.27 mm from the upper left corner of the page, with y pointing down.

use std::{collections::BTreeMap, convert::Infallible, fmt::Write, sync::Arc};

use allsmith_electronics_model::{Catalog, Circuit, check};
use allsmith_kicad_format::{
    KicadError, KicadProject, LeftOut, ModelFiles, ProjectError, Reading, read_project, testing::no_models,
};

pub type Spot = (i32, i32);
pub type Files = BTreeMap<String, String>;

/// The name of every small project, and of its first sheet.
pub const PROJECT: &str = "small";

/// The symbols that small schematics can use, and how their pins lie around their origin:
///
/// - `R` and `C`: pin 1 two steps to the left, pin 2 two steps to the right.
/// - `Angle`: pin 1 two steps to the left, pin 2 two steps up.
/// - `Dual`: the same twice, as unit A with the pins 1 and 2 and unit B with the pins 3 and 4.
/// - `Chip`: pin 1 `IO` two steps to the left, the hidden supply pins 2 `VCC` two steps up and 3 `GND` two steps down.
/// - `Open`: as `R`, but pin 2 must stay unconnected.
/// - `Link`: three pins 1, 2 and 3 on the left, on the right and two steps down, of which 1 and 2 are joined inside.
/// - `Twin`: two pins with the number 1, joined inside.
/// - `Stack`: the pins 1, 2 and 3 in one on the left, 4 on the right, 5 two steps up, and A1 and A12 in one two steps
///   down. Inside, the first is joined with 4 and the last with 5.
/// - `Logo`: nothing but a circle.
/// - `GND` and `VCC` name a net everywhere, `Local` does so on its sheet, `Flag` is a mark. Their pin is at the origin.
const SYMBOLS: &str = include_str!("symbols.txt");

#[derive(Clone)]
pub struct Sheet {
    file: String,
    items: String,
    count: usize,
}

/// `file` is the name of the file without its ending.
pub fn sheet(file: &str) -> Sheet {
    Sheet { file: file.to_owned(), items: String::new(), count: 0 }
}

/// The files of a project.
pub fn files(sheets: impl IntoIterator<Item = Sheet>) -> Files {
    sheets.into_iter().map(|sheet| (format!("{}.kicad_sch", sheet.file), sheet.text())).collect()
}

pub fn read(files: &Files) -> Result<Reading<KicadProject>, KicadError> {
    read_with(files, &no_models)
}

pub fn read_with(files: &Files, models: ModelFiles<'_>) -> Result<Reading<KicadProject>, KicadError> {
    let read = |path: &str| Ok::<_, Infallible>(files.get(path).map(|text| text.clone().into_bytes()));
    let reading = read_project(PROJECT, &read, models).map_err(|error| match error {
        ProjectError::Kicad(error) => error,
        other => panic!("{other}"),
    })?;
    check_model(&reading.item);
    Ok(reading)
}

/// Whatever the files say, what comes out has to be right for our model.
pub fn check_model(project: &KicadProject) {
    let circuit = project.circuit.as_ref().unwrap();
    let symbols: Vec<_> = project.symbols.iter().cloned().map(Arc::new).collect();
    symbols.iter().for_each(|symbol| check::symbol(symbol).unwrap());
    let models: Vec<_> = project.models.iter().cloned().map(Arc::new).collect();
    models.iter().for_each(|model| check::simulation_model(model).unwrap());
    check::circuit(circuit).unwrap();
    let catalog = Catalog { symbols: &symbols, simulation_models: &models, ..Catalog::default() };
    check::circuit_links(circuit, catalog).unwrap();
}

/// A first sheet with this in it, which begins in the second line.
pub fn file(contents: &str) -> String {
    let symbols = SYMBOLS.replace('\n', " ");
    format!(
        "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"{}\") \
         (paper \"A4\") {symbols}\n{contents}\n)",
        id(PROJECT)
    )
}

/// What was left out, how often, and the line of the first.
pub fn summary(left_out: &[LeftOut]) -> Vec<(&str, u32, u32)> {
    left_out.iter().map(|loss| (loss.what.as_str(), loss.count, loss.line)).collect()
}

/// The circuit of files that are in order.
pub fn circuit(files: &Files) -> Circuit {
    read(files).unwrap().item.circuit.unwrap()
}

/// The circuit of a project with nothing but this sheet.
pub fn alone(sheet: Sheet) -> Circuit {
    circuit(&files([sheet]))
}

/// What is left out of such a project, and how often.
pub fn left_out_of(sheet: Sheet) -> Vec<(String, u32)> {
    let left_out = read(&files([sheet])).unwrap().left_out;
    left_out.into_iter().map(|loss| (loss.what, loss.count)).collect()
}

/// An id that depends only on what it is for.
pub fn id(of: &str) -> String {
    let hash =
        of.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01b3));
    format!("{:08x}-0000-4000-8000-{:012x}", hash >> 32, hash & 0xffff_ffff)
}

/// The path of a sheet: the ids of all sheets from the first one on. `names` are those of the sheets below it.
pub fn path(names: &str) -> String {
    let mut path = format!("/{}", id(PROJECT));
    names.split('/').filter(|name| !name.is_empty()).for_each(|name| path = format!("{path}/{}", id(name)));
    path
}

fn mm(steps: i32) -> f64 {
    f64::from(steps) * 1.27
}

fn at((x, y): Spot) -> String {
    format!("{:.2} {:.2}", mm(x), mm(y))
}

impl Sheet {
    /// Something as it stands in a file. `{id}` becomes an id of its own.
    pub fn item(mut self, text: &str) -> Self {
        self.count += 1;
        let id = id(&format!("{}{}", self.file, self.count));
        writeln!(self.items, "{}", text.replace("{id}", &id)).expect("a text takes everything");
        self
    }

    pub fn wire(self, from: Spot, to: Spot) -> Self {
        self.item(&format!("(wire (pts (xy {}) (xy {})) (uuid \"{{id}}\"))", at(from), at(to)))
    }

    pub fn bus(self, from: Spot, to: Spot) -> Self {
        self.item(&format!("(bus (pts (xy {}) (xy {})) (uuid \"{{id}}\"))", at(from), at(to)))
    }

    /// The short slanted line between a wire and a bus. It goes down and to the right.
    pub fn entry(self, from: Spot) -> Self {
        self.item(&format!("(bus_entry (at {}) (size 2.54 2.54) (uuid \"{{id}}\"))", at(from)))
    }

    pub fn dot(self, spot: Spot) -> Self {
        self.item(&format!("(junction (at {}) (diameter 0) (color 0 0 0 0) (uuid \"{{id}}\"))", at(spot)))
    }

    pub fn unused(self, spot: Spot) -> Self {
        self.item(&format!("(no_connect (at {}) (uuid \"{{id}}\"))", at(spot)))
    }

    /// `kind` is `label`, `global_label` or `hierarchical_label`.
    fn name(self, kind: &str, name: &str, spot: Spot) -> Self {
        let shape = if kind == "label" { "" } else { " (shape passive)" };
        self.item(&format!("({kind} \"{name}\"{shape} (at {} 0) (uuid \"{{id}}\"))", at(spot)))
    }

    pub fn label(self, name: &str, spot: Spot) -> Self {
        self.name("label", name, spot)
    }

    pub fn global(self, name: &str, spot: Spot) -> Self {
        self.name("global_label", name, spot)
    }

    /// Leads to the pin of that name at the sheet above.
    pub fn upwards(self, name: &str, spot: Spot) -> Self {
        self.name("hierarchical_label", name, spot)
    }

    /// `kind` is one of the symbols. `reference` can name the unit, as in `U1B`.
    pub fn part(self, kind: &str, reference: &str, spot: Spot) -> Self {
        self.turned(kind, reference, spot, "0")
    }

    /// `turn` is an angle and, if it is mirrored, how: `90) (mirror x`.
    pub fn turned(self, kind: &str, reference: &str, spot: Spot, turn: &str) -> Self {
        self.symbol(kind, reference, spot, turn, &[("", reference)], "")
    }

    /// The same symbol on a file that several sheets use. `references` has one for each path of names of sheets.
    pub fn part_of(self, kind: &str, references: &[(&str, &str)], spot: Spot) -> Self {
        self.symbol(kind, references[0].1, spot, "0", references, "")
    }

    /// `marks` are further items of the symbol.
    pub fn marked(self, kind: &str, reference: &str, spot: Spot, marks: &str) -> Self {
        self.symbol(kind, reference, spot, "0", &[("", reference)], marks)
    }

    fn symbol(
        self,
        kind: &str,
        reference: &str,
        spot: Spot,
        turn: &str,
        references: &[(&str, &str)],
        marks: &str,
    ) -> Self {
        let split = |reference: &str| match reference.strip_suffix('B') {
            Some(start) if kind == "Dual" => (start.to_owned(), 2),
            _ => (reference.trim_end_matches('A').to_owned(), 1),
        };
        let (reference, unit) = split(reference);
        let mut instances = String::new();
        for (sheet, reference) in references {
            let (reference, unit) = split(reference);
            write!(instances, "(path \"{}\" (reference \"{reference}\") (unit {unit}))", path(sheet))
                .expect("a text takes everything");
        }
        let at = at(spot);
        let value = if marks.contains("\"Value\"") { String::new() } else { property("Value", kind, &at) };
        let reference = property("Reference", &reference, &at);
        self.item(&format!(
            "(symbol (lib_id \"Test:{kind}\") (at {at} {turn}) (unit {unit}) (uuid \"{{id}}\") {reference} {value} \
             {marks} (instances (project \"{PROJECT}\" {instances})))"
        ))
    }

    /// A supply symbol with this text. Its number is no matter, because KiCad lists none of them.
    pub fn supply(self, kind: &str, text: &str, spot: Spot) -> Self {
        let value = property("Value", text, &at(spot));
        let reference = format!("#PWR{:03}", self.count);
        self.symbol(kind, &reference, spot, "0", &[("", &reference)], &value)
    }

    /// A sheet that is ten steps wide. The pins are on its left edge, each so many steps below its corner. One whose
    /// name ends in `>` is an output.
    pub fn within(self, name: &str, file: &str, corner: Spot, pins: &[(&str, i32)]) -> Self {
        let number = self.count + 2;
        self.numbered(name, file, corner, pins, ("", &number.to_string()))
    }

    /// `above` are the names of the sheets that this one is in, and `number` is that of its page there.
    pub fn numbered(
        self,
        name: &str,
        file: &str,
        corner: Spot,
        pins: &[(&str, i32)],
        (above, number): (&str, &str),
    ) -> Self {
        let pins = pins.iter().map(|(pin, down)| {
            let at = at((corner.0, corner.1 + down));
            let (pin, direction) = pin.strip_suffix('>').map_or((*pin, "passive"), |pin| (pin, "output"));
            format!("(pin \"{pin}\" {direction} (at {at} 180) (uuid \"{}\"))", id(&format!("{name}{pin}")))
        });
        let pins: String = pins.collect();
        let place = at(corner);
        let (sheet_name, sheet_file) =
            (property("Sheetname", name, &place), property("Sheetfile", &format!("{file}.kicad_sch"), &place));
        let above = path(above);
        self.item(&format!(
            "(sheet (at {place}) (size 12.70 25.40) (uuid \"{}\") {sheet_name} {sheet_file} {pins} \
             (instances (project \"{PROJECT}\" (path \"{above}\" (page \"{number}\")))))",
            id(name)
        ))
    }

    pub fn text(&self) -> String {
        let (file, items) = (id(&self.file), &self.items);
        let numbers = if self.file == PROJECT { "(sheet_instances (path \"/\" (page \"1\")))" } else { "" };
        format!(
            "(kicad_sch (version 20260306) (generator \"eeschema\") (generator_version \"10.0\") (uuid \"{file}\")\n\
             (paper \"A4\")\n{SYMBOLS}\n{items}{numbers})\n"
        )
    }
}

pub fn property(name: &str, text: &str, at: &str) -> String {
    format!("(property \"{name}\" \"{text}\" (at {at} 0))")
}
