//! T-KICAD-23 to T-KICAD-25: how the parts of a circuit behave, on the way to KiCad and back.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use allsmith_electronics_model::{
    Angle, Behavior, ComponentSimulation, DataSheet, MarkId, ModelCopy, ModelText, PageText, Point, Quantity,
    SavedSetup, SimulationModel, SimulationModelId, Symbol, SymbolId, TestSetupId, TextPlace, TextStyle, UnitPlace,
    testing::{
        Sample,
        simulating::{diode, double_op_amp, every_test_setup, model_from_file, models_from_values, transistor},
        two_pins,
    },
};
use allsmith_kicad_format::{KicadProject, SavedProject, testing::kicad};
use regex::Regex;
use serde_json::{Value, json};

use super::{
    alike::assert_alike,
    circuit_form,
    circuit_samples::component,
    circuits::assert_comes_back,
    support::{Documents, documents_of, file, losses, put_into, read_again, read_some},
};
use crate::schematics::export;

const FAST: &str = ".model FAST D(IS=2n N=1.5)";
const AMPLIFIER: &str = "\
.subckt AMP inp inn vcc vee out gain=100k rout=50
E1 mid vee inp inn {gain}
R1 mid out {rout}
R2 vcc vee 10k
.ends
";
/// With a number that it asks for.
const LOAD: &str = ".subckt LOAD a b\nR1 a b {size}\n.ends\n";
const GENERIC: &str = ".subckt BC847 C B E\nQ1 C B E NPN\n.model NPN NPN(BF=200)\n.ends\n";

type Pairs<'a> = &'a [(&'a str, &'a str)];

/// The first model of a text, as it gets into a project.
fn text(file: Option<&str>, text: &str, values: &[(&str, f64)]) -> ModelText {
    let read = allsmith_model_reader::read(text.as_bytes()).unwrap();
    assert_eq!(read.refused, []);
    let model = read.models.into_iter().next().expect("the text has a model");
    let values = values.iter().map(|(name, value)| ((*name).to_owned(), Quantity::try_from(*value).unwrap()));
    ModelText {
        file: file.map(str::to_owned),
        entry: model.name,
        pins: model.pins,
        values: values.collect(),
        lines: model.lines,
    }
}

fn model(name: &str, behavior: Behavior) -> Arc<SimulationModel> {
    Arc::new(SimulationModel { id: SimulationModelId::new(), name: name.into(), behavior })
}

fn fast() -> Arc<SimulationModel> {
    model("Fast diode", Behavior::File(text(Some("diodes.lib"), FAST, &[])))
}

fn amplifier() -> Arc<SimulationModel> {
    model("Amp 1/4", Behavior::File(text(Some("amp.lib"), AMPLIFIER, &[("gain", 1000.0)])))
}

/// With these symbols beside its own.
fn sample(symbols: impl IntoIterator<Item = Symbol>) -> Sample {
    let mut sample = Sample::new();
    sample.symbols.extend(symbols.into_iter().map(Arc::new));
    sample
}

