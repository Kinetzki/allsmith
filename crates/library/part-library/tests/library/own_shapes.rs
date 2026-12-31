//! T-LIB-28: footprints of the own library whose 3D shapes came from files.

use std::{collections::BTreeMap, fs, path::PathBuf};

use allsmith_electronics_model::{
    Angle, ComponentModel, Footprint, FootprintId, Length, LibraryRef, ShapeOrigin, ShapePlace,
};
use allsmith_part_library::{Library, LibraryError, OwnPart, PartLibrary, PartSource, Places};

use crate::{
    own::kicad,
    support::{Kicad, footprint, places},
};

const SWITCH: &[u8] = b"the shape of a switch";
const SOCKET: &[u8] = b"the shape of a socket";

struct Bench {
    kicad: Kicad,
    library: PartLibrary,
}

impl Bench {
    fn new() -> Self {
        let kicad = kicad();
        let library = kicad.library_and_own();
        Self { kicad, library }
    }

    fn own(&self) -> PathBuf {
        self.kicad.packed().with_file_name("own")
    }

    /// A footprint with one of KiCad's shapes between those of these files. Each has a place of its own.
    fn part(&self, name: &str, files: &[(&str, &str)]) -> Footprint {
        let from_file = |(index, (copy, file)): (usize, &(&str, &str))| {
            let origin = ShapeOrigin::File { source: format!("shop {index}"), license: "CC0".into() };
            let shape = ComponentModel { copy: Some((*copy).into()), ..ComponentModel::new(*file) };
            let offset = [Length::from_um(1_500), Length::ZERO, Length::from_um(-250 * index as i64)];
            let rotation = [Angle::from_degrees(90), Angle::ZERO, Angle::ZERO];
            ComponentModel {
                origin: Some(origin),
                ..shape.placed(&ShapePlace { offset, rotation, ..ShapePlace::default() })
            }
        };
        let mut models: Vec<_> = files.iter().enumerate().map(from_file).collect();
        models.insert(models.len().min(1), ComponentModel::new("Parts.3dshapes/R_0603.step"));
        let pads = self.library.footprint(&"Parts:R_0603".parse().unwrap()).unwrap();
        Footprint { name: name.into(), models, ..pads }
    }

    fn add(&self, part: &Footprint, shapes: &[(&str, &[u8])], replace: bool) -> Result<LibraryRef, LibraryError> {
        let shapes: BTreeMap<_, _> = shapes.iter().map(|(copy, file)| ((*copy).to_owned(), file.to_vec())).collect();
        self.library.add(OwnPart::Footprint { footprint: part, shapes: &shapes }, replace)
    }

    /// The files with shapes, in the order of their names.
    fn files(&self) -> Vec<String> {
        let Ok(files) = fs::read_dir(self.own().join("Own.3dshapes")) else { return Vec::new() };
        let mut names: Vec<_> = files.map(|file| file.unwrap().file_name().into_string().unwrap()).collect();
        names.sort();
        names
    }
}

/// What a project gets: without copies, and with the names that the files have in the library.
fn as_read(part: &Footprint, files: &[&str]) -> Footprint {
    let mut files = files.iter();
    let mut models = part.models.clone();
    for model in models.iter_mut().filter(|model| model.is_from_file()) {
        (model.file, model.copy) = ((*files.next().unwrap()).to_owned(), None);
    }
    let (id, source) = (FootprintId::new(), Some(LibraryRef::own(&part.name)));
    Footprint { id, source, models, ..part.clone() }
}

fn assert_same(found: Footprint, expected: &Footprint) {
    assert_eq!(Footprint { id: expected.id, ..found }, *expected);
}

/// What is in the files of its shapes that are not KiCad's.
fn contents(library: &PartLibrary, name: &LibraryRef) -> Vec<Vec<u8>> {
    let part = library.footprint(name).unwrap();
    let shapes = part.models.iter().filter(|shape| shape.is_from_file());
    shapes.map(|shape| library.shape_from_file(name, shape).unwrap()).collect()
}

#[test]
fn t_lib_28_a_shape_from_a_file_stays_with_its_footprint() {
    let bench = Bench::new();
    let part = bench.part("Switch", &[("a", "switch.step"), ("b", "socket.stp")]);
    let name = bench.add(&part, &[("a", SWITCH), ("b", SOCKET)], false).unwrap();
    assert_eq!(bench.files(), ["socket.stp", "switch.step"]);
    let expected = as_read(&part, &["switch.step", "socket.stp"]);
    assert_same(bench.library.footprint(&name).unwrap(), &expected);
    assert_eq!(contents(&bench.library, &name), [SWITCH, SOCKET]);

    // KiCad looks for a file with a shorter path in the folder of the project.
    let text = fs::read_to_string(bench.own().join("Own.pretty/Switch.kicad_mod")).unwrap();
    let folder = bench.own().join("Own.3dshapes").display().to_string().replace('\\', "/");
    assert!(text.contains(&format!("(model \"{folder}/switch.step\"")), "{text}");

    let moved = bench.own().with_file_name("moved");
    fs::rename(bench.own(), &moved).unwrap();
    let library = PartLibrary::new(Places { own: Some(moved), ..places(&bench.kicad.packed()) });
    assert_same(library.footprint(&name).unwrap(), &expected);
    assert_eq!(contents(&library, &name), [SWITCH, SOCKET]);
    assert_eq!(library.own().skipped, []);
}

