//! What we write into a file with a model for KiCad beside the model itself (A327), so that nothing gets lost on the
//! way there and back.

use std::collections::BTreeMap;

use allsmith_electronics_model::{Behavior, DataSheet, ModelCopy, ModelText, Quantity, SimulationModel};
use allsmith_model_reader::{Model, ModelFile, number, read_again, with_names};
use serde_json::{Map, Value};

use super::shelf::reason;

/// Stands in front of the name of a model. In a circuit its text can have another one.
const NAME: &str = "allsmith: ";
/// Stands in front of the name of the file that the model came from.
const FILE: &str = "From the file ";
/// Stands above the values, such as `forward_voltage = 2.0`.
const FROM_VALUES: &str = "Made from the values of a data sheet:";
const IS: &str = " = ";
const GENERIC: &str = "For any part of this kind. It has the numbers of no data sheet.";
/// Stands in front of the names of numbers that the model itself does not have. For KiCad they get into its head.
const ASKED: &str = "Numbers that it asks for: ";
/// Stands above a part that is there for the pins of a component.
const JOINED: &str = "Everything that one component has of this model.";

/// The comments above a model.
pub fn notes(model: &SimulationModel, asked: &[String]) -> Vec<String> {
    let quoted = |mark: &str, name: &str| format!("{mark}\"{name}\"");
    let mut notes = vec![quoted(NAME, &model.name)];
    notes.extend(model.behavior.text().and_then(|text| text.file.as_ref()).map(|file| quoted(FILE, file)));
    match &model.behavior {
        Behavior::File(_) => {}
        Behavior::Generic(_) => notes.push(GENERIC.to_owned()),
        Behavior::DataSheet(values) => {
            notes.push(FROM_VALUES.to_owned());
            notes.extend(notes_of_values(values));
        }
    }
    if !asked.is_empty() {
        notes.push(format!("{ASKED}{}", asked.join(" ")));
    }
    notes
}

/// One for each value, because the reader cuts long ones.
fn notes_of_values(values: &DataSheet) -> Vec<String> {
    let Ok(Value::Object(values)) = serde_json::to_value(values) else { return Vec::new() };
    let given = values.into_iter().filter(|(_, value)| !value.is_null());
    given.map(|(name, value)| format!("{name}{IS}{value}")).collect()
}

fn values_in_notes(notes: &[String]) -> Option<DataSheet> {
    let below = notes.iter().skip_while(|note| *note != FROM_VALUES).skip(1);
    let pairs = below.map_while(|note| note.split_once(IS));
    let values = pairs.map(|(name, value)| Some((name.to_owned(), serde_json::from_str(value).ok()?)));
    serde_json::from_value(Value::Object(values.collect::<Option<Map<_, _>>>()?)).ok()
}

/// The text that a model has with these values.
pub fn text_of(values: &DataSheet) -> ModelText {
    let lines = allsmith_model_maker::lines(values);
    // `.subckt led A K`
    let entry = lines.first().and_then(|head| head.split(' ').nth(1)).unwrap_or_default().to_owned();
    let pins = values.pins().iter().map(|pin| (*pin).to_owned()).collect();
    ModelText { file: None, entry, pins, values: BTreeMap::new(), lines }
}

/// Whether that is still the text of a model, whatever its part is called.
pub fn is_text_of(values: &DataSheet, text: &ModelText) -> bool {
    if values.check().is_err() || !text.values.is_empty() {
        return false;
    }
    let made = text_of(values);
    let named = |name: &str| if name == made.entry { text.entry.clone() } else { name.to_owned() };
    read_again(&made.entry, &made.lines).is_ok_and(|read| with_names(&read.lines, named) == text.lines)
}

/// A model as it was before it was written for KiCad.
pub struct Ours {
    pub name: String,
    pub file: Option<String>,
    pub is_generic: bool,
    pub model: Model,
    /// The numbers that it asks for.
    pub values: BTreeMap<String, Quantity>,
    /// The values that it was made from. Its text can have changed since then.
    pub data_sheet: Option<DataSheet>,
}