/// Gives a component a model, and all of its units a place. A copy names pins of the model and those of the component.
fn give(sample: &mut Sample, reference: &str, model: &Arc<SimulationModel>, copies: &[Pairs<'_>]) {
    if sample.simulation_models.iter().all(|known| known.id != model.id) {
        sample.simulation_models.push(Arc::clone(model));
    }
    let copy =
        |pairs: &Pairs<'_>| pairs.iter().map(|(pin, number)| ((*pin).to_owned(), (*number).to_owned())).collect();
    let copies: Vec<ModelCopy> = copies.iter().map(copy).collect();
    let id = component(sample, reference).symbol;
    let units = sample.symbols.iter().find(|symbol| symbol.id == id).unwrap().units.len();
    let component = component(sample, reference);
    component.simulation = Some(ComponentSimulation::given(model.id, copies));
    let first = component.units[0];
    let place = |unit: usize| UnitPlace {
        unit: unit as u16 + 1,
        at: Point::nm(first.at.x, first.at.y - 25_400_000 * unit as i64),
        ..first
    };
    component.units = (0..units).map(place).collect();
}

/// The halves of a double one.
const HALVES: [Pairs<'static>; 2] = [
    &[("inp", "3"), ("inn", "2"), ("vcc", "8"), ("vee", "4"), ("out", "1")],
    &[("inp", "5"), ("inn", "6"), ("vcc", "8"), ("vee", "4"), ("out", "7")],
];

/// A component for each way to have a model.
fn every_way() -> Sample {
    let mut sample = sample([diode(), transistor(), double_op_amp()])
        .with("D", &["D1", "D2"])
        .with("BC847", &["Q1", "Q2"])
        .with("LM358", &["U1", "U2", "U3", "U4"])
        .with("R", &["R1", "R2", "J1"]);
    let (fast, amplifier) = (fast(), amplifier());
    let load = model("4k7", Behavior::File(text(None, LOAD, &[("size", 4700.0)])));
    let transistor = model("Any NPN", Behavior::Generic(text(None, GENERIC, &[])));
    give(&mut sample, "D1", &fast, &[&[("A", "2"), ("K", "1")]]);
    give(&mut sample, "D2", &fast, &[&[("A", "1"), ("K", "2")]]);
    give(&mut sample, "Q1", &transistor, &[&[("C", "2"), ("B", "1"), ("E", "3")]]);
    // The emitter leads nowhere.
    give(&mut sample, "Q2", &transistor, &[&[("C", "2"), ("B", "1")]]);
    give(&mut sample, "U1", &amplifier, &HALVES);
    give(&mut sample, "U2", &amplifier, &HALVES);
    give(&mut sample, "U3", &amplifier, &HALVES[..1]);
    // Two pins of the model at one of the component.
    give(&mut sample, "U4", &amplifier, &[&[("inp", "3"), ("inn", "1"), ("vcc", "8"), ("vee", "4"), ("out", "1")]]);
    give(&mut sample, "R1", &load, &[&[("a", "1"), ("b", "2")]]);
    component(&mut sample, "R2").value = "10k".into();
    component(&mut sample, "J1").simulation = Some(ComponentSimulation::LeftOut);
    sample
}

/// What a component says to KiCad's simulator.
fn said<'s>(saved: &'s SavedProject, reference: &str) -> Vec<(&'s str, &'s str)> {
    let fields = symbol(saved, reference).split("(property \"Sim.").skip(1).map(|rest| rest.split('"'));
    fields.map(|mut words| (words.next().unwrap(), words.nth(1).unwrap())).collect()
}

fn is_excluded(saved: &SavedProject, reference: &str) -> bool {
    let symbol = symbol(saved, reference);
    let is_excluded = symbol.contains("(exclude_from_sim yes)");
    assert!(is_excluded || symbol.contains("(exclude_from_sim no)"), "{symbol}");
    is_excluded
}

/// Its first unit on the first page.
fn symbol<'s>(saved: &'s SavedProject, reference: &str) -> &'s str {
    let mark = format!("(property \"Reference\" \"{reference}\"");
    let page = file(saved, "Sample.kicad_sch").unwrap();
    let mut symbols = page.split("(lib_id ").skip(1);
    symbols.find(|symbol| symbol.contains(&mark)).unwrap_or_else(|| panic!("there is no {reference}"))
}

fn models(saved: &SavedProject) -> Vec<&str> {
    let paths = saved.files.iter().map(|file| file.path.as_str());
    paths.filter(|path| path.ends_with(".lib")).collect()
}

fn form(documents: &Documents) -> Value {
    circuit_form::circuit(&documents.circuit(), &documents.footprints)
}

#[test]
fn t_kicad_23_models_and_their_pins_read_the_same_again() {
    let saved = assert_comes_back("models", &documents_of(&every_way(), None));
    assert_eq!(losses(&saved), []);
    let expected = ["4k7", "Amp_1_4", "Any_NPN", "Fast_diode"].map(|name| format!("Sample.models/{name}.lib"));
    assert_eq!(models(&saved), expected);
    let excluded = ["J1", "U1", "R2"].map(|reference| is_excluded(&saved, reference));
    assert_eq!(excluded, [true, false, false]);
}

