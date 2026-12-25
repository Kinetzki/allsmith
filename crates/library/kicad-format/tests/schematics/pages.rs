//! T-KICAD-02: every sheet becomes a page, and one that is used three times becomes three.

use allsmith_electronics_model::{Circuit, Length, Point, Size};

use super::support::{Files, PROJECT, Sheet, circuit, files, read, sheet, summary};

/// Such as `Left: R1 R2`, in the order of the pages.
fn pages(circuit: &Circuit) -> Vec<String> {
    let on_page = |page| {
        let stands = circuit.components.iter().filter(move |item| item.units.iter().any(|unit| unit.page == page));
        let mut references: Vec<_> = stands.map(|component| component.reference.as_str()).collect();
        references.sort_unstable();
        references.join(" ")
    };
    circuit.pages.iter().map(|page| format!("{}: {}", page.name, on_page(page.id))).collect()
}

fn names(files: &Files) -> Vec<String> {
    circuit(files).pages.iter().map(|page| page.name.clone()).collect()
}

/// A sheet without pins. `page` is what `Sheet::numbered` takes.
fn with(sheet: Sheet, name: &str, file: &str, page: (&str, &str)) -> Sheet {
    sheet.numbered(name, file, (40, 10), &[], page)
}

#[test]
fn t_kicad_02_a_sheet_that_is_used_three_times_becomes_three_pages() {
    let first = sheet(PROJECT)
        .part("R", "R9", (10, 20))
        .within("Left", "sub", (40, 10), &[])
        .within("Right", "sub", (60, 10), &[])
        .within("Middle", "sub", (80, 10), &[]);
    let references = [("Left", "R1"), ("Right", "R2"), ("Middle", "R7")];
    let sub = sheet("sub").part_of("R", &references, (10, 20)).part_of(
        "Dual",
        &[("Left", "U1A"), ("Right", "U1B"), ("Middle", "U2A")],
        (10, 30),
    );
    let reading = read(&files([first, sub])).unwrap();
    assert_eq!(
        pages(reading.item.circuit.as_ref().unwrap()),
        ["small: R9", "Left: R1 U1", "Right: R2 U1", "Middle: R7 U2"]
    );
    let mut symbols: Vec<_> = reading.item.symbols.iter().map(|symbol| symbol.name.as_str()).collect();
    symbols.sort_unstable();
    assert_eq!((symbols, reading.left_out), (vec!["Dual", "R"], vec![]));
}

#[test]
fn t_kicad_02_pages_are_called_after_their_sheets_and_ordered_by_their_numbers() {
    let first = with(sheet(PROJECT), "Power", "power", ("", "2"));
    let first =
        with(with(with(first, "Notes", "empty", ("", "")), "Case", "empty", ("", "A2")), "Clock", "empty", ("", "9"));
    let power = with(sheet("power"), "Regulator", "regulator", ("Power", "10"));
    let regulator = with(sheet("regulator"), "Filter", "empty", ("Power/Regulator", "3"));
    let files = files([first, power, regulator, sheet("empty")]);
    let expected = ["small", "Power", "Power/Regulator/Filter", "Clock", "Power/Regulator", "Notes", "Case"];
    assert_eq!(names(&files), expected);
}

#[test]
fn t_kicad_02_a_name_that_is_taken_gets_a_number() {
    let first = with(with(sheet(PROJECT), "S", "sub", ("", "2")), "S", "sub", ("", "3"));
    let first = with(with(first, "S/T", "empty", ("", "4")), "small", "empty", ("", "5"));
    let sub = with(sheet("sub"), "T", "empty", ("", ""));
    let expected = ["small", "S", "S_2", "S/T", "small_2", "S/T_2", "S/T_3"];
    assert_eq!(names(&files([first, sub, sheet("empty")])), expected);
}

