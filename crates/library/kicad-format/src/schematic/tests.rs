//! What only the crate itself can see. `tests/kicad/schematics` has everything else.

use allsmith_electronics_model::{Angle, Horizontal, Point, TextPlace};

use super::{Schematic, SheetFile, assemble, beside};
use crate::{
    Source,
    settings::{Settings, TopSheet},
    testing::{BLINKER, no_models},
};

const TWO_UNITS: &str = "(lib_symbols (symbol \"T:A\" (symbol \"A_1_1\") (symbol \"A_2_1\")))";

/// The files of the project `test`, whose first sheet is `test.kicad_sch`.
fn schematic(files: &[(&str, &str)]) -> Schematic {
    let read = |file, text| SheetFile::read(Source { file, text }).unwrap().item;
    let files = files.iter().map(|(file, text)| ((*file).to_owned(), read(file, text))).collect();
    let top = TopSheet { name: "test".to_owned(), file: "test.kicad_sch".to_owned() };
    assemble("test", &[top], &files, &Settings::default(), None, &no_models).unwrap().item
}

fn blinker() -> Schematic {
    let text = |wanted: &str| BLINKER.into_iter().find(|(file, _)| *file == wanted).unwrap().1;
    let sheet = "sheets/supply.kicad_sch";
    schematic(&[("test.kicad_sch", text("blinker.kicad_sch")), (sheet, text(sheet))])
}

/// Each path with the reference of its component.
fn paths(Schematic { circuit, paths, .. }: &Schematic) -> Vec<(&str, &str)> {
    paths.iter().map(|(path, id)| (path.as_str(), circuit.component(*id).unwrap().reference.as_str())).collect()
}

/// The first two are what stands in the board of the sample.
#[test]
fn components_go_by_the_path_that_boards_write() {
    let expected = [
        ("/5b1f7d3e-0c55-4d0a-9a4e-000000000001", "R1"),
        ("/5b1f7d3e-0c55-4d0a-9a4e-000000000002", "D1"),
        ("/5b1f7d3e-0c55-4d0a-9a4e-0000000000bb/5b1f7d3e-0c55-4d0a-9a4e-000000000004", "C1"),
    ];
    assert_eq!(paths(&blinker()), expected);
}

#[test]
fn every_unit_on_every_sheet_has_a_path_of_its_own() {
    let sheet = |name: &str| {
        format!(
            "(sheet (uuid \"{name}\") (property \"Sheetname\" \"{name}\") (property \"Sheetfile\" \"sub.kicad_sch\"))"
        )
    };
    let first = format!("(kicad_sch (version 20260306) (uuid \"top\") {} {})", sheet("left"), sheet("right"));
    let unit = |id: &str, unit: u32| {
        format!(
            "(symbol (lib_id \"T:A\") (at 0 0 0) (unit {unit}) (uuid \"{id}\") (instances (project \"test\" \
             (path \"/top/left\" (reference \"U1\") (unit {unit})) (path \"/top/right\" (reference \"U2\") (unit {unit})))))"
        )
    };
    let sub = format!("(kicad_sch (version 20260306) {TWO_UNITS} {} {})", unit("a", 1), unit("b", 2));
    let schematic = schematic(&[("test.kicad_sch", &first), ("sub.kicad_sch", &sub)]);
    let expected = [("/left/a", "U1"), ("/left/b", "U1"), ("/right/a", "U2"), ("/right/b", "U2")];
    assert_eq!(paths(&schematic), expected);
}

#[test]
fn texts_are_seen_from_their_symbol() {
    let Schematic { circuit, .. } = blinker();
    let of = |reference: &str| circuit.by_reference(reference).unwrap().units[0];
    let seen = |place: TextPlace| (place.at, place.angle, place.style.horizontal);
    let upright = of("R1");
    assert_eq!(seen(upright.reference_text.unwrap()), (Point::um(2_540, 1_270), Angle::ZERO, Horizontal::Left));
    assert_eq!(seen(upright.value_text.unwrap()), (Point::um(2_540, -1_270), Angle::ZERO, Horizontal::Left));
    let turned = of("D1");
    assert_eq!(
        seen(turned.reference_text.unwrap()),
        (Point::um(1_270, -3_810), Angle::from_degrees(90), Horizontal::Right)
    );
    assert_eq!(
        seen(turned.value_text.unwrap()),
        (Point::um(-1_270, -3_810), Angle::from_degrees(90), Horizontal::Right)
    );
}

#[test]
fn texts_keep_their_places_however_the_symbol_is_turned() {
    for turn in ["0", "90", "180", "270"] {
        for mirror in ["", "(mirror x)", "(mirror y)"] {
            let text = format!(
                "(kicad_sch (version 20260306) {TWO_UNITS} (symbol (lib_id \"T:A\") (at 25.4 50.8 {turn}) {mirror} \
                 (property \"Reference\" \"U1\" (at 30.48 48.26 0)) (property \"Value\" \"x\" (at 27.94 55.88 0))))"
            );
            let Schematic { circuit, .. } = schematic(&[("test.kicad_sch", &text)]);
            let unit = circuit.components[0].units[0];
            let at = |place: Option<TextPlace>| unit.frame().point(place.unwrap().at);
            // The upper edge of the page lies at 209.55 mm.
            assert_eq!(at(unit.reference_text), Point::um(30_480, 161_290), "{turn} {mirror}");
            assert_eq!(at(unit.value_text), Point::um(27_940, 153_670), "{turn} {mirror}");
        }
    }
}

#[test]
fn sheets_are_looked_for_beside_the_file_that_names_them() {
    let cases = [
        ("a.kicad_sch", "b.kicad_sch", "b.kicad_sch"),
        ("sheets/a.kicad_sch", "b.kicad_sch", "sheets/b.kicad_sch"),
        ("sheets/a.kicad_sch", "../b.kicad_sch", "b.kicad_sch"),
        ("sheets/a.kicad_sch", ".\\more\\b.kicad_sch", "sheets/more/b.kicad_sch"),
        ("sheets/a.kicad_sch", "more/../b.kicad_sch", "sheets/b.kicad_sch"),
        ("sheets/a.kicad_sch", "../../../b.kicad_sch", "../../b.kicad_sch"),
        ("sheets/a.kicad_sch", "/b.kicad_sch", "/b.kicad_sch"),
        ("sheets/a.kicad_sch", "C:/b.kicad_sch", "C:/b.kicad_sch"),
        ("sheets/a.kicad_sch", "C:\\b.kicad_sch", "C:\\b.kicad_sch"),
        ("sheets/a.kicad_sch", "\\\\server\\b.kicad_sch", "\\\\server\\b.kicad_sch"),
    ];
    for (file, named, expected) in cases {
        assert_eq!(beside(file, named), expected, "{file}, {named}");
    }
}
