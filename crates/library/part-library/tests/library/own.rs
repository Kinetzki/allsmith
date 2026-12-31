//! The user's own library beside the one that ships with allsmith.

use std::{collections::BTreeMap, fs, path::Path};

use allsmith_electronics_model::{Footprint, LibraryRef, Symbol};
use allsmith_part_library::{Folders, Library, LibraryError, OwnPart, PartKind, PartLibrary, PartSource, Places};

use crate::support::{Kicad, find, footprint, names, symbol, symbols_file};

pub fn kicad() -> Kicad {
    let kicad = Kicad::new();
    kicad.write("symbols/Device.kicad_sym", &symbols_file(&symbol("R", "Resistor", "", &["1", "2"])));
    kicad.write("footprints/Parts.pretty/R_0603.kicad_mod", &footprint("R_0603", "Resistor", &["1", "2"]));
    kicad
}

fn skipped(library: &PartLibrary) -> Vec<(String, String)> {
    library.own().skipped.into_iter().map(|file| (file.file.replace('\\', "/"), file.reason)).collect()
}

fn own_symbol(name: &str) -> String {
    symbols_file(&symbol(name, "Resistor of mine", "special", &["1", "2", "3"]))
}

#[test]
fn own_parts_are_found_and_used_like_those_of_kicad() {
    let kicad = kicad();
    kicad.write("own/Own.kicad_symdir/Shunt.kicad_sym", &own_symbol("Shunt"));
    kicad.write("own/Own.pretty/Shunt.kicad_mod", &footprint("other", "For shunts", &["1", "2", ""]));
    kicad.write("own/Bits.kicad_sym", &symbols_file(&symbol("A", "", "", &[])));
    let library = kicad.library_and_own();
    assert_eq!(names(&find(&library, PartKind::Symbol, "resistor", 0)), ["Device:R", "Own:Shunt"]);
    assert_eq!(names(&find(&library, PartKind::Symbol, "special", 0)), ["Own:Shunt"]);
    let page = find(&library, PartKind::Footprint, "", 0);
    assert_eq!((names(&page), page.total), (vec!["Own:Shunt".to_owned(), "Parts:R_0603".to_owned()], 2));
    assert_eq!(page.entries[0].pins, 2);

    let name = LibraryRef::own("Shunt");
    let (symbol, footprint) = (library.symbol(&name).unwrap(), library.footprint(&name).unwrap());
    assert_eq!((symbol.source, symbol.name.as_str()), (Some(name.clone()), "Shunt"));
    assert_eq!((footprint.source, footprint.name.as_str()), (Some(name.clone()), "Shunt"), "called like its file");
    assert_ne!(library.symbol(&name).unwrap().id, symbol.id, "every copy is a new one");
    assert!(library.symbol(&"Bits:A".parse().unwrap()).is_ok());
    assert!(matches!(library.symbol(&LibraryRef::own("X")), Err(LibraryError::NotFound { .. })));
    assert_eq!(skipped(&library), []);
}

