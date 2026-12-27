//! Whole projects of KiCad, with files that name each other.

use std::collections::BTreeMap;

use allsmith_electronics_model::{Circuit, LibraryRef};
use allsmith_kicad_format::{
    Difference, KicadError, KicadProject, LeftOut, ProjectError, Property, Reading, read_project,
    testing::{BLINKER, no_models},
};

struct Folder(BTreeMap<String, Vec<u8>>);

impl Folder {
    fn blinker() -> Self {
        Self(BLINKER.map(|(path, text)| (path.to_owned(), text.as_bytes().to_vec())).into())
    }

    fn without(mut self, paths: &[&str]) -> Self {
        for path in paths {
            assert!(self.0.remove(*path).is_some(), "{path}");
        }
        self
    }

    fn with(mut self, path: &str, content: impl Into<Vec<u8>>) -> Self {
        self.0.insert(path.to_owned(), content.into());
        self
    }

    fn open(&self, name: &str) -> Result<Reading<KicadProject>, ProjectError<String>> {
        read_project(name, &|path| Ok(self.0.get(path).cloned()), &no_models)
    }
}

fn references(circuit: &Circuit) -> Vec<&str> {
    let mut references: Vec<_> = circuit.components.iter().map(|component| component.reference.as_str()).collect();
    references.sort_unstable();
    references
}

fn pages(project: &KicadProject) -> usize {
    project.circuit.as_ref().map_or(0, |circuit| circuit.pages.len())
}

#[test]
fn t_kicad_09_a_schematic_and_a_board_that_differ_become_one_project_with_a_list() {
    let Reading { item: project, left_out } = Folder::blinker().open("blinker").unwrap();
    let (circuit, board) = (project.circuit.as_ref().unwrap(), project.board.as_ref().unwrap());
    assert_eq!((references(circuit), circuit.pages.len()), (vec!["C1", "D1", "R1"], 2));
    assert_eq!((board.circuit, board.placements.len(), board.loose.len()), (Some(circuit.id), 2, 1));

    let component = |reference| circuit.components.iter().find(|item| item.reference == reference).unwrap();
    let [r1, d1, c1] = ["R1", "D1", "C1"].map(component);
    assert_eq!(r1.value, "330");
    let expected = [
        Difference::OnlyOnBoard { reference: "H1".into() },
        Difference::Property {
            reference: "R1".into(),
            property: Property::Value,
            circuit: "330".into(),
            board: "10k".into(),
        },
        Difference::OnlyInCircuit { reference: "C1".into() },
    ];
    let mut differences = project.differences.clone();
    differences.sort_by_key(|found| expected.iter().position(|known| known == found));
    assert_eq!(differences, expected);
    // The session compares the nets, once both sides use the same names.
    let nets = [("1".to_owned(), None), ("2".to_owned(), Some("LED".into()))];
    assert_eq!(project.pads[&d1.id], BTreeMap::from(nets));
    let wanted = LibraryRef::new("Capacitor_SMD", "C_0603_1608Metric");
    assert_eq!(project.wanted, BTreeMap::from([(c1.id, wanted)]));

    let rule = LeftOut { file: "blinker.kicad_dru".into(), what: "own rules".into(), count: 1, line: 3 };
    assert_eq!(left_out[0], rule);
    let others: Vec<_> = left_out[1..].iter().map(|entry| (&*entry.file, &*entry.what, entry.count)).collect();
    let expected = [
        ("blinker.kicad_sch", "directions of labels", 1),
        ("sheets/supply.kicad_sch", "directions of labels", 1),
        ("blinker.kicad_sch", "second names of nets", 1),
        ("sheets/supply.kicad_sch", "second names of nets", 1),
    ];
    assert_eq!(others, expected, "the supply is called VOUT where it leaves its sheet");
}

/// The capacitor is not on the board. Its footprint comes from the library that is called like the project.
#[test]
fn t_kicad_05_footprints_that_are_not_on_the_board_come_from_the_own_library() {
    const FILE: &str = "blinker.pretty/C_0603_1608Metric.kicad_mod";
    const FOOTPRINT: &str = r#"(footprint "C_0603_1608Metric" (version 20260206) (generator "pcbnew") (layer "F.Cu")
        (pad "1" smd rect (at 0 0) (size 1 1) (layers "F.Cu")))"#;
    let open = |folder: Folder| {
        let project = folder.open("blinker").unwrap().item;
        let components = &project.circuit.as_ref().unwrap().components;
        let footprint = components.iter().find(|item| item.reference == "C1").unwrap().footprint;
        let found = project.footprints.iter().find(|item| Some(item.id) == footprint);
        (found.map(|found| (found.name.clone(), found.pads.len())), project.wanted.len())
    };
    let elsewhere = || Folder::blinker().with(FILE, FOOTPRINT);
    assert_eq!(open(elsewhere()), (None, 1), "it belongs to a library of KiCad");

    let sheet = String::from_utf8(Folder::blinker().0["sheets/supply.kicad_sch"].clone()).unwrap();
    let sheet = sheet.replace("\"Capacitor_SMD:C_", "\"blinker:C_");
    let own = |folder: Folder| folder.with("sheets/supply.kicad_sch", sheet.clone());
    assert_eq!(open(own(elsewhere())), (Some(("C_0603_1608Metric".to_owned(), 1)), 0));
    assert_eq!(open(own(Folder::blinker())), (None, 1), "the library is missing");
    assert_eq!(open(own(Folder::blinker().with(FILE, "(footprint"))), (None, 1), "nobody can read it");
}

