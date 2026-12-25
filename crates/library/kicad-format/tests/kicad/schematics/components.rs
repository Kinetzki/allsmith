//! What a schematic says about its components (T-KICAD-12), and which symbols are units of the same one.

use std::sync::Arc;

use allsmith_electronics_model::{Circuit, Component, Presence};

use super::support::{Files, PROJECT, circuit, files, path, read, sheet, summary};

const NEW_NUMBERS: &str = "references that were missing or taken and got a new number";

fn found<'c>(circuit: &'c Circuit, reference: &str) -> &'c Arc<Component> {
    circuit.components.iter().find(|component| component.reference == reference).unwrap()
}

/// Such as `U1 Dual 1,2`, with the units that stand on pages.
fn parts(files: &Files) -> Vec<String> {
    let project = read(files).unwrap().item;
    let shown = |component: &Arc<Component>| {
        let symbol = project.symbols.iter().find(|symbol| symbol.id == component.symbol).unwrap();
        let units: Vec<_> = component.units.iter().map(|unit| unit.unit.to_string()).collect();
        format!("{} {} {}", component.reference, symbol.name, units.join(","))
    };
    let mut parts: Vec<_> = project.circuit.unwrap().components.iter().map(shown).collect();
    parts.sort();
    parts
}

fn left_out(files: &Files) -> Vec<(String, u32)> {
    let left_out = read(files).unwrap().left_out;
    summary(&left_out).into_iter().map(|(what, count, _)| (what.to_owned(), count)).collect()
}

/// Whether it is fitted, on the board, in the bill of materials and in the placement list.
fn marks(component: &Component) -> [bool; 4] {
    let Presence { on_board, in_bill, in_placement } = component.presence;
    [component.fitted, on_board, in_bill, in_placement]
}

#[test]
fn t_kicad_12_every_mark_of_a_symbol_is_kept() {
    let cases = [
        ("", [true, true, true, true]),
        ("(dnp yes)", [false, true, true, true]),
        ("(on_board no)", [true, false, true, true]),
        ("(in_bom no)", [true, true, false, true]),
        ("(in_pos_files no)", [true, true, true, false]),
        ("(dnp no) (on_board yes) (in_bom yes) (in_pos_files yes)", [true, true, true, true]),
        ("(dnp yes) (on_board no) (in_bom no) (in_pos_files no)", [false, false, false, false]),
    ];
    for (written, expected) in cases {
        let circuit = circuit(&files([sheet(PROJECT).marked("R", "R1", (10, 10), written)]));
        assert_eq!(marks(&circuit.components[0]), expected, "{written}");
    }
}

/// KiCad has no mark for the placement list at sheets.
#[test]
fn t_kicad_12_marks_of_sheets_hold_for_everything_in_them() {
    let cases = [
        ("(dnp yes)", [false, true, true, true]),
        ("(on_board no)", [true, false, true, true]),
        ("(in_bom no)", [true, true, false, true]),
    ];
    for (written, expected) in cases {
        let mut files = files([
            sheet(PROJECT).part("R", "R1", (10, 10)).within("Outer", "outer", (40, 10), &[]),
            sheet("outer").part("R", "R2", (10, 10)).within("Inner", "inner", (40, 10), &[]),
            sheet("inner").part("R", "R3", (10, 10)).marked("R", "R4", (10, 20), "(in_pos_files no)"),
        ]);
        let first = files.get_mut("small.kicad_sch").unwrap();
        *first = first.replace("(size 12.70 25.40)", &format!("(size 12.70 25.40) {written}"));
        let circuit = circuit(&files);
        assert_eq!(marks(found(&circuit, "R1")), [true; 4], "{written}");
        assert_eq!(marks(found(&circuit, "R2")), expected, "{written}");
        assert_eq!(marks(found(&circuit, "R3")), expected, "{written}");
        assert_eq!(marks(found(&circuit, "R4")), [expected[0], expected[1], expected[2], false], "{written}");
    }
}

#[test]
fn t_kicad_12_what_is_no_part_is_on_no_list() {
    let circuit = circuit(&files([sheet(PROJECT).part("Logo", "#LOGO1", (10, 10))]));
    assert_eq!(marks(&circuit.components[0]), [true, false, false, false]);
}

