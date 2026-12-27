//! How schematics say what happens in a simulation: models at symbols, sources that are drawn, and commands in texts.

use allsmith_electronics_model::{
    Circuit, Component, ComponentSimulation, ModelCopy, ModelOrigin, SavedSetup, ShownCurve, SimulationModel, TestSetup,
};
use allsmith_kicad_format::{KicadProject, ModelPlace, Reading};
use serde_json::{Value, json};

use super::support::{Files, PROJECT, Sheet, files, read_with, sheet, summary};

const MODELS: &str = "\
* Samples of our own
.model FAST D(IS=2n N=1.5)
.subckt AMP inp inn out
R1 inp inn 1Meg
E1 out 0 inp inn 100k
.ends
";

fn models(place: ModelPlace<'_>) -> Result<Vec<u8>, String> {
    match place {
        ModelPlace::Project("parts.lib") | ModelPlace::KicadSymbols("Parts.sp") => Ok(MODELS.into()),
        _ => Err("there is no such file".to_owned()),
    }
}

type Fields<'a> = &'a [(&'a str, &'a str)];

/// Hidden ones.
fn marks(fields: Fields<'_>) -> String {
    let field = |(name, text): &(&str, &str)| format!("(property \"{name}\" \"{text}\" (at 0 0 0) (hide yes))");
    fields.iter().map(field).collect()
}

fn open(files: &Files) -> Reading<KicadProject> {
    read_with(files, &models).unwrap()
}

/// A project of which nothing is lost.
fn whole(sheets: impl IntoIterator<Item = Sheet>) -> KicadProject {
    let Reading { item, left_out } = open(&files(sheets));
    assert_eq!(left_out, []);
    item
}

fn circuit(project: &KicadProject) -> &Circuit {
    project.circuit.as_ref().unwrap()
}

fn component<'p>(project: &'p KicadProject, reference: &str) -> &'p Component {
    let mut components = circuit(project).components.iter();
    components.find(|component| component.reference == reference).unwrap_or_else(|| panic!("no {reference}"))
}

/// The model of a component, and which pins it has there.
fn model<'p>(project: &'p KicadProject, reference: &str) -> (&'p SimulationModel, &'p [ModelCopy]) {
    let Some(ComponentSimulation::Model { model, copies, .. }) = &component(project, reference).simulation else {
        panic!("{reference} has no model");
    };
    (project.models.iter().find(|known| known.id == *model).unwrap(), copies)
}

fn copy(pairs: Fields<'_>) -> ModelCopy {
    pairs.iter().map(|(pin, number)| ((*pin).to_owned(), (*number).to_owned())).collect()
}

fn names_of_fields(component: &Component) -> Vec<&str> {
    component.fields.keys().map(String::as_str).collect()
}

/// A part with two pins between these nets. The number says where it stands.
fn between(sheet: Sheet, number: i32, reference: &str, [first, second]: [&str; 2], marks: &str) -> Sheet {
    let x = 20 * number;
    let end = |sheet: Sheet, net: &str, x: i32| match net {
        "" => sheet,
        "GND" => sheet.supply("GND", "GND", (x, 20)),
        _ => sheet.label(net, (x, 20)),
    };
    let symbol = if reference.starts_with('C') { "C" } else { "R" };
    end(end(sheet.marked(symbol, reference, (x, 20), marks), first, x - 2), second, x + 2)
}

/// `V1` at `in`, and behind `R1` the net `out` with `C1`.
fn filter(source: &str) -> Sheet {
    let sheet = between(sheet(PROJECT), 1, "V1", ["in", "GND"], source);
    let sheet = between(sheet, 2, "R1", ["in", "out"], &marks(&[("Value", "1k")]));
    between(sheet, 3, "C1", ["out", "GND"], &marks(&[("Value", "100n")]))
}

fn sine() -> String {
    marks(&[("Sim.Device", "V"), ("Sim.Type", "SIN"), ("Sim.Params", "dc=0 ampl=1 f=1k ac=1"), ("Sim.Pins", "1=+ 2=-")])
}

fn words(text: &str) -> String {
    format!("(text \"{text}\" (at 25.4 50.8 0) (uuid \"{{id}}\"))")
}