#[test]
fn t_kicad_23_files_and_fields_are_those_that_kicad_understands() {
    let saved = documents_of(&every_way(), None).save();
    let fast = "\
* allsmith: \"Fast diode\"
* From the file \"diodes.lib\"
.subckt FAST A K
D1 A K FAST
.model FAST D(IS=2n N=1.5)
.ends FAST
";
    assert_eq!(file(&saved, "Sample.models/Fast_diode.lib"), Some(fast));
    let load = "\
* allsmith: \"4k7\"
* Numbers that it asks for: size
.subckt LOAD a b size=4700
R1 a b {size}
.ends LOAD
";
    assert_eq!(file(&saved, "Sample.models/4k7.lib"), Some(load));
    let amplifier = file(&saved, "Sample.models/Amp_1_4.lib").unwrap();
    let double = "
* Everything that one component has of this model.
.subckt AMP_x2 p1 p2 p3 p4 p5 p6 p7 p8
X1 p3 p2 p8 p4 p1 AMP gain=1000
X2 p5 p6 p8 p4 p7 AMP gain=1000
.ends AMP_x2
";
    assert_eq!(amplifier.matches(double).count(), 1, "both components have the same part:\n{amplifier}");
    assert_eq!(amplifier.matches("\n.subckt ").count(), 3, "{amplifier}");

    let of = |file: &str, name: &str, pins: &str| {
        let library = format!("Sample.models/{file}.lib");
        [("Device", "SUBCKT"), ("Library", &library), ("Name", name), ("Pins", pins)]
            .map(|(name, text)| (name.to_owned(), text.to_owned()))
    };
    let all = "1=p1 2=p2 3=p3 4=p4 5=p5 6=p6 7=p7 8=p8";
    let cases = [
        ("D1", of("Fast_diode", "FAST", "1=K 2=A")),
        ("D2", of("Fast_diode", "FAST", "1=A 2=K")),
        ("Q1", of("Any_NPN", "BC847", "1=B 2=C 3=E")),
        ("Q2", of("Any_NPN", "BC847", "1=B 2=C open1=E")),
        ("U1", of("Amp_1_4", "AMP_x2", all)),
        ("U2", of("Amp_1_4", "AMP_x2", all)),
        ("U4", of("Amp_1_4", "AMP_x1", "1=p1 3=p2 4=p3 8=p4")),
        ("R1", of("4k7", "LOAD", "1=a 2=b")),
    ];
    for (reference, expected) in cases {
        let said: Vec<_> =
            said(&saved, reference).iter().map(|(name, text)| (name.to_string(), text.to_string())).collect();
        assert_eq!(said, expected, "{reference}");
    }
    let half = said(&saved, "U3");
    assert_eq!(half[2..], [("Name", "AMP"), ("Pins", "1=out 2=inn 3=inp 4=vee 8=vcc"), ("Params", "gain=1000")]);
    assert_eq!((said(&saved, "R2"), said(&saved, "J1")), (vec![], vec![]));
}

/// KiCad gets the text that our own simulator would get, with the values above it.
#[test]
fn t_kicad_23_a_model_from_a_data_sheet_comes_back_with_its_values() {
    let mut sample = Sample::new();
    for (index, model) in models_from_values().into_iter().enumerate() {
        let (name, reference) = (model.name.clone(), format!("U{index}"));
        let pins: Vec<String> = model.pins().into_iter().map(str::to_owned).collect();
        let numbers: Vec<String> = (1..=pins.len()).map(|number| number.to_string()).collect();
        let base = transistor();
        let pin = |(place, number): (i64, &String)| {
            let at = Point::um(-5080, -2540 * place);
            allsmith_electronics_model::Pin { number: number.clone(), at, ..base.units[0].pins[0].clone() }
        };
        let mut unit = base.units[0].clone();
        unit.pins = (0..).zip(&numbers).map(pin).collect();
        sample.symbols.push(Arc::new(Symbol { id: SymbolId::new(), name: name.clone(), units: vec![unit], ..base }));
        sample = sample.with(&name, &[&reference]);
        let pairs: Vec<(&str, &str)> =
            pins.iter().map(String::as_str).zip(numbers.iter().map(String::as_str)).collect();
        give(&mut sample, &reference, &Arc::new(model), &[&pairs]);
    }
    assert_eq!(losses(&assert_comes_back("data sheets", &documents_of(&sample, None))), []);
}

/// KiCad simulates with the text, so whoever changes something in the file gets what the text says then.
#[test]
fn t_kicad_23_a_data_sheet_model_that_was_changed_in_its_file_is_a_text() {
    let [forward_voltage, forward_current] = [2.0, 0.02].map(|value| Quantity::try_from(value).unwrap());
    let red = model("Red", Behavior::DataSheet(DataSheet::Led { forward_voltage, forward_current }));
    let mut sample = sample([diode()]).with("D", &["D1"]);
    give(&mut sample, "D1", &red, &[&[("A", "2"), ("K", "1")]]);
    let saved = documents_of(&sample, None).save();
    let cases = [
        ("* forward_voltage = 2.0\n", "* forward_voltage = 3.0\n", 0),
        ("* forward_voltage = 2.0\n", "", 0),
        ("\n.ends", "\nR9 A K 1000000\n.ends", 1),
    ];
    for (from, to, more) in cases {
        let mut changed = saved.clone();
        let file = changed.files.iter_mut().find(|file| file.path == "Sample.models/Red.lib").unwrap();
        let text = String::from_utf8(file.bytes.clone()).unwrap();
        assert_eq!(text.matches(from).count(), 1, "{text}");
        file.bytes = text.replace(from, to).into_bytes();
        let again = read_again(&changed);
        assert_eq!(again.left_out, []);
        let [model] = &again.item.models[..] else { panic!("one model") };
        let Behavior::File(ModelText { file, lines, .. }) = &model.behavior else { panic!("{model:?}") };
        let wanted = text.lines().filter(|line| !line.starts_with('*')).count() + more;
        assert_eq!((model.name.as_str(), file, lines.len()), ("Red", &None, wanted));
    }
}