#[test]
fn t_lib_28_no_file_is_overwritten_and_none_lies_there_twice() {
    let bench = Bench::new();
    let [first, second, third] = ["First", "Second", "Third"].map(|name| bench.part(name, &[("a", "switch.step")]));
    bench.add(&first, &[("a", SWITCH)], false).unwrap();
    bench.add(&second, &[("a", SWITCH)], false).unwrap();
    assert_eq!(bench.files(), ["switch.step"]);
    let name = bench.add(&third, &[("a", SOCKET)], false).unwrap();
    assert_eq!(bench.files(), ["switch.step", "switch_2.step"]);
    assert_same(bench.library.footprint(&name).unwrap(), &as_read(&third, &["switch_2.step"]));
    assert_eq!(contents(&bench.library, &name), [SOCKET]);

    let twice = bench.part("Twice", &[("a", "pin.step"), ("b", "pin.step"), ("a", "pin.step")]);
    let name = bench.add(&twice, &[("a", SWITCH), ("b", SOCKET)], false).unwrap();
    assert_eq!(bench.files(), ["pin.step", "pin_2.step", "switch.step", "switch_2.step"]);
    assert_eq!(contents(&bench.library, &name), [SWITCH, SOCKET, SWITCH]);
}

#[test]
fn t_lib_28_a_footprint_that_is_there_is_replaced_only_when_asked() {
    let bench = Bench::new();
    let part = bench.part("Switch", &[("a", "switch.step")]);
    let name = bench.add(&part, &[("a", SWITCH)], false).unwrap();
    let other = bench.part("Switch", &[("b", "socket.step")]);
    assert_eq!(bench.add(&other, &[("b", SOCKET)], false), Err(LibraryError::Exists { name: name.clone() }));
    assert_eq!(
        (bench.files(), contents(&bench.library, &name)),
        (vec!["switch.step".to_owned()], vec![SWITCH.to_vec()])
    );

    bench.add(&other, &[("b", SOCKET)], true).unwrap();
    assert_same(bench.library.footprint(&name).unwrap(), &as_read(&other, &["socket.step"]));
    assert_eq!(bench.files(), ["socket.step", "switch.step"], "boards of KiCad can name the old one");
}

#[test]
fn t_lib_28_when_the_disk_fails_nothing_stays() {
    let bench = Bench::new();
    let part = bench.part("Switch", &[("a", "switch.step"), ("b", "socket.step")]);
    let add = || bench.add(&part, &[("a", SWITCH), ("b", SOCKET)], false);
    bench.kicad.write("own/Own.pretty", "a file where the folder has to be");
    assert!(matches!(add(), Err(LibraryError::NotWritten { .. })));
    assert_eq!(bench.files(), Vec::<String>::new());

    fs::remove_file(bench.own().join("Own.pretty")).unwrap();
    fs::remove_dir(bench.own().join("Own.3dshapes")).unwrap();
    bench.kicad.write("own/Own.3dshapes", "a file where the folder has to be");
    assert!(matches!(add(), Err(LibraryError::NotWritten { .. })));
    assert!(!bench.own().join("Own.pretty").exists());
}

#[test]
fn t_lib_28_footprints_get_only_files_that_lie_in_the_library() {
    let bench = Bench::new();
    for file in ["own/Mine.3dshapes/part.step", "own/Own.3dshapes/part.step", "part.step"] {
        bench.kicad.write(file, "a shape");
    }
    let inside = bench.own().join("Mine.3dshapes/part.step").display().to_string().replace('\\', "/");
    let paths = [
        ("Whole", &*inside, true),
        // The library was somewhere else before. Nobody asks that computer.
        ("Moved", "D:/elsewhere/Own.3dshapes/part.step", true),
        ("Remote", "//server/share/Own.3dshapes/part.step", true),
        ("Above", "../part.step", false),
        ("Server", "//server/share/part.step", false),
        ("Project", "${KIPRJMOD}/part.step", false),
        ("Gone", "D:/elsewhere/Own.3dshapes/gone.step", false),
        ("Folder", "D:/elsewhere/Own.3dshapes", false),
        ("Stream", "D:/elsewhere/Own.3dshapes/part.step:other", false),
    ];
    for (name, path, _) in paths {
        let model = format!("(model \"{path}\" (offset (xyz 0 0 1))))");
        let text = footprint(name, "", &["1"]);
        let text = text.strip_suffix(')').unwrap();
        bench.kicad.write(&format!("own/Mine.pretty/{name}.kicad_mod"), &format!("{text}{model}"));
    }
    for (name, _, is_found) in paths {
        let name = LibraryRef::new("Mine", name);
        assert_eq!(contents(&bench.library, &name).len(), usize::from(is_found), "{name}");
    }
    assert_eq!(bench.library.own().skipped, []);
}