/// What is lost of a project with this sheet alone, and how often.
fn lost(sheet: Sheet) -> Vec<(String, u32)> {
    let left_out = open(&files([sheet])).left_out;
    left_out.into_iter().map(|loss| (loss.what, loss.count)).collect()
}

fn setups(project: &KicadProject) -> Vec<(&str, &TestSetup)> {
    let setups = circuit(project).test_setups.iter();
    setups.map(|saved| (saved.name.as_str(), &saved.setup)).collect()
}

/// What a source gives between its pins 1 and 2.
fn source(name: &str, gives: &Value) -> Value {
    let pin = |number: u8| json!({ "pin": format!("{name}.{number}") });
    json!({ "name": name, "plus": pin(1), "minus": pin(2), "gives": gives })
}

fn v1(signal: &Value) -> Value {
    source("V1", &json!({ "voltage": signal }))
}

fn sine_of_v1() -> Value {
    v1(&json!({ "type": "sine", "amplitude": 1.0, "frequency": 1000.0 }))
}

fn setup(value: Value) -> TestSetup {
    serde_json::from_value(value).unwrap()
}

#[test]
fn t_kicad_21_components_come_with_their_models() {
    let library = marks(&[
        ("Sim.Library", "parts.lib"),
        ("Sim.Name", "FAST"),
        ("Sim.Pins", "1=K 2=A"),
        ("Tolerance", "1%"),
        ("Value", "1N4148"),
    ]);
    let generic = marks(&[("Sim.Device", "D"), ("Sim.Pins", "1=K 2=A")]);
    let of_kicad = marks(&[("Sim.Library", "${KICAD10_SYMBOL_DIR}/Parts.sp"), ("Sim.Name", "FAST")]);
    let sheet = sheet(PROJECT)
        .marked("R", "D1", (20, 20), &library)
        .marked("R", "D2", (40, 20), &library)
        .marked("R", "D3", (60, 20), &generic)
        .marked("R", "D4", (80, 20), &generic)
        .marked("R", "D5", (100, 20), &(of_kicad + &marks(&[("Sim.Pins", "1=K 2=A")])));
    let project = whole([sheet]);
    let (fast, copies) = model(&project, "D1");
    let text = fast.behavior.text().unwrap();
    assert_eq!(
        (fast.name.as_str(), fast.behavior.origin(), text.file.as_deref()),
        ("FAST", ModelOrigin::File, Some("parts.lib"))
    );
    assert_eq!(copies, [copy(&[("K", "1"), ("A", "2")])]);
    let d1 = component(&project, "D1");
    assert_eq!((d1.value.as_str(), names_of_fields(d1)), ("1N4148", vec!["Tolerance"]), "nothing else says it twice");
    assert_eq!(model(&project, "D2").0.id, fast.id);
    let (diode, _) = model(&project, "D3");
    assert_eq!((diode.name.as_str(), diode.behavior.origin()), ("diode", ModelOrigin::Generic));
    assert_eq!(model(&project, "D4").0.id, diode.id);
    let (of_kicad, _) = model(&project, "D5");
    assert_eq!(of_kicad.behavior.origin(), ModelOrigin::Generic);
    assert_eq!(project.models.len(), 3);
}

/// KiCad lets each unit say it about its own pins.
#[test]
fn t_kicad_21_units_say_together_which_pins_the_model_has() {
    let unit = |pins: &str| marks(&[("Sim.Library", "parts.lib"), ("Sim.Name", "AMP"), ("Sim.Pins", pins)]);
    let sheet = sheet(PROJECT).marked("Dual", "U1A", (20, 20), &unit("1=inp 2=inn")).marked(
        "Dual",
        "U1B",
        (40, 20),
        &unit("1=out 3=out"),
    );
    let project = whole([sheet]);
    assert_eq!(model(&project, "U1").1, [copy(&[("inp", "1"), ("inn", "2"), ("out", "3")])]);
}

/// Of a symbol with one unit, KiCad takes the field as it is.
#[test]
fn t_kicad_21_one_pin_of_a_symbol_can_be_two_of_the_model() {
    let follower = marks(&[("Sim.Library", "parts.lib"), ("Sim.Name", "AMP"), ("Sim.Pins", "1=inp 2=inn 2=out")]);
    let project = whole([sheet(PROJECT).marked("R", "U1", (20, 20), &follower)]);
    assert_eq!(model(&project, "U1").1, [copy(&[("inp", "1"), ("inn", "2"), ("out", "2")])]);
}