/// KiCad's simulator gets all files at once, and takes a part for another one of the same name.
#[test]
fn t_kicad_23_no_two_parts_have_the_same_name() {
    let nested = |size: &str| {
        format!(".subckt PART a b\nX1 a m HALF\nX2 m b HALF\n.ends\n.subckt half a b\nR1 a b {size}\n.ends\n")
    };
    let first = model("Part 1", Behavior::File(text(None, &nested("1k"), &[])));
    let second = model("Part/1", Behavior::File(text(None, &nested("2k"), &[])));
    let mut sample = Sample::new().with("R", &["R1", "R2"]);
    give(&mut sample, "R1", &first, &[&[("a", "1"), ("b", "2")]]);
    give(&mut sample, "R2", &second, &[&[("a", "1"), ("b", "2")]]);
    let saved = documents_of(&sample, None).save();
    assert_eq!(losses(&saved), []);
    assert_eq!(models(&saved), ["Sample.models/Part_1.lib", "Sample.models/Part_1_2.lib"]);
    let mut names: Vec<String> = Vec::new();
    for path in models(&saved) {
        let heads = file(&saved, path).unwrap().lines().filter_map(|line| line.strip_prefix(".subckt "));
        names.extend(heads.map(|head| head.split(' ').next().unwrap().to_lowercase()));
    }
    names.sort();
    assert_eq!(names, ["half", "half_2", "part", "part_2"]);

    let again = read_again(&saved);
    assert_eq!(again.left_out, []);
    let sizes = |name: &str| {
        let model = again.item.models.iter().find(|model| model.name == name).unwrap();
        let lines = &model.behavior.text().unwrap().lines;
        lines.iter().filter(|line| line.starts_with('R')).cloned().collect::<Vec<_>>()
    };
    assert_ne!(sizes("Part 1"), sizes("Part/1"));
}

#[test]
fn t_kicad_23_a_part_that_is_not_fitted_is_not_simulated_in_kicad_either() {
    let mut sample = sample([diode()]).with("D", &["D1"]).with("R", &["R1"]);
    give(&mut sample, "D1", &fast(), &[&[("A", "2"), ("K", "1")]]);
    component(&mut sample, "R1").value = "1k".into();
    for reference in ["D1", "R1"] {
        component(&mut sample, reference).fitted = false;
    }
    let saved = assert_comes_back("parts that are not fitted", &documents_of(&sample, None));
    assert_eq!(losses(&saved), []);
    assert!(is_excluded(&saved, "D1") && is_excluded(&saved, "R1"));
    assert_eq!(said(&saved, "D1").len(), 4, "it is there for when the part is fitted");
}

/// KiCad goes by the reference and misreads some values. That matters to nobody who does not simulate.
#[test]
fn t_kicad_23_a_size_is_said_where_kicad_would_not_find_it() {
    let cases = [
        ("R", "R1", "4k7", None),
        ("R", "R2", "4k02", Some(("R", "r=4020"))),
        ("R", "R3", "10 Ohm", Some(("R", "r=10"))),
        ("R", "X4", "1k", Some(("R", "r=1000"))),
        ("C", "C1", "100nF", None),
        ("C", "C2", "1F", Some(("C", "c=1"))),
        ("C", "C3", "10uF/25V", Some(("C", "c=1e-5"))),
        ("C", "C4", "10", None),
        ("R", "R5", "see text", None),
    ];
    let mut sample = Sample::new();
    for (symbol, reference, value, _) in cases {
        sample = sample.with(symbol, &[reference]);
        component(&mut sample, reference).value = value.into();
    }
    let saved = assert_comes_back("values", &documents_of(&sample, None));
    assert_eq!((losses(&saved), models(&saved)), (vec![], vec![]));
    assert!(cases.iter().all(|(_, reference, ..)| said(&saved, reference).is_empty()));
    sample.circuit.test_setups = vec![setup("Own", &[], &json!({ "type": "at_rest" }))];
    let saved = assert_comes_back("values of a simulation", &documents_of(&sample, None));
    for (_, reference, value, expected) in cases {
        let expected = expected.map(|(device, params)| vec![("Device", device), ("Params", params)]);
        assert_eq!(said(&saved, reference), expected.unwrap_or_default(), "{value}");
    }
}

