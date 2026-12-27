//! How symbols say how they behave in a simulation.

use allsmith_electronics_model::{ModelCopy, ModelOrigin, ModelText};
use allsmith_kicad_format::{LibraryPart, ModelPlace, PartModel, Source, read_symbol_files};

use super::support::source;

const MODELS: &str = "\
* Samples of our own
.subckt opamp inp inn vcc vee out params: GAIN=100k
E1 x 0 inp inn {GAIN}
R1 x out 10
R2 vcc vee 1Meg
.ends
.model FAST D(IS=2n N=1.5)
.subckt chip 1 2
A1 1 2 gate
.ends
.subckt load 1 2
R1 1 2 {SIZE}
.ends
.model CMOS NMOS(vto=1)
";

/// Names and texts of fields, numbers and names of pins, or pins of a model and those of the symbol.
type Pairs<'a> = &'a [(&'a str, &'a str)];

const DIODE: Pairs<'_> = &[("1", "K"), ("2", "A")];
const TRANSISTOR: Pairs<'_> = &[("1", "D"), ("2", "G"), ("3", "S")];
const AMPLIFIER: Pairs<'_> = &[("1", "OUT"), ("2", "-"), ("3", "+"), ("4", "V-"), ("8", "V+")];

fn symbol(name: &str, head: &str, fields: Pairs<'_>, pins: Pairs<'_>) -> String {
    let field = |(name, text): &(&str, &str)| {
        let text = text.replace('\\', r"\\").replace('"', r#"\""#);
        format!(r#"(property "{name}" "{text}" (at 0 0 0))"#)
    };
    let pin = |(number, name): &(&str, &str)| {
        format!(r#"(pin passive line (at 0 0 0) (length 2.54) (name "{name}") (number "{number}"))"#)
    };
    let fields: String = fields.iter().map(field).collect();
    let pins: String = pins.iter().map(pin).collect();
    let unit = if pins.is_empty() { String::new() } else { format!(r#"(symbol "{name}_1_1" {pins})"#) };
    format!(r#"(symbol "{name}" {head} {fields} {unit})"#)
}

fn library(symbols: &str) -> String {
    format!("(kicad_symbol_lib (version 20251024)\n{symbols})")
}

fn files(place: ModelPlace<'_>) -> Result<Vec<u8>, String> {
    match place {
        ModelPlace::Project("models/parts.lib") | ModelPlace::KicadSymbols("Parts.sp") => Ok(MODELS.into()),
        ModelPlace::Project("broken.lib") => Ok(b".model D1 D\n\0".to_vec()),
        _ => Err("there is no such file".to_owned()),
    }
}

/// Of the first symbol. The others are those that it is derived from.
fn read_files(sources: &[Source<'_>]) -> Result<Option<PartModel>, String> {
    let LibraryPart { part, simulation, .. } = read_symbol_files(sources).swap_remove(0).unwrap().item;
    simulation.model(&part, &files)
}

fn read(fields: Pairs<'_>, pins: Pairs<'_>) -> Result<Option<PartModel>, String> {
    read_files(&[source(&library(&symbol("S", "", fields, pins)))])
}

fn model(fields: Pairs<'_>, pins: Pairs<'_>) -> PartModel {
    read(fields, pins).unwrap().unwrap_or_else(|| panic!("no model: {fields:?}"))
}

fn text(model: &PartModel) -> &ModelText {
    model.model.behavior.text().unwrap()
}

/// The numbers that a part gives to its model.
fn values(model: &PartModel) -> Vec<(&str, f64)> {
    text(model).values.iter().map(|(name, value)| (name.as_str(), value.get())).collect()
}

fn copy(pairs: Pairs<'_>) -> ModelCopy {
    pairs.iter().map(|(pin, number)| ((*pin).to_owned(), (*number).to_owned())).collect()
}

/// Why a symbol has no model.
fn lost(fields: Pairs<'_>, pins: Pairs<'_>) -> String {
    let what = read(fields, pins).unwrap_err();
    what.strip_prefix("simulation models: ").unwrap_or_else(|| panic!("{what}")).to_owned()
}

#[test]
fn t_kicad_20_kinds_without_numbers_are_the_same_for_all_parts() {
    type Case<'a> = (Pairs<'a>, Pairs<'a>, &'a str, [&'a str; 4], Pairs<'a>);
    let cases: [Case<'_>; 4] = [
        (
            &[("Reference", "D"), ("Value", "1N4148"), ("Sim.Device", "D"), ("Sim.Pins", "1=K 2=A")],
            DIODE,
            "diode",
            [".subckt D_D A K", "D1 A K D_D", ".model D_D D", ".ends D_D"],
            &[("A", "2"), ("K", "1")],
        ),
        (
            &[("Reference", "Q"), ("Value", "BC547"), ("Sim.Device", "NPN"), ("Sim.Pins", "1=C 2=B 3=E")],
            &[("1", "C"), ("2", "B"), ("3", "E")],
            "NPN transistor",
            [".subckt N_NPN C B E", "Q1 C B E N_NPN", ".model N_NPN NPN", ".ends N_NPN"],
            &[("B", "2"), ("C", "1"), ("E", "3")],
        ),
        (
            &[("Sim.Device", "PMOS"), ("Sim.Type", "VDMOS"), ("Sim.Pins", "1=D 2=G 3=S")],
            TRANSISTOR,
            "p-channel MOSFET",
            [".subckt P_PMOS D G S", "M1 D G S P_PMOS", ".model P_PMOS VDMOS(pchan)", ".ends P_PMOS"],
            &[("D", "1"), ("G", "2"), ("S", "3")],
        ),
        (
            &[("Sim.Device", "NMOS"), ("Sim.Type", "MOS1"), ("Sim.Pins", "1=D 2=G 3=S 4=B")],
            &[("1", "D"), ("2", "G"), ("3", "S"), ("4", "B")],
            "NMOS",
            [".subckt N_NMOS D G S B", "M1 D G S B M", ".model M NMOS", ".ends N_NMOS"],
            &[("B", "4"), ("D", "1"), ("G", "2"), ("S", "3")],
        ),
    ];
    for (fields, pins, name, lines, pairs) in cases {
        let found = model(fields, pins);
        assert_eq!((found.model.name.as_str(), found.model.behavior.origin()), (name, ModelOrigin::Generic));
        assert_eq!(text(&found).lines, lines, "{name}");
        assert_eq!((found.copies.as_slice(), &text(&found).file), (&[copy(pairs)][..], &None), "{name}");
    }
}

#[test]
fn t_kicad_20_the_numbers_of_a_field_stand_in_the_model() {
    type Case<'a> = (Pairs<'a>, Pairs<'a>, &'a [&'a str]);
    let cases: [Case<'_>; 8] = [
        (
            &[
                ("Value", "1N4148 fast"),
                ("Sim.Device", "D"),
                ("Sim.Params", "is=2n rs=50m cjo=10p"),
                ("Sim.Pins", "1=K 2=A"),
            ],
            DIODE,
            &[".subckt D_1N4148_fast A K", "D1 A K D_1N4148_fast", ".model D_1N4148_fast D(is=2e-9 rs=0.05 cjo=1e-11)"],
        ),
        (
            &[
                ("Value", "T"),
                ("Sim.Device", "NMOS"),
                ("Sim.Type", "MOS1"),
                ("Sim.Params", "vto=2 w=10u l=1u kp=1m"),
                ("Sim.Pins", "1=D 2=G 3=S"),
            ],
            TRANSISTOR,
            &[".subckt N_T D G S", "M1 D G S S M w=1e-5 l=1e-6", ".model M NMOS(vto=2 kp=0.001)"],
        ),
        (
            &[
                ("Value", "K"),
                ("Sim.Device", "SW"),
                ("Sim.Type", "V"),
                ("Sim.Params", "thr=2 ron=10"),
                ("Sim.Pins", "1=no+ 2=no- 3=ctrl+ 4=ctrl-"),
            ],
            &[("1", "~"), ("2", "~"), ("3", "~"), ("4", "~")],
            &[".subckt S_K 1 2 C+ C-", "S1 1 2 C+ C- S_K", ".model S_K SW(ron=10 roff=1e12 vt=2 vh=0)"],
        ),
        (
            &[
                ("Value", "P"),
                ("Sim.Device", "R"),
                ("Sim.Type", "POT"),
                ("Sim.Params", "r=1k pos=0.4"),
                ("Sim.Pins", "1=r0 2=wiper 3=r1"),
            ],
            &[("1", "~"), ("2", "~"), ("3", "~")],
            &[".subckt R_P r0 wiper r1 r=1000 pos=0.4", "R1 r0 wiper {r*max(pos,1u)}", "R2 wiper r1 {r*max(1-pos,1u)}"],
        ),
        (
            &[
                ("Value", "T"),
                ("Sim.Device", "TLINE"),
                ("Sim.Params", "z0=50 td=10n"),
                ("Sim.Pins", "1=1+ 2=1- 3=2+ 4=2-"),
            ],
            &[("1", "~"), ("2", "~"), ("3", "~"), ("4", "~")],
            &[".subckt T_T P1 N1 P2 N2", "T1 P1 N1 P2 N2 z0=50 td=1e-8", ".ends T_T"],
        ),
        (
            &[("Value", "E"), ("Sim.Device", "E"), ("Sim.Params", "gain=10"), ("Sim.Pins", "1=+ 2=- 3=C+ 4=C-")],
            &[("1", "~"), ("2", "~"), ("3", "~"), ("4", "~")],
            &[".subckt E_E P N CP CN", "E1 P N CP CN 10", ".ends E_E"],
        ),
        (
            &[
                ("Value", "B"),
                ("Sim.Device", "SPICE"),
                ("Sim.Params", r#"type="B" model="v=2*V(1,2)""#),
                ("Sim.Pins", "1=1 2=2"),
            ],
            &[("1", "+"), ("2", "-")],
            &[".subckt B_B 1 2", "B1 1 2 V={2*V(1,2)}", ".ends B_B"],
        ),
        (
            &[("Reference", "R"), ("Value", "NTC"), ("Sim.Device", "R"), ("Sim.Params", "r='TIME > 1m ? 8 : 89'")],
            &[("1", "~"), ("2", "~")],
            &[".subckt R_NTC P N", "R1 P N R={if(time>1m,8,89)}", ".ends R_NTC"],
        ),
    ];
    for (fields, pins, lines) in cases {
        let found = model(fields, pins);
        assert_eq!(text(&found).lines[..3], *lines, "{fields:?}");
        assert_eq!(found.model.behavior.origin(), ModelOrigin::File, "{fields:?}");
        assert_eq!(found.copies[0].len(), pins.len(), "{fields:?}");
    }
}

#[test]
fn t_kicad_20_a_model_from_a_file_of_kicad_is_a_generic_one() {
    let fields = |library| {
        [
            ("Value", "TL071"),
            ("Sim.Library", library),
            ("Sim.Name", "OpAmp"),
            ("Sim.Device", "SUBCKT"),
            ("Sim.Pins", "1=out 2=inn 3=inp 4=vee 8=vcc"),
            ("Sim.Params", "gain=1M"),
        ]
    };
    let files = [
        ("${KICAD10_SYMBOL_DIR}/Parts.sp", "Parts.sp", ModelOrigin::Generic),
        ("${KICAD9_SYMBOL_DIR}/Parts.sp", "Parts.sp", ModelOrigin::Generic),
        ("${KICAD_SYMBOL_DIR}/Parts.sp", "Parts.sp", ModelOrigin::Generic),
        ("${KIPRJMOD}/models/parts.lib", "parts.lib", ModelOrigin::File),
        ("models/parts.lib", "parts.lib", ModelOrigin::File),
    ];
    for (library, file, origin) in files {
        let found = model(&fields(library), AMPLIFIER);
        assert_eq!((found.model.name.as_str(), found.model.behavior.origin()), ("opamp", origin), "{library}");
        let ModelText { file: from, entry, pins, lines, .. } = text(&found);
        assert_eq!((from.as_deref(), entry.as_str(), lines.len()), (Some(file), "opamp", 5));
        assert_eq!(pins, &["inp", "inn", "vcc", "vee", "out"]);
        assert_eq!(values(&found), [("GAIN", 1e6)]);
        let pins = [("inn", "2"), ("inp", "3"), ("out", "1"), ("vcc", "8"), ("vee", "4")];
        assert_eq!(found.copies, [copy(&pins)]);
    }
}

#[test]
fn t_kicad_20_without_the_field_the_names_of_the_pins_say_it() {
    let fields = |name| [("Sim.Library", "models/parts.lib"), ("Sim.Name", name), ("Sim.Params", "size=1k")];
    let pins = [("inn", "2"), ("inp", "3"), ("out", "1"), ("vcc", "8"), ("vee", "4")];
    assert_eq!(model(&fields("opamp")[..2], AMPLIFIER).copies, [copy(&pins)]);
    assert_eq!(model(&fields("FAST")[..2], DIODE).copies, [copy(&[("A", "2"), ("K", "1")])]);
    // Whoever writes a model counts its pins in an order of their own.
    assert_eq!(lost(&fields("load"), DIODE), "parts.lib: load: it is not clear which pin of the model is which");
}

/// As KiCad 10 writes it into the circuit for its simulator.
#[test]
fn t_kicad_20_a_pin_that_the_field_does_not_name_has_its_usual_place() {
    let of_file = |name, pins| [("Sim.Library", "models/parts.lib"), ("Sim.Name", name), ("Sim.Pins", pins)];
    let built_in =
        |device, pins| [("Sim.Device", device), ("Sim.Params", r#"type="E" model="10""#), ("Sim.Pins", pins)];
    let four: Pairs<'_> = &[("1", "~"), ("2", "~"), ("3", "~"), ("4", "~")];
    type Case<'a> = ([(&'a str, &'a str); 3], Pairs<'a>, Pairs<'a>);
    let cases: [Case<'_>; 5] = [
        (of_file("FAST", "2=A"), DIODE, &[("A", "2"), ("K", "2")]),
        (
            of_file("opamp", "1=out 2=inn 3=inp 4=vee"),
            AMPLIFIER,
            &[("inn", "2"), ("inp", "3"), ("out", "1"), ("vcc", "3"), ("vee", "4")],
        ),
        (
            of_file("opamp", "1=out 2=inn 3=inp 4=vee open=vcc"),
            AMPLIFIER,
            &[("inn", "2"), ("inp", "3"), ("out", "1"), ("vee", "4")],
        ),
        (
            of_file("opamp", "3=1 2=2 1=5 3=3 4=4"),
            AMPLIFIER,
            &[("inn", "2"), ("inp", "3"), ("out", "1"), ("vcc", "3"), ("vee", "4")],
        ),
        (built_in("SPICE", "1=1 2=2 3=4"), four, &[("1", "1"), ("2", "2"), ("4", "3")]),
    ];
    for (fields, pins, pairs) in cases {
        assert_eq!(model(&fields, pins).copies, [copy(pairs)], "{fields:?}");
    }
}

#[test]
fn t_kicad_20_the_fourth_pin_of_a_transistor_can_be_one_of_the_symbol() {
    let four: Pairs<'_> = &[("1", "D"), ("2", "G"), ("3", "S"), ("4", "B")];
    let fields =
        |pins| [("Sim.Device", "NMOS"), ("Sim.Library", "models/parts.lib"), ("Sim.Name", "CMOS"), ("Sim.Pins", pins)];
    let found = model(&fields("1=D 2=G 3=S 4=<B>"), four);
    assert_eq!(
        text(&found).lines,
        [".subckt CMOS D G S B", "M1 D G S B CMOS", ".model CMOS NMOS(vto=1)", ".ends CMOS"]
    );
    assert_eq!(found.copies, [copy(&[("B", "4"), ("D", "1"), ("G", "2"), ("S", "3")])]);
    let found = model(&fields("1=D 2=G 3=S"), four);
    assert_eq!(text(&found).lines[..2], [".subckt CMOS D G S", "M1 D G S S CMOS"]);
}

#[test]
fn t_kicad_20_numbers_of_a_field_replace_those_of_the_file() {
    let fields = |params| {
        [
            ("Value", "D"),
            ("Sim.Library", "models/parts.lib"),
            ("Sim.Name", "FAST"),
            ("Sim.Device", "D"),
            ("Sim.Params", params),
        ]
    };
    let diode = |params| text(&model(&fields(params), DIODE)).lines[2].clone();
    assert_eq!(diode(""), ".model FAST D(IS=2n N=1.5)");
    assert_eq!(diode("is=5n rs=100m"), ".model FAST D(N=1.5 is=5e-9 rs=0.1)");
    let load = |params: &'static str| {
        [("Sim.Library", "models/parts.lib"), ("Sim.Name", "load"), ("Sim.Pins", "1=1 2=2"), ("Sim.Params", params)]
    };
    assert_eq!(values(&model(&load("size=4.7k"), DIODE)), [("SIZE", 4700.0)]);
    assert_eq!(lost(&load("size=4k7"), DIODE), "parts.lib: load: `SIZE=4k7` is not a number");
    assert_eq!(lost(&load(""), DIODE), "parts.lib: load: nobody says what `SIZE` is");
}

#[test]
fn t_kicad_20_a_derived_symbol_takes_over_what_it_does_not_say_itself() {
    let original: Pairs<'_> = &[
        ("Reference", "U"),
        ("Value", "Original"),
        ("Sim.Library", "${KICAD10_SYMBOL_DIR}/Parts.sp"),
        ("Sim.Name", "opamp"),
        ("Sim.Pins", "1=out 2=inn 3=inp 4=vee 8=vcc"),
    ];
    let between: Pairs<'_> = &[("Value", "Between"), ("Sim.Params", "gain=10k"), ("Sim.Pins", "")];
    let youngest: Pairs<'_> = &[("Value", "Youngest"), ("Sim.Params", "gain=20k")];
    let own = library(&symbol("Youngest", r#"(extends "Between")"#, youngest, &[]));
    let others = library(
        &[symbol("Between", r#"(extends "Original")"#, between, &[]), symbol("Original", "", original, AMPLIFIER)]
            .concat(),
    );
    let read = |texts: &[&str]| {
        let sources: Vec<Source<'_>> = texts.iter().map(|text| source(text)).collect();
        read_files(&sources).unwrap().unwrap()
    };
    let found = read(&[&own, &others]);
    assert_eq!((found.model.name.as_str(), values(&found)), ("opamp", vec![("GAIN", 20e3)]));
    assert_eq!(found.copies[0]["out"], "1");
    assert_eq!(values(&read(&[&others])), [("GAIN", 10e3)]);
}

#[test]
fn t_kicad_20_nothing_is_said_about_symbols_that_need_no_model() {
    let two = &[("1", "~"), ("2", "~")];
    let cases: [Pairs<'_>; 11] = [
        &[("Reference", "U"), ("Value", "ATmega328")],
        &[("Reference", "R"), ("Value", "R")],
        &[("Reference", "R"), ("Value", "4k7")],
        &[("Reference", "C"), ("Value", "100n"), ("Sim.Device", "C"), ("Sim.Pins", "1=+ 2=-")],
        &[("Reference", "R"), ("Value", "R"), ("Sim.Device", "R"), ("Sim.Type", "POT")],
        &[("Reference", "D"), ("Value", "LED"), ("Sim.Pins", "1=K 2=A")],
        // Sources belong to a test setup (A410).
        &[("Reference", "BT"), ("Value", "9V"), ("Sim.Device", "V"), ("Sim.Type", "DC"), ("Sim.Pins", "1=+ 2=-")],
        &[("Reference", "BT"), ("Value", "Battery"), ("Sim.Device", "V"), ("Sim.Type", "DC"), ("Sim.Pins", "1=+ 2=-")],
        &[("Reference", "V"), ("Value", "Sensor")],
        &[
            ("Reference", "V"),
            ("Value", "1"),
            ("Sim.Device", "V"),
            ("Sim.Type", "SIN"),
            ("Sim.Params", "dc=0 ampl=1 f=1k"),
        ],
        &[("Reference", "I"), ("Value", "I"), ("Sim.Device", "I"), ("Sim.Type", "PULSE"), ("Sim.Params", "y1=0 y2=1")],
    ];
    for fields in cases {
        assert_eq!(read(fields, two), Ok(None), "{fields:?}");
    }
}

#[test]
fn t_kicad_20_what_cannot_be_used_is_listed_with_the_reason() {
    let file = |library, name| [("Sim.Library", library), ("Sim.Name", name)];
    let cases: [(Pairs<'_>, &str); 14] = [
        (&file("other.lib", "opamp"), "other.lib: there is no such file"),
        (&file("models\\other.lib", "opamp"), "other.lib: there is no such file"),
        (&file("broken.lib", "D1"), "broken.lib: it is not a text file"),
        (&file("models/parts.lib", "OP2"), "parts.lib has no model OP2"),
        (&file("models/parts.lib", ""), "it does not say which of the models in parts.lib it has"),
        (
            &file("models/parts.lib", "chip"),
            "parts.lib: chip cannot be used: line 9, `A1 1 2 gate`: parts that are made of program code are not supported",
        ),
        (&file("${OTHER}/parts.lib", "opamp"), "parts.lib: it is not known which folder `OTHER` is"),
        (&file("kicad-embed://parts.lib", "opamp"), "parts.lib: files inside of a schematic are not read"),
        (&[("Sim.Device", "IBIS"), ("Sim.Library", "chip.ibs")], "IBIS models are not supported"),
        (&[("Sim.Device", "SUBCKT")], "it names no file with its model"),
        (&[("Sim.Device", "NMOS"), ("Sim.Type", "HISIM2")], "KiCad's NMOS HISIM2 is not supported"),
        (&[("Sim.Device", "XSPICE")], "KiCad's XSPICE is not supported"),
        (&[("Sim.Device", "D"), ("Sim.Params", "is")], "`is` is not understood"),
        (&[("Sim.Device", "D"), ("Sim.Pins", "1=anode 2=K")], "the model has no pin `anode`"),
    ];
    for (fields, reason) in cases {
        assert_eq!(lost(fields, DIODE), reason);
    }
    let [library, name] = file("models/parts.lib", "opamp");
    let params = [library, name, ("Sim.Params", "speed=2")];
    assert_eq!(lost(&params, AMPLIFIER), "parts.lib: opamp: it has no value for `speed=2`");
}