impl Ours {
    /// None when somebody else has written the file.
    pub fn read(model: &Model) -> Result<Option<Self>, String> {
        let behind = |mark: &str| model.notes.iter().find_map(|note| note.strip_prefix(mark));
        let quoted = |mark: &str| behind(mark)?.strip_prefix('"')?.strip_suffix('"').map(str::to_owned);
        let Some(name) = quoted(NAME).filter(|name| !name.trim().is_empty()) else { return Ok(None) };
        let asked: Vec<&str> = behind(ASKED).unwrap_or_default().split_whitespace().collect();
        let value = |name: &&str| {
            let value = model.presets.get(*name).and_then(|value| Quantity::try_from(number(value)?).ok());
            value.map(|value| ((*name).to_owned(), value))
        };
        Ok(Some(Self {
            name,
            file: quoted(FILE),
            is_generic: model.notes.iter().any(|note| note == GENERIC),
            values: asked.iter().filter_map(value).collect(),
            data_sheet: values_in_notes(&model.notes),
            model: without_presets(model, &asked)?,
        }))
    }
}

/// Whoever uses the model gives it these numbers again.
fn without_presets(model: &Model, names: &[&str]) -> Result<Model, String> {
    if names.is_empty() {
        return Ok(model.clone());
    }
    let is_one = |word: &str| word.split_once('=').is_some_and(|(name, _)| names.contains(&name));
    let mut lines = model.lines.clone();
    if let Some(head) = lines.first_mut() {
        *head = head.split(' ').filter(|word| !is_one(word)).collect::<Vec<_>>().join(" ");
    }
    let read = read_again(&model.name, &lines).map_err(|refused| reason(&refused))?;
    Ok(Model { notes: model.notes.clone(), ..read })
}

/// A part with the pins of a component, and in it the copies of a model. KiCad knows no copies, and no pin of a
/// component that is two of its model. These are the lines behind its name. Its pin `p1` is at the first of `numbers`,
/// and `changed` stands behind the name of the model.
pub fn joined(entry: &str, pins: &[String], copies: &[ModelCopy], numbers: &[&str], changed: &str) -> Vec<String> {
    let mut open = 0;
    let mut net = |number: Option<&String>| {
        let place = number.and_then(|number| numbers.iter().position(|known| known == number));
        place.map(|place| format!("p{}", place + 1)).unwrap_or_else(|| {
            open += 1;
            format!("open{open}")
        })
    };
    let outside: Vec<String> = (1..=numbers.len()).map(|place| format!("p{place}")).collect();
    let calls = (1..).zip(copies).map(|(index, copy)| {
        let nets: Vec<String> = pins.iter().map(|pin| net(copy.get(pin))).collect();
        format!("X{index} {} {entry}{changed}", nets.join(" "))
    });
    [outside.join(" ")].into_iter().chain(calls).collect()
}

/// The comments above such a part.
pub fn notes_of_joined() -> Vec<String> {
    vec![JOINED.to_owned()]
}

/// What is inside of such a part.
pub struct Joined<'f> {
    pub model: &'f Model,
    /// With the pins of the part in the place of those of a component.
    pub copies: Vec<ModelCopy>,
    /// Numbers that the model has instead of its own.
    pub changed: Vec<(String, String)>,
}

impl<'f> Joined<'f> {
    /// None when it is another part, or somebody has changed it into one.
    pub fn read(part: &Model, file: &'f ModelFile) -> Option<Self> {
        if !part.notes.iter().any(|note| note == JOINED) {
            return None;
        }
        let inside = part.lines.iter().skip(1).take_while(|line| !line.starts_with('.'));
        let calls: Vec<Call<'_>> = inside.map(|line| Call::read(line)).collect::<Option<_>>()?;
        let first = calls.first()?;
        let model = file.models.iter().find(|model| model.name.eq_ignore_ascii_case(first.entry))?;
        let is_copy = |call: &Call<'_>| {
            (call.entry, &call.changed) == (first.entry, &first.changed) && call.nets.len() == model.pins.len()
        };
        if !calls.iter().all(is_copy) {
            return None;
        }
        let copy = |call: &Call<'_>| {
            let places = model.pins.iter().zip(&call.nets).filter(|(_, net)| part.pins.iter().any(|pin| pin == *net));
            places.map(|(pin, net)| (pin.clone(), (*net).to_owned())).collect()
        };
        let changed = first.changed.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned()));
        Some(Self { model, copies: calls.iter().map(copy).collect(), changed: changed.collect() })
    }
}

/// `X1 p3 p2 p8 p4 p1 AMP gain=1000`
struct Call<'l> {
    nets: Vec<&'l str>,
    entry: &'l str,
    changed: Vec<(&'l str, &'l str)>,
}