#[test]
fn t_kicad_23_what_kicad_knew_about_a_part_stays_until_it_has_a_model() {
    let known = [
        ("Sim.Device", "SUBCKT"),
        ("Sim.Library", "${KICAD10_SYMBOL_DIR}/Simulation_SPICE.sp"),
        ("Sim.Name", "kicad_builtin_opamp"),
    ];
    let known: BTreeMap<_, _> = known.map(|(name, text)| (name.to_owned(), text.to_owned())).into();
    let mut sample = sample([diode()]).with("D", &["D1", "D2"]);
    component(&mut sample, "D1").fields = known.clone();
    component(&mut sample, "D2").fields = known.clone();
    give(&mut sample, "D2", &fast(), &[&[("A", "2"), ("K", "1")]]);
    let saved = documents_of(&sample, None).save();
    assert_eq!(losses(&saved), []);
    // As a name between braces, KiCad would look for a file that is called like that.
    assert_eq!(said(&saved, "D1")[1], ("Library", "${KICAD10_SYMBOL_DIR}/Simulation_SPICE.sp"));
    assert_eq!(said(&saved, "D2")[1], ("Library", "Sample.models/Fast_diode.lib"));
    let circuit = read_again(&saved).item.circuit.unwrap();
    let fields = |reference: &str| &circuit.by_reference(reference).unwrap().fields;
    assert_eq!((fields("D1"), fields("D2")), (&known, &BTreeMap::new()));
}

#[test]
fn t_kicad_23_a_model_that_cannot_be_used_costs_only_the_model() {
    let broken = Arc::new(model_from_file("BROKEN", &["A", "K"], &[".subckt BROKEN A K", ".control", ".ends BROKEN"]));
    let other = Arc::new(model_from_file("OTHER", &["A", "C"], &[".subckt OTHER A K", "R1 A K 1k", ".ends OTHER"]));
    let asking = model("ASKING", Behavior::File(text(None, LOAD, &[])));
    let pins: Pairs<'_> = &[("A", "2"), ("K", "1")];
    let mut sample = sample([diode()]).with("D", &["D1", "D2", "D3", "D4", "D5"]);
    give(&mut sample, "D1", &broken, &[pins]);
    give(&mut sample, "D2", &other, &[&[("A", "2")]]);
    give(&mut sample, "D3", &asking, &[&[("a", "2"), ("b", "1")]]);
    give(&mut sample, "D4", &fast(), &[&[("A", "2"), ("GATE", "1")]]);
    give(&mut sample, "D5", &broken, &[pins]);
    let saved = documents_of(&sample, None).save();
    let mut losses = losses(&saved);
    losses.sort();
    let [asking, broken, gate, other] = losses[..] else { panic!("{losses:?}") };
    assert_eq!(asking, ("simulation models: ASKING: nobody says what `size` is", 1));
    assert!(broken.0.starts_with("simulation models: BROKEN: ") && broken.1 == 2, "{broken:?}");
    assert_eq!(gate, ("simulation models: Fast diode: it has no pin `GATE`", 1));
    assert_eq!(other, ("simulation models: OTHER: its pins are A, K, and not A, C", 1));
    assert_eq!(models(&saved), ["Sample.models/Fast_diode.lib"], "it is there, but nobody has it");
    for reference in ["D1", "D2", "D3", "D4", "D5"] {
        assert_eq!((said(&saved, reference), is_excluded(&saved, reference)), (vec![], false), "{reference}");
    }
}