#[test]
fn units_of_one_reference_are_one_component() {
    let one_sheet = files([sheet(PROJECT).part("Dual", "U1B", (10, 10)).part("Dual", "U1A", (10, 20))]);
    let circuit = circuit(&one_sheet);
    let places: Vec<_> = circuit.components[0].units.iter().map(|unit| (unit.unit, unit.at.mm()[1])).collect();
    assert_eq!((circuit.components.len(), places), (1, vec![(1, 184.15), (2, 196.85)]));
    let two_sheets = files([
        sheet(PROJECT).part("Dual", "U1A", (10, 10)).within("S", "sub", (40, 10), &[]),
        sheet("sub").part("Dual", "U1B", (10, 10)),
    ]);
    let circuit = self::circuit(&two_sheets);
    let on_pages: Vec<_> = circuit.components[0].units.iter().map(|unit| unit.page).collect();
    assert_eq!(on_pages, [circuit.pages[0].id, circuit.pages[1].id]);
}

/// What KiCad would call the same twice cannot stay so (A117). The first page has the first choice.
#[test]
fn references_that_are_missing_or_taken_get_a_free_number() {
    let cases = [
        (sheet(PROJECT).part("R", "R?", (10, 10)).part("R", "R1", (10, 20)), vec!["R1 R 1", "R2 R 1"], 1),
        (sheet(PROJECT).part("R", "R1", (10, 10)).part("R", "R1", (10, 20)), vec!["R1 R 1", "R2 R 1"], 1),
        (sheet(PROJECT).part("R", "R1", (10, 10)).part("R", "r1", (10, 20)), vec!["R1 R 1", "r2 R 1"], 1),
        (sheet(PROJECT).part("R", "X1", (10, 10)).part("Open", "X1", (10, 20)), vec!["X1 R 1", "X2 Open 1"], 1),
        (
            sheet(PROJECT).part("Dual", "U1A", (10, 10)).part("Dual", "U1A", (10, 20)).part("Dual", "U1B", (10, 30)),
            vec!["U1 Dual 1,2", "U2 Dual 1"],
            1,
        ),
        (
            sheet(PROJECT).part("R", "R?", (10, 10)).part("R", "R?", (10, 20)).part("R", "R2", (10, 30)),
            vec!["R1 R 1", "R2 R 1", "R3 R 1"],
            2,
        ),
    ];
    for (sheet, expected, count) in cases {
        let files = files([sheet]);
        assert_eq!(parts(&files), expected);
        assert_eq!(left_out(&files), [(NEW_NUMBERS.to_owned(), count)], "{expected:?}");
    }
    let on_two_pages = files([
        sheet(PROJECT).numbered("Second", "a", (40, 10), &[], ("", "3")).numbered(
            "First",
            "b",
            (60, 10),
            &[],
            ("", "2"),
        ),
        sheet("a").part("R", "R1", (10, 10)),
        sheet("b").part("R", "R1", (10, 10)),
    ]);
    let circuit = circuit(&on_two_pages);
    assert_eq!(found(&circuit, "R1").units[0].page, circuit.pages[1].id);
    assert_eq!((circuit.pages[1].name.as_str(), found(&circuit, "R2").units[0].page), ("First", circuit.pages[2].id));
}

/// A file can have been copied from another project, which then still stands in it.
#[test]
fn the_reference_is_the_one_of_this_sheet() {
    let one = |project: &str, path: &str, reference: &str| {
        format!("(project \"{project}\" (path \"{path}\" (reference \"{reference}\") (unit 1)))")
    };
    let here = path("");
    let cases = [
        (one("small", &here, "R5") + &one("small", "/1", "R6"), "R5"),
        (one("small", "/1", "R6") + &one("small", &here, "R5"), "R5"),
        (one("other", "/1", "R6") + &one("other", &here, "R5"), "R5"),
        (one("other", "/1", "R6") + &one("small", "/2", "R5"), "R5"),
        (one("other", "/1", "R6"), "R6"),
        (one("small", &here, ""), "R7"),
        (String::new(), "R7"),
    ];
    for (instances, reference) in cases {
        let symbol = format!(
            "(symbol (lib_id \"Test:R\") (at 25.4 25.4 0) (property \"Reference\" \"R7\" (at 0 0 0)) \
             (property \"Value\" \"1k\" (at 0 0 0)) (instances {instances}))"
        );
        let circuit = circuit(&files([sheet(PROJECT).item(&symbol)]));
        assert_eq!(circuit.components[0].reference, reference, "{instances}");
    }
}