#[test]
fn t_kicad_21_a_value_needs_no_model() {
    let resistor = |fields: Fields<'_>| {
        let project = whole([sheet(PROJECT).marked("R", "R1", (20, 20), &marks(fields))]);
        let component = component(&project, "R1");
        assert_eq!((&component.simulation, project.models.len()), (&None, 0), "{fields:?}");
        names_of_fields(component).into_iter().map(str::to_owned).collect::<Vec<_>>()
    };
    assert_eq!(resistor(&[("Value", "4k7")]), [""; 0]);
    let same = [("Value", "4k7"), ("Sim.Device", "R"), ("Sim.Params", "r=4.7k"), ("Sim.Pins", "1=+ 2=-")];
    assert_eq!(resistor(&same), [""; 0], "it says the same");
    let without = [("Value", "R_Potentiometer"), ("Sim.Device", "R"), ("Sim.Type", "POT")];
    assert_eq!(resistor(&without), ["Sim.Device", "Sim.Type"], "nobody has said a number yet");
}

#[test]
fn t_kicad_21_what_is_excluded_is_left_out_on_purpose() {
    let diode = marks(&[("Sim.Device", "D"), ("Sim.Pins", "1=K 2=A")]);
    let cases = [
        "(exclude_from_sim yes)".to_owned(),
        marks(&[("Sim.Enable", "0")]),
        marks(&[("Spice_Netlist_Enabled", "N")]),
        marks(&[("Spice_Netlist_Enabled", "no")]),
    ];
    for mark in cases {
        let project = whole([sheet(PROJECT).marked("R", "D1", (20, 20), &format!("{mark} {diode}"))]);
        let component = component(&project, "D1");
        assert_eq!((&component.simulation, project.models.len()), (&Some(ComponentSimulation::LeftOut), 0), "{mark}");
        assert_eq!(names_of_fields(component), ["Sim.Device", "Sim.Pins"], "{mark}");
    }
    for mark in
        ["(exclude_from_sim no)".to_owned(), marks(&[("Sim.Enable", "1")]), marks(&[("Spice_Netlist_Enabled", "Y")])]
    {
        let project = whole([sheet(PROJECT).marked("R", "D1", (20, 20), &format!("{mark} {diode}"))]);
        assert_eq!(model(&project, "D1").0.name, "diode", "{mark}");
    }

    // Parts that are not fitted are excluded when we save a project.
    let unfitted = |fields: Fields<'_>| {
        let marks = format!("(exclude_from_sim yes) (dnp yes) {}", marks(fields));
        whole([sheet(PROJECT).marked("R", "D1", (20, 20), &marks)])
    };
    let project = unfitted(&[("Sim.Device", "D"), ("Sim.Pins", "1=K 2=A")]);
    assert_eq!((model(&project, "D1").0.name.as_str(), component(&project, "D1").fitted), ("diode", false));
    for fields in [&[("Value", "1N4148")][..], &[("Sim.Device", "D"), ("Sim.Library", "lost.lib"), ("Sim.Name", "X")]] {
        assert_eq!(component(&unfitted(fields), "D1").simulation, None, "{fields:?}");
    }

    let units = sheet(PROJECT).part("Dual", "U1A", (20, 20)).marked("Dual", "U1B", (40, 20), "(exclude_from_sim yes)");
    assert_eq!(component(&whole([units]), "U1").simulation, Some(ComponentSimulation::LeftOut));

    let below = sheet("sub").marked("R", "D1", (20, 20), &diode).item(&words(".tran 1u 10m"));
    let above = sheet(PROJECT).within("Sub", "sub", (20, 20), &[]);
    let project = whole([above.clone(), below.clone()]);
    assert_eq!((model(&project, "D1").0.name.as_str(), setups(&project).len()), ("diode", 1));
    let mut files = files([above, below]);
    let first = files.get_mut(&format!("{PROJECT}.kicad_sch")).unwrap();
    *first = first.replace("(sheet (at", "(sheet (exclude_from_sim yes) (at");
    let project = open(&files).item;
    assert_eq!(component(&project, "D1").simulation, Some(ComponentSimulation::LeftOut), "the sheet is excluded");
    assert_eq!(setups(&project), []);
}