#[test]
fn net_classes_of_the_project_come_with_the_board() {
    let project = Folder::blinker().open("blinker").unwrap().item;
    let rules = project.board.unwrap().rules;
    assert_eq!(rules.default.track_width.mm(), 0.2);
    let class = &rules.classes[0];
    assert_eq!((class.name.as_str(), class.class.track_width.mm()), ("Supply", 0.4));
    let nets: Vec<_> = class.nets.iter().map(|net| net.as_str()).collect();
    assert_eq!(nets, ["+3V3", "GND"]);

    let lost = |folder: Folder| {
        let entry =
            folder.open("blinker").unwrap().left_out.into_iter().find(|entry| entry.what.contains("net classes"));
        entry.map(|entry| (entry.file, entry.count))
    };
    assert_eq!(lost(Folder::blinker()), None);
    assert_eq!(lost(Folder::blinker().without(&["blinker.kicad_pcb"])), Some(("blinker.kicad_pro".into(), 1)));
}

#[test]
fn a_missing_sheet_is_listed_where_it_is_named() {
    let folder = Folder::blinker().without(&["sheets/supply.kicad_sch"]);
    let Reading { item: project, left_out } = folder.open("blinker").unwrap();
    assert_eq!(references(project.circuit.as_ref().unwrap()), ["D1", "R1"]);
    let missing = left_out.iter().find(|entry| entry.what.contains("sheets/supply.kicad_sch")).unwrap();
    let text = BLINKER.iter().find(|(path, _)| *path == "blinker.kicad_sch").unwrap().1;
    let line = 1 + text.lines().position(|line| line.trim() == "(sheet").unwrap() as u32;
    assert_eq!((missing.file.as_str(), missing.count), ("blinker.kicad_sch", 1));
    assert!((line..line + 40).contains(&missing.line), "{} is not in the sheet at {line}", missing.line);
}

#[test]
fn one_of_schematic_and_board_is_enough() {
    let sheets = ["blinker.kicad_sch", "sheets/supply.kicad_sch"];
    let board = Folder::blinker().without(&sheets).open("blinker").unwrap().item;
    assert_eq!((board.circuit.is_none(), board.board.unwrap().loose.len()), (true, 3));
    let circuit = Folder::blinker().without(&["blinker.kicad_pcb"]).open("blinker").unwrap().item;
    assert_eq!((pages(&circuit), circuit.board.is_none(), circuit.wanted.len()), (2, true, 3));
    let neither = Folder::blinker().without(&sheets).without(&["blinker.kicad_pcb"]).open("blinker");
    assert_eq!(neither, Err(ProjectError::Empty("blinker".into())));
}

#[test]
fn a_project_needs_no_settings_and_can_have_been_renamed() {
    let folder = Folder::blinker().without(&["blinker.kicad_pro", "blinker.kicad_dru"]);
    let project = folder.open("blinker").unwrap().item;
    assert_eq!((pages(&project), project.board.unwrap().rules.classes.len()), (2, 0));

    let top =
        r#"{ "schematic": { "top_level_sheets": [{ "name": "Old", "filename": "old.kicad_sch", "uuid": "" }] } }"#;
    let renamed = Folder::blinker().with("blinker.kicad_pro", top).open("blinker").unwrap().item;
    assert_eq!(pages(&renamed), 2);
}

#[test]
fn trouble_with_a_file_stops_everything() {
    let schematic = BLINKER.iter().find(|(path, _)| *path == "blinker.kicad_sch").unwrap().1;
    let unreadable = |folder: Folder| match folder.open("blinker") {
        Err(ProjectError::Kicad(KicadError::Unreadable { file, line, .. })) => (file, line),
        other => panic!("{other:?}"),
    };
    let latin = [b"(kicad_sch\n\t(title \"".as_slice(), &[0xE4], b"\"))"].concat();
    let not_text = Folder::blinker().with("sheets/supply.kicad_sch", latin);
    assert_eq!(unreadable(not_text), ("sheets/supply.kicad_sch".to_owned(), 2));
    let half = &schematic[..schematic.len() / 2];
    assert_eq!(unreadable(Folder::blinker().with("blinker.kicad_sch", half)).0, "blinker.kicad_sch");

    let failing = |path: &str| match path {
        "blinker.kicad_pcb" => Err("the disk is gone"),
        _ => Ok(Folder::blinker().0.get(path).cloned()),
    };
    let failing = read_project("blinker", &failing, &no_models);
    assert_eq!(failing, Err(ProjectError::Files("the disk is gone")));
}

#[test]
fn a_sheet_that_is_used_twice_is_read_once() {
    let mut reads = Vec::new();
    let reads = std::sync::Mutex::new(&mut reads);
    let folder = Folder::blinker();
    let again = folder.0["blinker.kicad_sch"].clone();
    let text = String::from_utf8(again).unwrap();
    let (start, end) = (text.find("\t(sheet\n").unwrap(), text.find("\t(sheet_instances").unwrap());
    let sheet = &text[start..text[start..end].find("\n\t)\n").unwrap() + start + 4];
    let second = sheet.replace("0000000000bb", "0000000000bc").replace("\"Supply\"", "\"Supply 2\"");
    let folder = folder.with("blinker.kicad_sch", text.replace("\t(sheet_instances", &(second + "\t(sheet_instances")));
    let read = |path: &str| {
        reads.lock().unwrap().push(path.to_owned());
        Ok::<_, String>(folder.0.get(path).cloned())
    };
    let project = read_project("blinker", &read, &no_models).unwrap().item;
    assert_eq!(pages(&project), 3);
    let reads = reads.into_inner().unwrap();
    assert_eq!(reads.iter().filter(|path| *path == "sheets/supply.kicad_sch").count(), 1);
}