/// Ours can share one, and have done so before if the files are ours.
#[test]
fn t_kicad_05_pages_in_our_own_files_keep_equal_names() {
    let first = with(with(sheet(PROJECT), "S", "one", ("", "2")), "S", "two", ("", "3"));
    let mut files = files([first, sheet("one"), sheet("two")]);
    files.values_mut().for_each(|text| *text = text.replace("\"eeschema\"", "\"allsmith\""));
    assert_eq!(names(&files), ["small", "S", "S"]);
}

#[test]
fn t_kicad_02_names_of_sheets_can_have_escapes_and_variables() {
    let first = with(with(sheet(PROJECT), "In{slash}Out", "empty", ("", "2")), "${KIND} stage", "empty", ("", "3"));
    let first = with(with(first, "${LOST}", "empty", ("", "4")), "", "empty", ("", "5"));
    let mut files = files([first, sheet("empty")]);
    let settings = r#"{"text_variables": {"KIND": "Output"}}"#;
    files.insert("small.kicad_pro".to_owned(), settings.to_owned());
    assert_eq!(names(&files), ["small", "In/Out", "Output stage", "${LOST}", "Page"]);
    let left_out = read(&files).unwrap().left_out;
    let what: Vec<_> = summary(&left_out).into_iter().map(|(what, count, _)| (what, count)).collect();
    assert_eq!(what, [("text variables", 1)]);
}

/// Since KiCad 10 a project can have several sheets that are in no other one.
#[test]
fn t_kicad_02_all_sheets_at_the_top_become_pages() {
    let local = |file: &str, reference: &str| sheet(file).part("R", reference, (10, 10)).label("SDA", (8, 10));
    let mut files = files([
        local("analog", "R1"),
        local("digital", "R2").within("Memory", "memory", (40, 10), &[]),
        local("memory", "R3"),
    ]);
    let settings = r#"{"schematic": {"top_level_sheets": [
        {"filename": "digital.kicad_sch", "name": "Digital", "uuid": "1"},
        {"filename": "analog.kicad_sch", "name": "Analog", "uuid": "2"}
    ]}}"#;
    files.insert("small.kicad_pro".to_owned(), settings.to_owned());
    let circuit = circuit(&files);
    assert_eq!(pages(&circuit), ["Digital: R2", "Digital/Memory: R3", "Analog: R1"]);
    let nets: Vec<_> = circuit.pages.iter().map(|page| page.labels[0].net.to_string()).collect();
    assert_eq!(nets, ["Digital/SDA", "Digital/Memory/SDA", "Analog/SDA"]);
}

/// The lower edge of a page is cut off so far that KiCad's grid, which begins at the upper edge, lies on ours.
#[test]
fn t_kicad_02_pages_keep_their_size_and_their_grid() {
    let cases = [
        ("(paper \"A4\")", (297_000, 210_000), 209_550),
        ("", (297_000, 210_000), 209_550),
        ("(paper \"A3\" portrait)", (297_000, 420_000), 419_100),
        ("(paper \"USLetter\")", (279_400, 215_900), 215_900),
        ("(paper \"User\" 200 150.5)", (200_000, 150_500), 149_860),
        ("(paper \"User\" 150 200 portrait)", (150_000, 200_000), 199_390),
        ("(paper \"User\" 1 1)", (25_400, 25_400), 25_400),
        ("(paper \"User\" 5000 5000)", (2_000_000, 2_000_000), 1_998_980),
    ];
    for (paper, (width, height), upper_edge) in cases {
        let text = format!("(kicad_sch (version 20260306) {paper} (text \"x\" (at 0 0 0)))");
        let circuit = circuit(&Files::from([("small.kicad_sch".to_owned(), text)]));
        let page = &circuit.pages[0];
        assert_eq!(page.size, Size::new(Length::from_um(width), Length::from_um(height)), "{paper}");
        assert_eq!(page.texts[0].place.at, Point::um(0, upper_edge), "{paper}");
    }
}