#[test]
fn t_kicad_21_a_model_that_cannot_be_used_is_listed() {
    let cases = [
        (vec![("Sim.Library", "lost.lib"), ("Sim.Name", "X")], "lost.lib: there is no such file"),
        (vec![("Sim.Library", "parts.lib"), ("Sim.Name", "SLOW")], "parts.lib has no model SLOW"),
        (vec![("Sim.Device", "IBIS"), ("Sim.Library", "a.ibs")], "IBIS models are not supported"),
        (
            vec![("Sim.Library", "${MODELS}/a.lib"), ("Sim.Name", "X")],
            "a.lib: it is not known which folder `MODELS` is",
        ),
    ];
    for (fields, reason) in cases {
        let sheet =
            sheet(PROJECT).marked("R", "D1", (20, 20), &marks(&fields)).marked("R", "D2", (40, 20), &marks(&fields));
        assert_eq!(lost(sheet.clone()), [(format!("simulation models: {reason}"), 2)], "{fields:?}");
        let project = open(&files([sheet])).item;
        let component = component(&project, "D1");
        let names: Vec<&str> = fields.iter().map(|(name, _)| *name).collect();
        assert_eq!((&component.simulation, names_of_fields(component)), (&None, names), "nothing else is lost");
    }
}

#[test]
fn t_kicad_21_a_drawn_source_becomes_one_of_a_test_setup() {
    let voltage = |fields: Fields<'_>| {
        let project = whole([filter(&marks(fields))]);
        let component = component(&project, "V1");
        assert_eq!(component.simulation, Some(ComponentSimulation::LeftOut), "{fields:?}");
        assert_eq!(names_of_fields(component), [""; 0], "{fields:?}");
        let [("KiCad", setup)] = setups(&project)[..] else { panic!("{fields:?}: {:?}", setups(&project)) };
        setup.clone()
    };
    let at_rest = |signal: &Value| setup(json!({ "sources": [v1(signal)], "calculation": { "type": "at_rest" } }));
    let constant = at_rest(&json!({ "type": "constant", "value": 5.0 }));
    assert_eq!(voltage(&[("Value", "5V")]), constant, "its value says it");
    assert_eq!(voltage(&[("Sim.Device", "V"), ("Sim.Type", "DC"), ("Sim.Params", "dc=5")]), constant);
    let sine = at_rest(&json!({ "type": "sine", "amplitude": 1.5, "frequency": 1000.0 }));
    assert_eq!(voltage(&[("Value", "SINE(0 1.5 1k 0 0 0 0)"), ("Sim.Pins", "1=1 2=2")]), sine);
    let pulses = json!({ "type": "pulses", "high": 5.0, "rise": 1e-6, "fall": 1e-6, "width": 4e-4, "period": 1e-3 });
    let params = "y1=0 y2=5 td=0 tr=1u tf=1u tw=0.4m per=1m";
    let pulse = [("Sim.Device", "V"), ("Sim.Type", "PULSE"), ("Sim.Params", params), ("Sim.Pins", "1=+ 2=-")];
    assert_eq!(voltage(&pulse), at_rest(&pulses));

    // The current of KiCad's source flows out of its second pin.
    let current = marks(&[("Sim.Device", "I"), ("Sim.Params", "dc=1m"), ("Sim.Pins", "1=+ 2=-")]);
    let sheet = between(sheet(PROJECT), 1, "I1", ["in", "GND"], &current);
    let sheet = between(sheet, 2, "R1", ["in", "GND"], &marks(&[("Value", "1k")]));
    let given = json!({
        "name": "I1", "plus": { "pin": "I1.2" }, "minus": { "pin": "I1.1" },
        "gives": { "current": { "type": "constant", "value": 1e-3 } }
    });
    let expected = setup(json!({ "sources": [given], "calculation": { "type": "at_rest" } }));
    assert_eq!(setups(&whole([sheet])), [("KiCad", &expected)]);
}