#[test]
fn values_and_fields_are_kept_with_their_variables_replaced() {
    let marks = "(property \"Value\" \"${Ohm}k ${SHEETNAME} ${CLIENT}\" (at 0 0 0)) \
                 (property \"Ohm\" \"4.7\" (at 0 0 0) (hide yes)) \
                 (property \"FOOTPRINT\" \"Resistor_SMD:R_0603\" (at 0 0 0) (hide yes)) \
                 (property \"Datasheet\" \"~\" (at 0 0 0) (hide yes)) \
                 (property \"DESCRIPTION\" \" A resistor \" (at 0 0 0) (hide yes)) \
                 (property \"Note\" \" for ${REFERENCE} ${VALUE}\" (at 0 0 0) (hide yes)) \
                 (property \"Note\" \"another\" (at 0 0 0) (hide yes)) \
                 (property \"Tilde\" \"~\" (at 0 0 0) (hide yes)) \
                 (property \"Empty\" \"\" (at 0 0 0) (hide yes))";
    let mut files =
        files([sheet(PROJECT).within("Input", "sub", (40, 10), &[]), sheet("sub").marked("R", "R1", (10, 10), marks)]);
    files.insert("small.kicad_pro".to_owned(), r#"{"text_variables": {"CLIENT": "Example"}}"#.to_owned());
    let reading = read(&files).unwrap();
    assert_eq!(reading.left_out, []);
    let circuit = reading.item.circuit.unwrap();
    let part = &circuit.components[0];
    assert_eq!(part.value, "4.7k Input Example");
    let fields: Vec<_> = part.fields.iter().map(|(name, text)| (name.as_str(), text.as_str())).collect();
    let expected = [
        ("Description", "A resistor"),
        ("Note", " for R1 4.7k Input Example"),
        ("Note_1", "another"),
        ("Ohm", "4.7"),
        ("Tilde", "~"),
    ];
    assert_eq!(fields, expected);
    assert_eq!(reading.item.wanted[&part.id].to_string(), "Resistor_SMD:R_0603");
}

/// KiCad keeps the texts of all units the same. If they are not, the first unit that says something counts.
#[test]
fn texts_come_from_the_first_unit_that_has_them() {
    let field = |name: &str, text: &str| format!("(property \"{name}\" \"{text}\" (at 0 0 0) (hide yes)) ");
    let second = field("Value", "of B") + &field("Maker", "of B") + &field("Footprint", "Lib:B");
    let first = field("Value", "") + &field("Maker", "of A") + &field("Footprint", "");
    let files =
        files([sheet(PROJECT).marked("Dual", "U1B", (10, 10), &second).marked("Dual", "U1A", (10, 20), &first)]);
    let project = read(&files).unwrap().item;
    let part = &project.circuit.as_ref().unwrap().components[0];
    assert_eq!((part.value.as_str(), part.fields["Maker"].as_str()), ("of B", "of A"));
    assert_eq!(project.wanted[&part.id].to_string(), "Lib:B");
}

/// Two files have the same copy of `R`, and each its own of `New`.
#[test]
fn a_symbol_is_there_once_for_each_content() {
    let copy = |length: &str| {
        format!(
            "(lib_symbols (symbol \"Test:New\" (property \"Reference\" \"X\" (at 0 0 0)) (symbol \"New_1_1\" \
             (pin passive line (at 0 0 0) (length {length}) (name \"A\") (number \"1\")))))"
        )
    };
    let files = files([
        sheet(PROJECT).item(&copy("1.27")).part("R", "R1", (10, 10)).part("New", "X1", (10, 20)).within(
            "S",
            "sub",
            (40, 10),
            &[],
        ),
        sheet("sub").item(&copy("2.54")).part("R", "R2", (10, 10)).part("New", "X2", (10, 20)),
    ]);
    let mut symbols: Vec<_> = read(&files).unwrap().item.symbols.into_iter().map(|symbol| symbol.name).collect();
    symbols.sort();
    assert_eq!(symbols, ["New", "New_2", "R"]);
    assert_eq!(parts(&files), ["R1 R 1", "R2 R 1", "X1 New 1", "X2 New_2 1"]);
}

/// A copy that was changed for one place has a name of its own in the file, but is still that symbol of its library.
#[test]
fn a_changed_copy_keeps_the_name_of_its_symbol() {
    let copy = "(lib_symbols (symbol \"R_1\" (property \"Reference\" \"R\" (at 0 0 0)) (symbol \"R_1_1_1\" \
                (pin passive line (at 0 0 0) (length 1.27) (name \"A\") (number \"1\")))))";
    let files = files([sheet(PROJECT).item(copy).marked("R", "R1", (10, 10), "(lib_name \"R_1\")")]);
    let symbols = read(&files).unwrap().item.symbols;
    assert_eq!((symbols[0].name.as_str(), symbols[0].units[0].pins.len()), ("R", 1));
    assert_eq!(symbols[0].source.as_ref().unwrap().to_string(), "Test:R");
}
