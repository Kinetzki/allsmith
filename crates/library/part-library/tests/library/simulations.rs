//! Symbols that come with a simulation model.

use std::slice;

use allsmith_electronics_model::{LibraryRef, ModelCopy, ModelOrigin};
use allsmith_part_library::{LibraryError, PartSimulation, PartSource};

use crate::support::{Kicad, footprint, symbols_file};

const MODELS: &str = "\
* Samples of our own
.subckt AMP inp inn out gain=100k
E1 out 0 inp inn {gain}
.ends
.model FAST D(IS=2n)
";

pub type Pairs<'a> = &'a [(&'a str, &'a str)];

pub fn symbol(name: &str, head: &str, fields: Pairs<'_>, pins: &[&str]) -> String {
    let field = |(name, text): &(&str, &str)| format!("(property \"{name}\" \"{text}\" (at 0 0 0))");
    let fields: String = fields.iter().map(field).collect();
    let pin = |number: &&str| format!("(pin passive line (at 0 0 0) (length 2) (name \"\") (number \"{number}\"))");
    let pins: String = pins.iter().map(pin).collect();
    format!("(symbol \"{name}\" {head} {fields} (symbol \"{name}_1_1\" {pins}))")
}

fn kicad() -> Kicad {
    let amplifier: Pairs<'_> = &[
        ("Value", "Original"),
        ("Sim.Library", "${KICAD10_SYMBOL_DIR}/Parts.sp"),
        ("Sim.Name", "AMP"),
        ("Sim.Pins", "1=out 2=inn 3=inp"),
    ];
    let lost: Pairs<'_> = &[("Sim.Library", "${KICAD10_SYMBOL_DIR}/Lost.sp"), ("Sim.Name", "AMP")];
    let outside: Pairs<'_> = &[("Sim.Library", "C:/models/parts.lib"), ("Sim.Name", "AMP")];
    let derived: Pairs<'_> = &[("Value", "Derived"), ("Sim.Params", "gain=1M")];
    let symbols = [
        symbol("Original", "", amplifier, &["1", "2", "3"]),
        symbol("Derived", "(extends \"Original\")", derived, &[]),
        symbol("Lost", "", lost, &["1", "2", "3"]),
        symbol("Outside", "", outside, &["1", "2", "3"]),
        symbol("Plain", "", &[("Value", "Plain")], &["1", "2", "3"]),
    ];
    let kicad = Kicad::new();
    kicad.write("symbols/Amp.kicad_sym", &symbols_file(&symbols.concat()));
    kicad.write("symbols/Parts.sp", MODELS);
    kicad.write("symbols/README.md", "none of our business");
    kicad.write("footprints/Pack.pretty/F.kicad_mod", &footprint("F", "", &["1"]));
    kicad
}

fn amp(name: &str) -> LibraryRef {
    LibraryRef::new("Amp", name)
}

#[test]
fn t_lib_20_a_symbol_comes_with_its_model_also_when_it_is_derived() {
    let kicad = kicad();
    let library = kicad.library();
    let pins: ModelCopy = [("inn", "2"), ("inp", "3"), ("out", "1")].map(|(a, b)| (a.to_owned(), b.to_owned())).into();
    for (name, gain) in [("Original", None), ("Derived", Some(1e6))] {
        let PartSimulation { model, left_out } = library.simulation(&amp(name)).unwrap();
        assert_eq!(left_out, [], "{name}");
        let model = model.unwrap();
        assert_eq!((model.model.name.as_str(), model.model.behavior.origin()), ("AMP", ModelOrigin::Generic));
        let text = model.model.behavior.text().unwrap();
        assert_eq!((text.file.as_deref(), text.lines.len()), (Some("Parts.sp"), 3));
        assert_eq!(text.values.get("gain").map(|value| value.get()), gain, "{name}");
        assert_eq!(model.copies, slice::from_ref(&pins));
    }
    assert_eq!(library.simulation(&amp("Plain")).unwrap(), PartSimulation::default());
    let missing = Err(LibraryError::NotFound { kind: "symbol", name: amp("Missing") });
    assert_eq!(library.simulation(&amp("Missing")), missing);
}

#[test]
fn t_lib_20_a_model_file_that_is_missing_costs_only_the_model() {
    let kicad = kicad();
    let library = kicad.library();
    let cases = [
        ("Lost", "simulation models: Lost.sp: KiCad has no file Lost.sp with models"),
        ("Outside", "simulation models: parts.lib: it does not come with KiCad's symbols"),
    ];
    for (name, what) in cases {
        let PartSimulation { model, left_out } = library.simulation(&amp(name)).unwrap();
        assert_eq!((model, left_out.len()), (None, 1), "{name}");
        assert_eq!((left_out[0].what.as_str(), left_out[0].count), (what, 1));
        assert_eq!(library.symbol(&amp(name)).unwrap().pins().count(), 3);
    }
}

#[test]
fn t_lib_20_projects_get_the_files_that_kicad_keeps_among_its_symbols() {
    let kicad = kicad();
    let library = kicad.library();
    for name in ["Parts.sp", "parts.SP"] {
        assert_eq!(library.kicad_model_file(name).as_deref(), Ok(MODELS.as_bytes()), "{name}");
    }
    for name in ["Lost.sp", "README.md", "../symbols/Parts.sp", ""] {
        let missing = Err(LibraryError::NoModelFile { name: name.to_owned() });
        assert_eq!(library.kicad_model_file(name), missing);
    }
}
