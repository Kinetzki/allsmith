//! Symbols of the own library that have a simulation model.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use allsmith_electronics_model::{
    Behavior, LibraryRef, ModelCopy, ModelText, SimulationModel, SimulationModelId, Symbol,
    testing::simulating::{diode, double_op_amp, models_from_values, transistor},
};
use allsmith_kicad_format::PartModel;
use allsmith_part_library::{Library, LibraryError, OwnPart, PartLibrary, PartSimulation, PartSource, Places};

use crate::{
    own::kicad,
    simulations::{Pairs, symbol},
    support::{Kicad, places, symbols_file},
};

const FAST: &str = ".model FAST D(IS=2n N=1.5)";
const SLOW: &str = ".model FAST D(IS=5n N=2)";
const NPN: &str = ".model NPN NPN(BF=200)";

fn own(kicad: &Kicad) -> PathBuf {
    kicad.packed().with_file_name("own")
}

/// The first model of a text, as it gets into a project.
fn read(text: &str) -> ModelText {
    let model = allsmith_model_reader::read(text.as_bytes()).unwrap().models.swap_remove(0);
    let (file, values) = (Some("parts.lib".to_owned()), BTreeMap::new());
    ModelText { file, entry: model.name, pins: model.pins, values, lines: model.lines }
}