#[test]
fn t_lib_04_a_file_that_cannot_be_read_is_listed_and_does_not_hide_the_others() {
    let kicad = kicad();
    kicad.write("own/Own.kicad_symdir/Good.kicad_sym", &own_symbol("Good"));
    kicad.write("own/Own.kicad_symdir/Damaged.kicad_sym", "(kicad_symbol_lib (version 20251024)");
    kicad.write("own/Own.kicad_symdir/Notes.txt", "none of our business");
    kicad.write("own/Own.pretty/Good.kicad_mod", &footprint("Good", "", &["1"]));
    kicad.write("own/Own.pretty/Old.kicad_mod", &footprint("Old", "", &["1"]).replace("20260206", "20221018"));
    kicad.write("own/Own.pretty/Symbol.kicad_mod", &own_symbol("Symbol"));
    let library = kicad.library_and_own();
    fs::write(kicad.packed().with_file_name("own").join("Own.pretty").join("Binary.kicad_mod"), [0xff, 0xfe]).unwrap();
    assert_eq!(names(&find(&library, PartKind::Symbol, "own", 0)), ["Own:Good"]);
    assert_eq!(names(&find(&library, PartKind::Footprint, "own", 0)), ["Own:Good"]);

    let skipped = skipped(&library);
    let files: Vec<&str> = skipped.iter().map(|(file, _)| file.as_str()).collect();
    let expected = [
        "Own.kicad_symdir/Damaged.kicad_sym",
        "Own.pretty/Binary.kicad_mod",
        "Own.pretty/Old.kicad_mod",
        "Own.pretty/Symbol.kicad_mod",
    ];
    assert_eq!(files, expected);
    assert!(skipped[2].1.contains("7 or older"), "{}", skipped[2].1);
    assert!(skipped.iter().all(|(_, reason)| !reason.is_empty()));
}

#[test]
fn a_name_never_means_two_parts() {
    let kicad = kicad();
    kicad.write("own/Device.kicad_sym", &own_symbol("R"));
    kicad.write("own/Mine.kicad_sym", &own_symbol("One"));
    kicad.write("own/Mine.kicad_symdir/Two.kicad_sym", &own_symbol("Two"));
    // The names of symbols and footprints have nothing to do with each other.
    kicad.write("own/Device.pretty/R.kicad_mod", &footprint("R", "", &["1"]));
    let library = kicad.library_and_own();
    assert_eq!(library.symbol(&"Device:R".parse().unwrap()).unwrap().description, "Resistor");
    assert!(library.footprint(&"Device:R".parse().unwrap()).is_ok());
    assert_eq!(names(&find(&library, PartKind::Symbol, "", 0)), ["Mine:One", "Device:R"]);
    let expected = [
        ("Device.kicad_sym", "the library that comes with allsmith has the same name"),
        ("Mine.kicad_symdir", "another library here has the same name"),
    ];
    assert_eq!(skipped(&library), expected.map(|(file, reason)| (file.to_owned(), reason.to_owned())));
}

#[test]
fn what_changes_in_the_folder_is_noticed() {
    let kicad = kicad();
    let library = kicad.library_and_own();
    let own = |library: &PartLibrary| names(&find(library, PartKind::Symbol, "own", 0));
    assert_eq!((own(&library), skipped(&library)), (Vec::new(), Vec::new()), "there is no folder yet");
    kicad.write("own/Own.kicad_symdir/A.kicad_sym", &own_symbol("A"));
    assert_eq!(own(&library), ["Own:A"]);
    kicad.write("own/Own.kicad_symdir/A.kicad_sym", &own_symbol("Longer"));
    assert_eq!(own(&library), ["Own:Longer"]);
    fs::remove_file(kicad.packed().with_file_name("own").join("Own.kicad_symdir").join("A.kicad_sym")).unwrap();
    assert_eq!(own(&library), Vec::<String>::new());
}

#[test]
fn another_folder_can_be_chosen_while_the_library_is_in_use() {
    let kicad = kicad();
    kicad.write("own/Own.kicad_symdir/A.kicad_sym", &own_symbol("A"));
    kicad.write("other/Own.kicad_symdir/B.kicad_sym", &own_symbol("B"));
    kicad.write("other/Shapes.3dshapes/B.step", "a shape");
    let library = kicad.library_and_own();
    assert!(library.own().exists);
    let other = kicad.packed().with_file_name("other");
    library.look_in(&Folders { library: Some(other.clone()), shapes: Some(other.clone()) });
    assert_eq!(names(&find(&library, PartKind::Symbol, "own", 0)), ["Own:B"]);
    assert_eq!(library.own().folder, Some(other.display().to_string()));
    assert_eq!(library.shape("Shapes.3dshapes/B.step").unwrap(), b"a shape");
    library.look_in(&Folders { library: Some(other.join("nothing")), ..Folders::default() });
    assert!(!library.own().exists);
    assert_eq!(names(&find(&library, PartKind::Symbol, "own", 0)), Vec::<String>::new());
}