#[test]
fn t_kicad_21_a_source_that_no_test_setup_can_have_becomes_a_model() {
    let params = "y1=0 y2=5 td1=0 tau1=1m td2=2m tau2=1m";
    let source = marks(&[("Sim.Device", "V"), ("Sim.Type", "EXP"), ("Sim.Params", params), ("Sim.Pins", "1=+ 2=-")]);
    let project = whole([filter(&source)]);
    let (model, copies) = model(&project, "V1");
    let lines = &model.behavior.text().unwrap().lines;
    assert!(lines.iter().any(|line| line.starts_with("V1 P N ") && line.contains("EXP(0 5 0 ")), "{lines:?}");
    assert_eq!(copies, [copy(&[("P", "1"), ("N", "2")])]);
    assert_eq!(setups(&project), []);

    let noise = marks(&[("Sim.Device", "V"), ("Sim.Type", "WHITENOISE"), ("Sim.Params", "rms=1m dt=1u")]);
    let reason = "simulation models: sources of the kind WHITENOISE are not supported".to_owned();
    assert_eq!(lost(filter(&noise)), [(reason, 1)]);
    let unknown = "simulation models: `trnoise(1m 1u 0 0)` is not understood".to_owned();
    assert_eq!(lost(filter(&marks(&[("Value", "trnoise(1m 1u 0 0)")]))), [(unknown, 1)]);
}

#[test]
fn t_kicad_21_a_source_that_leads_nowhere_is_listed() {
    let dc = marks(&[("Value", "5")]);
    let open_end = between(filter(&sine()), 4, "V2", ["in", ""], &dc);
    let shorted = between(filter(&sine()), 4, "V2", ["in", "in"], &dc);
    let alone = between(filter(&sine()), 4, "V2", ["in", "nowhere"], &dc);
    for sheet in [open_end, shorted, alone] {
        assert_eq!(lost(sheet.clone()), [("sources that are not between two nets".to_owned(), 1)]);
        let project = open(&files([sheet])).item;
        let [("KiCad", setup)] = setups(&project)[..] else { panic!("{:?}", setups(&project)) };
        assert_eq!(setup.sources.len(), 1);
    }
}

#[test]
fn t_kicad_22_commands_in_texts_become_test_setups() {
    let cases = [
        (".tran 1u 10m", json!({ "type": "over_time", "duration": 0.01, "largest_step": 1e-6 })),
        (
            "* Switched on:\\n.TRAN 100us 10ms uic",
            json!({ "type": "over_time", "duration": 0.01, "start": "from_zero" }),
        ),
        (".tran 1u 10m 0 0.1m", json!({ "type": "over_time", "duration": 0.01, "largest_step": 1e-4 })),
        (".op", json!({ "type": "at_rest" })),
        (
            ".ac dec 10 1 100k",
            json!({ "type": "over_frequency", "from": 1.0, "to": 1e5, "points_per_decade": 10, "input": "V1" }),
        ),
        (
            ".ac oct 3 1 1Meg",
            json!({ "type": "over_frequency", "from": 1.0, "to": 1e6, "points_per_decade": 10, "input": "V1" }),
        ),
    ];
    for (text, calculation) in cases {
        let project = whole([filter(&sine()).item(&words(text))]);
        let expected = setup(json!({ "sources": [sine_of_v1()], "calculation": calculation }));
        assert_eq!(setups(&project), [("KiCad", &expected)], "{text}");
        let texts = &circuit(&project).pages[0].texts;
        assert_eq!(texts[0].text, text.replace("\\n", "\n"), "the text stays");
    }
    let excluded = "(text \".op\" (exclude_from_sim yes) (at 25.4 50.8 0))";
    let no_source = between(sheet(PROJECT), 1, "R1", ["in", "GND"], &marks(&[("Value", "1k")]));
    assert_eq!(setups(&whole([no_source.item(excluded).item(&words("An .op stands here"))])), []);
}