impl<'l> Call<'l> {
    fn read(line: &'l str) -> Option<Self> {
        let mut words = line.split(' ');
        words.next().filter(|name| name.starts_with(['X', 'x']))?;
        let (changed, mut nets): (Vec<&str>, Vec<&str>) = words.partition(|word| word.contains('='));
        let entry = nets.pop()?;
        Some(Self { nets, entry, changed: changed.iter().filter_map(|pair| pair.split_once('=')).collect() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const AMPLIFIER: &str = "\
* allsmith: \"1/4\" amp\"
* From the file \"amp.lib\"
.subckt AMP in out gnd gain=10
E1 out gnd in gnd {gain}
.ends AMP
";

    fn file(text: &str) -> ModelFile {
        let file = allsmith_model_reader::read(text.as_bytes()).unwrap();
        assert_eq!(file.refused, []);
        file
    }

    fn part(name: &str, lines: &[String]) -> String {
        let [head, inside @ ..] = lines else { panic!("a part has pins") };
        format!("* {JOINED}\n.subckt {name} {head}\n{}\n.ends {name}\n", inside.join("\n"))
    }

    fn copy(pairs: &[(&str, &str)]) -> ModelCopy {
        pairs.iter().map(|(pin, at)| ((*pin).to_owned(), (*at).to_owned())).collect()
    }

    #[test]
    fn copies_of_a_model_come_back_from_the_part_around_them() {
        let pins = ["in", "out", "gnd"].map(str::to_owned);
        let copies = [
            copy(&[("in", "3"), ("out", "1"), ("gnd", "4")]),
            copy(&[("in", "5"), ("gnd", "4")]),
            copy(&[("in", "3")]),
        ];
        let lines = joined("AMP", &pins, &copies, &["1", "3", "4", "5"], " gain=20");
        assert_eq!(
            lines,
            ["p1 p2 p3 p4", "X1 p2 p1 p3 AMP gain=20", "X2 p4 open1 p3 AMP gain=20", "X3 p2 open2 open3 AMP gain=20"]
        );
        let file = file(&format!("{AMPLIFIER}\n{}", part("AMP_x3", &lines)));
        let [amplifier, around] = &file.models[..] else { panic!("two models") };
        let found = Joined::read(around, &file).unwrap();
        assert_eq!(found.model, amplifier);
        assert_eq!(found.changed, [("gain".to_owned(), "20".to_owned())]);
        let by_place = [
            copy(&[("in", "p2"), ("out", "p1"), ("gnd", "p3")]),
            copy(&[("in", "p4"), ("gnd", "p3")]),
            copy(&[("in", "p2")]),
        ];
        assert_eq!(found.copies, by_place);
        assert!(Joined::read(amplifier, &file).is_none());
    }

    #[test]
    fn a_part_that_somebody_has_changed_counts_as_it_is() {
        for inside in
            ["X1 p1 p2 0 AMP\nR1 p1 p2 1k", "X1 p1 p2 0 AMP\nX2 p1 p2 0 AMP gain=5", "X1 p1 p2 0 AMP\nX2 p1 p2 0 OTHER"]
        {
            let other = ".subckt OTHER in out gnd\nR1 in out 1k\nR2 out gnd 1k\n.ends OTHER\n";
            let lines = ["p1 p2".to_owned(), inside.to_owned()];
            let file = file(&format!("{AMPLIFIER}\n{other}\n{}", part("AMP_x2", &lines)));
            let around = file.models.iter().find(|model| model.name == "AMP_x2").unwrap();
            assert!(Joined::read(around, &file).is_none(), "{inside}");
        }
    }

    #[test]
    fn a_model_comes_back_with_its_name_its_file_and_what_it_asks_for() {
        let text = "\
* allsmith: \"Coil *\"
* Numbers that it asks for: value
.subckt COIL_2 1 2 k=2 value=0.001
L1 1 2 COIL {value*k}
.model COIL L
.ends COIL_2
";
        let ours = Ours::read(&file(text).models[0]).unwrap().unwrap();
        assert_eq!((ours.name.as_str(), ours.file, ours.is_generic), ("Coil *", None, false));
        assert_eq!(ours.model.needs, ["value"]);
        assert_eq!(ours.model.lines[0], ".subckt COIL_2 1 2 k=2");
        assert_eq!(ours.values, BTreeMap::from([("value".to_owned(), Quantity::try_from(1e-3).unwrap())]));

        let amplifier = Ours::read(&file(AMPLIFIER).models[0]).unwrap().unwrap();
        assert_eq!((amplifier.name.as_str(), amplifier.file.as_deref()), ("1/4\" amp", Some("amp.lib")));
        assert_eq!(amplifier.model.lines.len(), 3);
        assert!(Ours::read(&file(".subckt A a b\nR1 a b 1\n.ends").models[0]).unwrap().is_none());
    }
}