#[test]
fn without_the_shipped_library_the_own_one_still_works() {
    let kicad = kicad();
    kicad.write("own/Own.kicad_symdir/A.kicad_sym", &own_symbol("A"));
    let library = kicad.library_and_own();
    fs::remove_file(kicad.packed()).unwrap();
    assert!(library.symbol(&LibraryRef::own("A")).is_ok());
    assert!(matches!(library.symbol(&"Device:R".parse().unwrap()), Err(LibraryError::Unavailable { .. })));
}

#[test]
fn t_lib_03_a_part_that_is_added_is_a_file_of_kicad_and_is_found_from_then_on() {
    let kicad = kicad();
    let library = kicad.library_and_own();
    let resistor = library.symbol(&"Device:R".parse().unwrap()).unwrap();
    let mine = Symbol { name: "Shunt 1/2 W".into(), description: "Mine".into(), ..resistor };
    let name = library.add(OwnPart::Symbol { symbol: &mine, model: None }, false).unwrap();
    assert_eq!(name, LibraryRef::own("Shunt 1/2 W"));
    let read = library.symbol(&name).unwrap();
    assert_eq!((read.description.as_str(), read.pins().count()), ("Mine", 2));
    assert_eq!(names(&find(&library, PartKind::Symbol, "shunt", 0)), ["Own:Shunt 1/2 W"]);

    let pads = library.footprint(&"Parts:R_0603".parse().unwrap()).unwrap();
    let name = library
        .add(
            OwnPart::Footprint { footprint: &Footprint { name: "Pads".into(), ..pads }, shapes: &BTreeMap::new() },
            false,
        )
        .unwrap();
    assert_eq!(library.footprint(&name).unwrap().pads.len(), 2);
    let state = library.own();
    let folder = Path::new(state.folder.as_ref().unwrap());
    assert!(folder.join("Own.pretty/Pads.kicad_mod").is_file());
    assert_eq!(fs::read_dir(folder.join("Own.kicad_symdir")).unwrap().count(), 1);
    assert_eq!(skipped(&library), []);
}

#[test]
fn t_lib_03_a_file_with_this_name_is_replaced_only_when_asked() {
    let kicad = kicad();
    let library = kicad.library_and_own();
    let symbol = |description: &str| Symbol {
        name: "Shunt".into(),
        description: description.into(),
        ..library.symbol(&"Device:R".parse().unwrap()).unwrap()
    };
    let add = |description: &str, replace: bool| {
        library.add(OwnPart::Symbol { symbol: &symbol(description), model: None }, replace)
    };
    let read = || library.symbol(&LibraryRef::own("Shunt")).unwrap().description;
    add("First", false).unwrap();
    assert_eq!(add("Second", false), Err(LibraryError::Exists { name: LibraryRef::own("Shunt") }));
    assert_eq!(read(), "First");
    add("Second and longer", true).unwrap();
    assert_eq!(read(), "Second and longer");
}

#[test]
fn a_part_that_cannot_be_written_is_refused_with_the_reason() {
    let kicad = kicad();
    kicad.write("own/Own.kicad_symdir", "a file where the folder has to be");
    let library = kicad.library_and_own();
    let resistor = library.symbol(&"Device:R".parse().unwrap()).unwrap();
    let part = OwnPart::Symbol { symbol: &resistor, model: None };
    let refused = library.add(part, true).unwrap_err();
    assert!(matches!(&refused, LibraryError::NotWritten { reason, .. } if !reason.is_empty()), "{refused}");
    let nowhere = PartLibrary::new(Places { own: None, ..crate::support::places(&kicad.packed()) });
    assert_eq!(nowhere.add(part, false), Err(LibraryError::NoFolder));
}