#[test]
fn t_kicad_22_a_value_can_change_from_one_calculation_to_the_next() {
    let range = |from: f64, to: f64, count: u16| json!({ "range": { "from": from, "to": to, "count": count } });
    let cases = [
        (".dc V1 0 5 0.5", json!({ "type": "sweep", "of": { "source": "V1" }, "values": range(0.0, 5.0, 11) })),
        (".dc r1 1k 3k 1k", json!({ "type": "sweep", "of": { "component": "R1" }, "values": range(1e3, 3e3, 3) })),
        (".dc temp -40 120 20", json!({ "type": "temperatures", "values": range(-40.0, 120.0, 9) })),
        (".dc V1 5 1 -2", json!({ "type": "sweep", "of": { "source": "V1" }, "values": range(5.0, 1.0, 3) })),
        (".dc V1 0 5 2", json!({ "type": "sweep", "of": { "source": "V1" }, "values": range(0.0, 4.0, 3) })),
    ];
    let constant = |value: f64| v1(&json!({ "type": "constant", "value": value }));
    for (text, variation) in cases {
        let source = if text.contains("V1") { constant(0.0) } else { sine_of_v1() };
        let project = whole([filter(&sine()).item(&words(text))]);
        let calculation = json!({ "type": "at_rest" });
        let expected = setup(json!({ "sources": [source], "calculation": calculation, "variation": variation }));
        assert_eq!(setups(&project), [("KiCad", &expected)], "{text}");
    }

    // KiCad takes more values than there can be here, so every second one is left.
    let sheet = filter(&sine()).item(&words(".dc V1 0 5 0.1"));
    assert_eq!(lost(sheet.clone()), [("values in between of one that changes".to_owned(), 1)]);
    let project = open(&files([sheet])).item;
    let variation = json!({ "type": "sweep", "of": { "source": "V1" }, "values": range(0.0, 5.0, 26) });
    let calculation = json!({ "type": "at_rest" });
    let expected = setup(json!({ "sources": [constant(0.0)], "calculation": calculation, "variation": variation }));
    assert_eq!(setups(&project), [("KiCad", &expected)]);
}

#[test]
fn t_kicad_22_other_commands_are_listed() {
    let cases = [
        (".options reltol=1m", "simulation commands `.options`"),
        (".control\\nrun\\nplot v(out)\\n.endc", "simulation commands `.control`"),
        ("K1 L1 L2 0.98", "coupled inductors"),
        (".tran 1u", "simulation commands `.tran 1u`"),
        (".dc V7 0 5 1", "simulation commands `.dc V7 0 5 1`: V7 is neither a source nor a resistor with a value"),
        (".dc V1 0 5 -1", "simulation commands `.dc V1 0 5 -1`: it has no second value"),
    ];
    for (text, what) in cases {
        let sheet = filter(&sine()).item(&words(text));
        assert_eq!(lost(sheet.clone()), [(what.to_owned(), 1)], "{text}");
        let expected = setup(json!({ "sources": [sine_of_v1()], "calculation": { "type": "at_rest" } }));
        assert_eq!(setups(&open(&files([sheet])).item), [("KiCad", &expected)], "the source is kept");
    }
    let [constant, twice] = ["dc=5", "dc=5 ac=2"].map(|params| marks(&[("Sim.Device", "V"), ("Sim.Params", params)]));
    let two = between(filter(&twice), 4, "V2", ["out", "GND"], &sine());
    let cases = [
        (filter(&constant), ".ac dec 10 1 1k", "simulation commands `.ac dec 10 1 1k`: no source gives a small signal"),
        (filter(&sine()), ".ac lin 100 1 1k", "even distances between frequencies"),
        (filter(&twice), ".ac dec 10 1 1k", "sizes and phases of small signals"),
        (two, ".ac dec 10 1 1k", "small signals of further sources"),
        (filter(&sine()), ".tran 1u 10m 5m", "times from which a simulation is recorded"),
    ];
    for (sheet, text, what) in cases {
        let lost = lost(sheet.item(&words(text)));
        assert!(lost.contains(&(what.to_owned(), 1)), "{text}: {lost:?}");
    }
}