/// KiCad's own simulator would take it for the new part as well.
#[test]
fn t_kicad_25_a_model_of_another_value_goes_along_and_its_component_is_named() {
    let mut sample = sample([diode()]).with("D", &["D1", "D2", "D3"]);
    let fast = fast();
    for (reference, value, older) in [("D1", "SS34", Some("1N4148")), ("D2", "SS34", None), ("D3", "", Some("BAS16"))] {
        give(&mut sample, reference, &fast, &[&[("A", "2"), ("K", "1")]]);
        let component = component(&mut sample, reference);
        component.value = value.into();
        let Some(ComponentSimulation::Model { for_value, .. }) = &mut component.simulation else { unreachable!() };
        *for_value = older.map(str::to_owned);
    }
    let saved = documents_of(&sample, None).save();
    let mut losses = losses(&saved);
    losses.sort();
    let expected = [
        ("simulation models: Fast diode: it was chosen for 1N4148, but D1 has the value SS34", 1),
        ("simulation models: Fast diode: it was chosen for BAS16, but D3 has no value any more", 1),
    ];
    assert_eq!(losses, expected);
    let circuit = read_again(&saved).item.circuit.unwrap();
    for reference in ["D1", "D2", "D3"] {
        assert_eq!(said(&saved, reference).len(), 4, "{reference}");
        let component = circuit.by_reference(reference).unwrap();
        assert!(component.simulation_model().is_some() && component.value_of_model().is_none(), "{reference}");
    }
}

fn page_text(text: &str, line: i64) -> Arc<PageText> {
    let place = TextPlace { at: Point::um(0, -5080 * line), angle: Angle::ZERO, style: TextStyle::PAGE, hidden: false };
    Arc::new(PageText { id: MarkId::new(), text: text.into(), place })
}

/// Each between a net of its own and `GND`, with a resistor beside it.
fn with_sources(sources: &[(&str, Value)]) -> Sample {
    let mut sample = sample([two_pins("Source", "V")]);
    for (index, (reference, _)) in sources.iter().enumerate() {
        let resistor = format!("R{index}");
        sample = sample.with("Source", &[reference]).with("R", &[&resistor]);
        sample = sample.connect(reference, &[(reference, "1"), (&resistor, "1")]);
        sample = sample.connect("GND", &[(reference, "2"), (&resistor, "2")]);
        component(&mut sample, reference).simulation = Some(ComponentSimulation::LeftOut);
        component(&mut sample, &resistor).value = "1k".into();
    }
    sample
}

fn setup(name: &str, sources: &[(&str, Value)], calculation: &Value) -> Arc<SavedSetup> {
    let source = |(reference, gives): &(&str, Value)| {
        // A current that comes out of the second pin.
        let [plus, minus] = if gives.get("current").is_some() { ["2", "1"] } else { ["1", "2"] };
        let pin = |number: &str| json!({ "pin": format!("{reference}.{number}") });
        json!({ "name": reference, "plus": pin(plus), "minus": pin(minus), "gives": gives })
    };
    let sources: Vec<Value> = sources.iter().map(source).collect();
    let setup = serde_json::from_value(json!({ "sources": sources, "calculation": calculation })).unwrap();
    Arc::new(SavedSetup { id: TestSetupId::new(), name: name.into(), setup, shown: Vec::new() })
}

fn setups(documents: &Documents) -> Vec<(String, Value)> {
    let circuit = documents.circuit();
    let setups = circuit.circuit.test_setups.iter();
    setups.map(|saved| (saved.name.clone(), json!(saved.setup))).collect()
}

/// They are components in KiCad, and in the test setups here.
#[test]
fn t_kicad_23_sources_that_are_drawn_give_the_same_again() {
    let pulses = json!({ "type": "pulses", "high": 5, "rise": 1e-6, "fall": 2e-6, "width": 4e-4, "period": 1e-3 });
    let step = json!({ "type": "pulses", "low": -1, "high": 5, "delay": 1e-3, "rise": 1e-6 });
    // In the order in which they come back, whatever their places in the file are.
    let sources = [
        ("I5", json!({ "current": { "type": "constant", "value": 1e-3 } })),
        ("V1", json!({ "voltage": { "type": "sine", "amplitude": 1, "frequency": 1000 } })),
        ("V2", json!({ "voltage": pulses })),
        ("V3", json!({ "voltage": step })),
        ("V10", json!({ "voltage": { "type": "points", "points": [[0, 0], [1e-3, 5]] } })),
    ];
    let mut sample = with_sources(&sources);
    sample.circuit.test_setups = vec![
        setup("KiCad", &sources, &json!({ "type": "over_time", "duration": 0.01 })),
        setup(
            "KiCad 2",
            &sources,
            &json!({ "type": "over_frequency", "from": 1, "to": 1e5, "points_per_decade": 10, "input": "V1" }),
        ),
    ];
    // KiCad has the calculations in texts, which stay on the page.
    sample.page().texts = vec![page_text(".tran 20u 10m", 0), page_text(".ac dec 10 1 100k", 1)];
    let documents = documents_of(&sample, None);
    let saved = assert_comes_back("sources", &documents);
    assert_eq!(losses(&saved), [("test setups", 2)]);
    assert_eq!(setups(&Documents::from(read_again(&saved).item)), setups(&documents));
    let device = |device: &'static str, kind: &'static str, params: &'static str| {
        vec![("Device", device), ("Type", kind), ("Pins", "1=+ 2=-"), ("Params", params)]
    };
    assert_eq!(said(&saved, "V1"), device("V", "SIN", "dc=0 ampl=1 f=1000 ac=1"));
    assert_eq!(said(&saved, "V2"), device("V", "PULSE", "y1=0 y2=5 td=0 tr=1e-6 tf=2e-6 tw=4e-4 per=0.001"));
    assert_eq!(said(&saved, "I5"), device("I", "DC", "dc=0.001"));
    assert!(sources.iter().all(|(reference, _)| !is_excluded(&saved, reference)));
}