fn model(name: &str, behavior: Behavior, copies: &[Pairs<'_>]) -> PartModel {
    let copy =
        |pairs: &Pairs<'_>| pairs.iter().map(|(pin, number)| ((*pin).to_owned(), (*number).to_owned())).collect();
    let model = SimulationModel { id: SimulationModelId::new(), name: name.into(), behavior };
    PartModel { model, copies: copies.iter().map(copy).collect::<Vec<ModelCopy>>() }
}

fn of_diode(name: &str, text: &str) -> PartModel {
    model(name, Behavior::File(read(text)), &[&[("A", "2"), ("K", "1")]])
}

fn from_values(name: &str) -> Behavior {
    models_from_values().into_iter().find(|model| model.name == name).unwrap().behavior
}

fn called(name: &str, symbol: Symbol) -> Symbol {
    Symbol { name: name.into(), ..symbol }
}

fn add(library: &PartLibrary, symbol: &Symbol, model: Option<&PartModel>, replace: bool) -> Result<(), LibraryError> {
    library.add(OwnPart::Symbol { symbol, model }, replace).map(|name| assert_eq!(name, LibraryRef::own(&symbol.name)))
}

/// What the library says about an own symbol, without the id, which is new each time.
fn found(library: &PartLibrary, name: &str) -> Option<(String, Behavior, Vec<ModelCopy>)> {
    let PartSimulation { model, left_out } = library.simulation(&LibraryRef::own(name)).unwrap();
    assert_eq!(left_out, [], "{name}");
    model.as_ref().map(about)
}

fn about(PartModel { model, copies }: &PartModel) -> (String, Behavior, Vec<ModelCopy>) {
    (model.name.clone(), model.behavior.clone(), copies.clone())
}

/// The names of the parts in the file of a symbol.
fn parts(kicad: &Kicad, name: &str) -> Vec<String> {
    let text = fs::read_to_string(own(kicad).join(format!("Own.models/{name}.lib"))).unwrap();
    let heads = text.lines().filter_map(|line| line.strip_prefix(".subckt "));
    heads.map(|head| head.split(' ').next().unwrap().to_owned()).collect()
}

#[test]
fn t_lib_21_a_symbol_comes_with_its_model_in_every_project() {
    let kicad = kicad();
    let library = kicad.library_and_own();
    let halves: [Pairs<'_>; 2] = [
        &[("IN+", "3"), ("IN-", "2"), ("V+", "8"), ("V-", "4"), ("OUT", "1")],
        &[("IN+", "5"), ("IN-", "6"), ("V+", "8"), ("V-", "4"), ("OUT", "7")],
    ];
    let transistor_pins: Pairs<'_> = &[("C", "2"), ("B", "1"), ("E", "3")];
    let added = [
        (called("BAT54 / fast", diode()), of_diode("Fast *", FAST)),
        (called("Any", transistor()), model("NPN transistor", Behavior::Generic(read(NPN)), &[transistor_pins])),
        (called("Red", diode()), model("Red LED", from_values("led"), &[&[("A", "2"), ("K", "1")]])),
        (called("Double", double_op_amp()), model("Usual amplifier", from_values("op amp"), &halves)),
    ];
    for (symbol, model) in &added {
        add(&library, symbol, Some(model), false).unwrap();
    }
    add(&library, &called("Plain", diode()), None, false).unwrap();

    let elsewhere = PartLibrary::new(Places { own: Some(own(&kicad)), ..places(&kicad.packed()) });
    for library in [&library, &elsewhere] {
        for (symbol, model) in &added {
            assert_eq!(found(library, &symbol.name), Some(about(model)));
        }
        assert_eq!(found(library, "Plain"), None);
        assert_eq!(library.own().skipped, []);
    }

    // KiCad looks for a file with a shorter path in the folder of the project.
    let text = fs::read_to_string(own(&kicad).join("Own.kicad_symdir/Red.kicad_sym")).unwrap();
    let path = text.split_once("\"Sim.Library\" \"").unwrap().1.split('"').next().unwrap();
    assert_eq!((Path::new(path), path.contains('\\')), (&*own(&kicad).join("Own.models/Red.lib"), false));
}

#[test]
fn t_lib_21_a_model_is_replaced_together_with_its_symbol() {
    let kicad = kicad();
    let library = kicad.library_and_own();
    let [shunt, other] = ["Shunt", "Other"].map(|name| called(name, diode()));
    let [first, second] = [FAST, SLOW].map(|text| of_diode("The same name", text));
    add(&library, &shunt, Some(&first), false).unwrap();
    add(&library, &other, Some(&first), false).unwrap();

    let refused = Err(LibraryError::Exists { name: LibraryRef::own("Shunt") });
    assert_eq!(add(&library, &shunt, Some(&second), false), refused);
    assert_eq!(found(&library, "Shunt"), Some(about(&first)));

    add(&library, &shunt, Some(&second), true).unwrap();
    let Some((_, Behavior::File(text), _)) = found(&library, "Shunt") else { panic!("it has no model") };
    assert_eq!(text.lines[..3], [".subckt FAST_2 A K", "D1 A K FAST", SLOW]);
    assert_eq!(found(&library, "Other"), Some(about(&first)));

    add(&library, &shunt, None, true).unwrap();
    assert_eq!(found(&library, "Shunt"), None);
    let files = fs::read_dir(own(&kicad).join("Own.models")).unwrap();
    let mut names: Vec<_> = files.map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
    names.sort();
    assert_eq!(names, ["Other.lib", "Shunt.lib"], "nothing is left that is not finished");
}

/// KiCad's simulator gets the files of all symbols in a schematic, and takes a part for another one of the same name.
#[test]
fn t_lib_21_only_the_same_model_has_the_same_names() {
    let kicad = kicad();
    let library = kicad.library_and_own();
    let nested = |size: &str| {
        let text =
            format!(".subckt AMP a b\nX1 a m HALF\nX2 m b half\n.ends\n.subckt HALF a b\nR1 a b {size}\n.ends\n");
        model("Amp", Behavior::File(read(&text)), &[&[("a", "1"), ("b", "2")]])
    };
    for (name, size) in [("First", "1k"), ("Second", "2k"), ("Third", "1k")] {
        add(&library, &called(name, diode()), Some(&nested(size)), false).unwrap();
    }
    assert_eq!(parts(&kicad, "First"), ["AMP", "HALF"]);
    assert_eq!(parts(&kicad, "Second"), ["AMP_2", "HALF_2"]);
    assert_eq!(parts(&kicad, "Third"), ["AMP", "HALF"]);
    assert_eq!(found(&library, "Third"), found(&library, "First"));

    // The file that is replaced does not count.
    add(&library, &called("Second", diode()), Some(&nested("2k")), true).unwrap();
    assert_eq!(parts(&kicad, "Second"), ["AMP_2", "HALF_2"]);
}

#[test]
fn t_lib_21_symbols_get_only_files_that_lie_in_the_library() {
    let kicad = kicad();
    kicad.write("own/models/mine.lib", FAST);
    kicad.write("own/Own.models/mine.lib", FAST);
    kicad.write("secret.lib", FAST);
    let paths = [
        ("Relative", "models/mine.lib", None),
        // The library was somewhere else before. Nobody asks that computer.
        ("Moved", "D:/elsewhere/Own.models/mine.lib", None),
        ("Remote", r"\\\\server\\share\\Own.models\\mine.lib", None),
        ("Above", "../secret.lib", Some("secret.lib: it lies outside of your library")),
        ("Absolute", "C:/Windows/win.ini", Some("win.ini: it lies outside of your library")),
        ("Drive", "C:mine.lib", Some("C:mine.lib: it lies outside of your library")),
        ("Server", r"\\\\server\\share\\mine.lib", Some("mine.lib: it lies outside of your library")),
        ("Gone", "Own.models/gone.lib", Some("gone.lib: your library does not have it")),
        ("Folder", "Own.models", Some("Own.models: it is not a file of at most 200 MB")),
    ];
    for (name, path, _) in paths {
        let fields: Pairs<'_> =
            &[("Value", name), ("Sim.Library", path), ("Sim.Name", "FAST"), ("Sim.Pins", "1=K 2=A")];
        kicad.write(
            &format!("own/Mine.kicad_symdir/{name}.kicad_sym"),
            &symbols_file(&symbol(name, "", fields, &["1", "2"])),
        );
    }
    let library = kicad.library_and_own();
    for (name, _, refused) in paths {
        let PartSimulation { model, left_out } = library.simulation(&LibraryRef::new("Mine", name)).unwrap();
        let expected: Vec<_> = refused.map(|reason| format!("simulation models: {reason}")).into_iter().collect();
        let lost: Vec<_> = left_out.into_iter().map(|lost| lost.what).collect();
        assert_eq!((model.is_some(), lost), (refused.is_none(), expected), "{name}");
    }
}

#[test]
fn t_lib_21_a_model_that_cannot_be_written_keeps_its_symbol_out() {
    let kicad = kicad();
    let library = kicad.library_and_own();
    let wrong = model("Fast", Behavior::File(read(FAST)), &[&[("A", "2"), ("GATE", "1")]]);
    let reason = "simulation models: Fast: it has no pin `GATE`".to_owned();
    let refused = Err(LibraryError::NotWritten { name: LibraryRef::own("D"), reason });
    assert_eq!(add(&library, &called("D", diode()), Some(&wrong), false), refused);
    kicad.write("own/Own.models", "a file where the folder has to be");
    let sound = of_diode("Fast", FAST);
    let refused = add(&library, &called("D", diode()), Some(&sound), false).unwrap_err();
    assert!(matches!(refused, LibraryError::NotWritten { .. }), "{refused}");
    assert!(library.symbol(&LibraryRef::own("D")).is_err());
}