#[test]
fn t_kicad_22_each_command_has_a_test_setup_of_its_own() {
    let sheet = filter(&sine()).item(&words(".tran 1u 10m\\n.ac dec 10 1 100k")).item(&words(".TRAN 1us 10ms"));
    let project = whole([sheet]);
    let names: Vec<_> = setups(&project).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["KiCad", "KiCad 2"], "the third is the first once more");

    // What a source does not say, KiCad works out from the calculation.
    let pulse = marks(&[("Sim.Device", "V"), ("Sim.Type", "PULSE"), ("Sim.Params", "y1=0 y2=5 tw=1m")]);
    let project = whole([filter(&pulse).item(&words(".tran 1u 1m\\n.tran 2u 10m"))]);
    let signals = [
        json!({ "type": "pulses", "high": 5.0, "rise": 1e-6 }),
        json!({ "type": "pulses", "high": 5.0, "rise": 2e-6, "fall": 2e-6, "width": 1e-3 }),
    ];
    let given: Vec<_> = setups(&project).into_iter().map(|(_, setup)| setup.sources.clone()).collect();
    let expected = signals.map(|signal| vec![serde_json::from_value(v1(&signal)).unwrap()]);
    assert_eq!(given, expected);
}

/// The project has a file with tabs of the simulator.
fn with_tabs(sheet: Sheet, tabs: &str) -> Files {
    let mut files = files([sheet]);
    let settings = r#"{ "schematic": { "ngspice": { "workbook_filename": "small.wbk" } } }"#;
    files.insert(format!("{PROJECT}.kicad_pro"), settings.to_owned());
    files.insert(format!("{PROJECT}.wbk"), tabs.to_owned());
    files
}

#[test]
fn t_kicad_22_tabs_of_the_simulator_are_test_setups_too() {
    let tabs = r#"{ "tabs": [
        { "commands": [".tran 1u 10m", ".save all"], "traces": [{ "signal": "V(/out)" }, { "signal": "V(/in)" }] },
        { "commands": [".ac dec 10 1 100k\n"], "traces": [{ "signal": "V(/out)" }, { "signal": "V(/out)" }] }
    ] }"#;
    let Reading { item, left_out } = open(&with_tabs(filter(&sine()).item(&words(".tran 1u 10m")), tabs));
    assert_eq!(left_out, []);
    let net = |name: &str| ShownCurve::Net(name.into());
    let setups: Vec<(&str, Vec<ShownCurve>)> = circuit(&item)
        .test_setups
        .iter()
        .map(|saved| {
            let SavedSetup { name, shown, .. } = &**saved;
            (name.as_str(), shown.clone())
        })
        .collect();
    assert_eq!(setups, [("KiCad", vec![net("out"), net("in")]), ("KiCad 2", vec![net("out")])]);

    let tabs = r#"{ "tabs": [
        { "commands": [".tran 1u 10m"], "measurements": [{ "expr": "MAX V(/out)" }],
          "traces": [{ "signal": "P(R1)" }] }
    ] }"#;
    let Reading { item, left_out } = open(&with_tabs(filter(&sine()), tabs));
    assert_eq!(summary(&left_out), [("measurements `MAX V(/out)`", 1, 2), ("shown curves `P(R1)`", 1, 2)]);
    assert_eq!(circuit(&item).test_setups.len(), 1);
}

#[test]
fn t_kicad_22_a_project_opens_without_its_tabs() {
    let mut files = with_tabs(filter(&sine()), "no tabs");
    let left_out = open(&files).left_out;
    let [(what, 1, 1)] = summary(&left_out)[..] else { panic!("{left_out:?}") };
    assert!(what.starts_with("the tabs of the simulator: "), "{what}");
    assert_eq!(left_out[0].file, "small.wbk");
    files.remove("small.wbk");
    let left_out = open(&files).left_out;
    assert_eq!(summary(&left_out), [("the tabs of the simulator, whose file small.wbk is missing", 1, 1)]);
    assert_eq!(left_out[0].file, "small.kicad_pro");
}

#[test]
fn t_kicad_22_a_net_called_0_counts_as_0_v() {
    let zero = |ground: &str| {
        let sheet = between(sheet(PROJECT), 1, "V1", ["in", ground], &marks(&[("Value", "5")]));
        let project = whole([between(sheet, 2, "R1", ["in", ground], &marks(&[("Value", "1k")]))]);
        setups(&project)[0].1.zero.as_ref().map(|net| net.as_str().to_owned())
    };
    assert_eq!(zero("0").as_deref(), Some("0"));
    assert_eq!(zero("gnd").as_deref(), Some("gnd"));
    assert_eq!(zero("GND"), None, "it counts anyway");
    assert_eq!(zero("COM"), None, "nobody has said which one it is");
}