#[test]
fn t_kicad_23_other_sources_of_a_test_setup_stay_out_of_kicad() {
    let constant = || json!({ "voltage": { "type": "constant", "value": 5 } });
    let sources = [("V1", constant()), ("V2", constant())];
    let mut sample = with_sources(&sources);
    let at_rest = json!({ "type": "at_rest" });
    let mut own = Arc::unwrap_or_clone(setup("Own", &sources[..1], &at_rest));
    // It is called like a component, but it is somewhere else.
    own.setup.sources[0].plus = serde_json::from_value(json!({ "pin": "R1.1" })).unwrap();
    let mut second = Arc::unwrap_or_clone(setup("Second", &sources[1..], &at_rest));
    second.setup.sources[0].inner_resistance = Some(Quantity::try_from(0.5).unwrap());
    sample.circuit.test_setups = vec![Arc::new(own), Arc::new(second)];
    let saved = documents_of(&sample, None).save();
    assert_eq!(losses(&saved), [("inner resistances of sources", 1), ("test setups", 2)]);
    assert_eq!((said(&saved, "V1"), is_excluded(&saved, "V1")), (vec![], true));
    assert_eq!((said(&saved, "V2").len(), is_excluded(&saved, "V2")), (4, false));
}

#[test]
fn t_kicad_24_test_setups_are_listed() {
    let mut sample = Sample::new().with("R", &["R1"]);
    sample.circuit.test_setups = every_test_setup().into_iter().map(Arc::new).collect();
    let saved = documents_of(&sample, None).save();
    assert_eq!(losses(&saved), [("test setups", 6)]);
    assert_eq!(setups(&Documents::from(read_again(&saved).item)), []);
}

fn projects(folder: &Path) -> Vec<PathBuf> {
    let paths = fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    let (folders, files): (Vec<_>, Vec<_>) = paths.partition(|path| path.is_dir());
    let is_project = |path: &PathBuf| {
        path.extension().is_some_and(|ending| ending == "kicad_pro") && path.with_extension("kicad_sch").is_file()
    };
    files.into_iter().filter(is_project).chain(folders.iter().flat_map(|folder| projects(folder))).collect()
}

/// How the parts behave, without the numbers behind the names of parts that would be called alike in KiCad.
fn behavior(documents: &Documents) -> Value {
    let form = form(documents);
    let of = |component: &Value| {
        ["reference", "value", "fitted", "fields", "simulation"].map(|key| component[key].clone()).to_vec()
    };
    let components: Vec<_> = form["components"].as_array().unwrap().iter().map(of).collect();
    let text = json!({ "components": components, "setups": setups(documents) }).to_string();
    serde_json::from_str(&Regex::new(r"_[0-9]+\b").unwrap().replace_all(&text, "")).unwrap()
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_23_kicads_own_demos_behave_the_same_again() {
    let (mut models, mut count) = (0, 0);
    for path in projects(&kicad().join("share/kicad/demos/simulation")) {
        let what = path.file_stem().unwrap().to_string_lossy();
        // What only KiCad's simulator knows, such as the calculation of one of its tabs, has no place in a schematic.
        let project = read_some(&path, |file| !file.ends_with(".wbk"));
        let documents = Documents::from(KicadProject { board: None, ..project });
        let saved = documents.save();
        let lost: Vec<_> = losses(&saved).into_iter().filter(|(what, _)| what.contains("simulat")).collect();
        assert_eq!(lost, [], "{what}");
        assert_alike(&what, &behavior(&documents), &behavior(&Documents::from(read_again(&saved).item)));
        (models, count) = (models + documents.circuit().simulation_models.len(), count + 1);
    }
    assert!(count >= 11 && models >= 20, "only {count} projects with {models} models");
}

/// The line of every part in what KiCad gives to its own simulator. A net that has one pin gets its name from it.
#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_23_kicad_finds_every_model_and_every_pin() {
    let sine = json!({ "voltage": { "type": "sine", "amplitude": 1, "frequency": 1000 } });
    let points = json!({ "voltage": { "type": "points", "points": [[0, 0], [1e-3, 5]] } });
    let step = json!({ "voltage": { "type": "pulses", "high": 5, "rise": 1e-9, "fall": 1e-9 } });
    let current = json!({ "current": { "type": "constant", "value": 1e-3 } });
    let sources = [("V1", sine), ("V2", points), ("V3", step), ("I4", current)];
    let mut sample = with_sources(&sources);
    sample.circuit.test_setups = vec![setup("KiCad", &sources, &json!({ "type": "at_rest" }))];
    sample.symbols.extend([diode(), transistor(), double_op_amp()].map(Arc::new));
    let mut sample = sample
        .with("D", &["D1"])
        .with("BC847", &["Q1"])
        .with("LM358", &["U1", "U2"])
        .with("R", &["R7", "R8", "J1", "R9"])
        .with("C", &["C1"])
        .connect("A", &[("D1", "2"), ("Q1", "1"), ("R7", "1"), ("R8", "1"), ("C1", "1"), ("J1", "1"), ("R9", "1")])
        .connect("GND", &[("D1", "1"), ("R7", "2"), ("R8", "2"), ("C1", "2"), ("J1", "2"), ("R9", "2")])
        .connect("OUT", &[("Q1", "2"), ("U1", "1"), ("U1", "2"), ("U2", "1")]);
    let load = model("Load", Behavior::File(text(None, LOAD, &[("size", 4700.0)])));
    let transistor = model("Any NPN", Behavior::Generic(text(None, GENERIC, &[])));
    let amplifier = amplifier();
    give(&mut sample, "D1", &fast(), &[&[("A", "2"), ("K", "1")]]);
    give(&mut sample, "Q1", &transistor, &[&[("C", "2"), ("B", "1")]]);
    give(&mut sample, "U1", &amplifier, &HALVES);
    give(&mut sample, "U2", &amplifier, &HALVES[..1]);
    give(&mut sample, "R7", &load, &[&[("a", "1"), ("b", "2")]]);
    component(&mut sample, "R8").value = "4k02".into();
    component(&mut sample, "C1").value = "1F".into();
    component(&mut sample, "J1").simulation = Some(ComponentSimulation::LeftOut);
    component(&mut sample, "R9").value = "1k".into();
    component(&mut sample, "R9").fitted = false;

    let folder = tempfile::tempdir().unwrap();
    put_into(folder.path(), &documents_of(&sample, None).save());
    let circuit = export::circuit(&folder.path().join("Sample.kicad_sch"));
    let words = |line: &str| line.split_whitespace().collect::<Vec<_>>().join(" ");
    let mut lines: Vec<String> = circuit.lines().filter(|line| !line.starts_with('.')).map(words).collect();
    lines.retain(|line| !line.is_empty());
    lines.sort();
    let expected = [
        "C1 A GND 1",
        "I4 I4 GND DC 0.001",
        "R0 V1 GND 1k",
        "R1 V2 GND 1k",
        "R2 V3 GND 1k",
        "R3 I4 GND 1k",
        "R8 A GND 4020",
        "V1 V1 GND DC 0 SIN( 0 1 1000 )",
        "V2 V2 GND PWL( 0 0 0.001 5 )",
        "V3 V3 GND PULSE( 0 5 0 1n 1n 1G 0 1 )",
        "XD1 A GND FAST",
        "XQ1 OUT A NC-Q1-0 BC847",
        "XR7 A GND LOAD",
    ];
    let (amplifiers, others): (Vec<_>, Vec<_>) = lines.into_iter().partition(|line| line.starts_with("XU"));
    assert_eq!(others, expected, "\n{circuit}");
    let [double, single] = &amplifiers[..] else { panic!("{amplifiers:?}") };
    let of = |line: &String| line.split(' ').map(str::to_owned).collect::<Vec<_>>();
    let (double, single) = (of(double), of(single));
    assert_eq!((double.len(), &*double[1], &*double[2], &*double[9]), (10, "OUT", "OUT", "AMP_x2"), "{double:?}");
    // In the order of the model: inp inn vcc vee out.
    assert_eq!((single.len(), &single[5..]), (8, &["OUT", "AMP", "gain=1000"].map(str::to_owned)[..]), "{single:?}");
}
