//! T-KICAD-03: what allsmith has no place for in a schematic is left out and listed, with its number and the first line.

use super::support::{Files, PROJECT, file, id, path, read, summary};

/// Every `{n}` is replaced by the number of the copy.
fn left_out(contents: &str, copies: usize) -> Vec<(String, u32, u32)> {
    let copies: Vec<String> = (1..=copies).map(|n| contents.replace("{n}", &n.to_string())).collect();
    let empty = "(kicad_sch (version 20260306) (generator_version \"10.0\"))".to_owned();
    let files =
        Files::from([(format!("{PROJECT}.kicad_sch"), file(&copies.join("\n"))), ("sub.kicad_sch".to_owned(), empty)]);
    let reading = read(&files).unwrap_or_else(|error| panic!("{contents}: {error}"));
    summary(&reading.left_out).into_iter().map(|(what, count, line)| (what.to_owned(), count, line)).collect()
}

fn symbol(kind: &str, more: &str) -> String {
    format!(
        "(symbol (lib_id \"Test:{kind}\") (at {{n}}0 50.8 0) (property \"Reference\" \"R{{n}}\" (at 0 0 0)) \
         (property \"Value\" \"100\" (at 0 0 0)) {more})"
    )
}

fn sheet(more: &str) -> String {
    format!(
        "(sheet (at 100 {{n}}0) (size 10 10) (uuid \"{{n}}\") (property \"Sheetname\" \"S{{n}}\" (at 0 0 0)) \
         (property \"Sheetfile\" \"sub.kicad_sch\" (at 0 0 0)) {more})"
    )
}

fn line(stroke: &str) -> String {
    format!("(wire (pts (xy 10 {{n}}0) (xy 20 {{n}}0)) (stroke {stroke}))")
}

#[test]
fn t_kicad_03_unknown_contents_of_schematics_are_listed() {
    let path = path("");
    let cases = [
        ("(polyline (pts (xy 0 0) (xy 1 1)))".to_owned(), "drawings"),
        ("(rectangle (start 0 0) (end 1 1))".into(), "drawings"),
        ("(circle (center 0 0) (radius 1))".into(), "drawings"),
        ("(arc (start 0 0) (mid 1 1) (end 2 0))".into(), "drawings"),
        ("(bezier (pts (xy 0 0) (xy 1 1) (xy 2 2) (xy 3 3)))".into(), "drawings"),
        ("(image (at 0 0) (data \"aGVsbG8=\"))".into(), "pictures"),
        ("(table (column_count 1) (cells (table_cell \"x\")))".into(), "tables"),
        ("(title_block (title \"Example\") (comment 1 \"x\"))".into(), "title blocks"),
        ("(group \"\" (members \"1\"))".into(), "groups"),
        ("(rule_area (polyline (pts (xy 0 0) (xy 1 1))))".into(), "rule areas"),
        ("(netclass_flag \"\" (length 2.54) (at 0 0 0))".into(), "net class marks"),
        ("(directive_label \"\" (length 2.54) (at 0 0 0))".into(), "net class marks"),
        ("(label \"A\" (at 10 10 0) (property \"Netclass\" \"Power\" (at 0 0 0)))".into(), "net class marks"),
        ("(label \"A\" (at 10 10 0) (property \"Note\" \"x\" (at 0 0 0)))".into(), "fields of labels"),
        ("(global_label \"A\" (shape input) (at 10 10 0))".into(), "directions of labels"),
        ("(hierarchical_label \"A\" (shape tri_state) (at 10 10 0))".into(), "directions of labels"),
        (sheet("(pin \"A\" output (at 0 0 0))"), "directions of labels"),
        (sheet("(property \"Note\" \"x\" (at 0 0 0))"), "fields of sheets"),
        (
            sheet(&format!("(instances (project \"\" (path \"{path}\" (page \"2\") (variant (name \"A\")))))")),
            "variants",
        ),
        (
            symbol("R", "(instances (project \"\" (path \"/\" (reference \"R{n}\") (variant (name \"A\")))))"),
            "variants",
        ),
        (symbol("R", "(pin \"1\" (uuid \"1\") (alternate \"SDA\"))"), "alternative pin functions"),
        (symbol("R", "(property private \"Note\" \"x\" (at 0 0 0))"), "private contents"),
        (symbol("R", "(property \"Maker\" \"x\" (at 0 0 0))"), "fields shown besides reference and value"),
        (symbol("R", "(property \"Maker\" \"x\" (at 0 0 0) (show_name yes) (hide yes))"), "shown names of fields"),
        (symbol("R", "(property \"Footprint\" \"R0603\" (at 0 0 0) (hide yes))"), "footprints without a library"),
        (symbol("R", "(property \"Value\" \"${WEATHER}\" (at 0 0 0))"), "text variables"),
        (symbol("R", "(unit 2)"), "units that their symbol does not have"),
        (symbol("Lost", ""), "symbols of which the file has no copy"),
        ("(text \"${WEATHER}\" (at 10 10 0))".into(), "text variables"),
        ("(label \"${WEATHER}\" (at 10 10 0))".into(), "text variables"),
        ("(label \" \" (at 10 10 0))".into(), "names of nets without a letter"),
        ("(label \"A\" (at 10 10 0)) (label \"B\" (at 10 10 0))".into(), "second names of nets"),
        ("(text \"x\" (at 10 10 0) (effects (font (face \"Arial\") (size 1 1))))".into(), "other fonts"),
        ("(text \"x\" (at 10 10 0) (effects (font (size 1 1) (color 255 0 0 1))))".into(), "colours"),
        ("(text \"x\" (at 10 10 0) (effects (href \"https://www.example.com\")))".into(), "links"),
        ("(text_box \"x\" (at 10 10 0) (size 20 20))".into(), "frames around texts"),
        (
            "(text_box \"x\" (at 10 10 0) (size 20 20) (stroke (width -1)) (fill (type color)))".into(),
            "frames around texts",
        ),
        (line("(width 1) (type default)"), "widths of wires"),
        (line("(width 0) (type dash)"), "line patterns"),
        (line("(width 0) (type default) (color 255 0 0 1)"), "colours"),
        ("(junction (at 10 10) (diameter 0) (color 255 0 0 1))".into(), "colours"),
        ("(bus (pts (xy 10 {n}0) (xy 20 {n}0)))".into(), "buses, whose nets are kept by name"),
        ("(no_connect (at 10 10))".into(), "marks for unused pins that belong to no single pin"),
        ("(embedded_fonts yes)".into(), "embedded fonts"),
        ("(embedded_files (file (name \"a.png\") (type other)))".into(), "embedded files"),
        ("(hologram (of 2027))".into(), "unknown contents `hologram`"),
        ("(text \"x\" (at 10 10 0) (hologram))".into(), "unknown contents `hologram`"),
        (symbol("R", "(hologram)"), "unknown contents `hologram`"),
        (sheet("(hologram)"), "unknown contents `hologram`"),
        (sheet("(pin \"A\" passive (at 0 0 0) (hologram))"), "unknown contents `hologram`"),
    ];
    for (contents, what) in &cases {
        assert_eq!(left_out(contents, 1), [((*what).to_owned(), 1, 2)], "{contents}");
        assert_eq!(left_out(&format!("\n{contents}"), 2), [((*what).to_owned(), 2, 3)], "{contents}");
    }
}

#[test]
fn t_kicad_03_what_loses_nothing_is_not_listed() {
    let path = path("");
    let cases = [
        "(text \"x\" (exclude_from_sim yes) (at 10 10 0) (uuid \"1\"))".to_owned(),
        "(text_box \"x\" (at 10 10 0) (size 20 20) (stroke (width -1)) (fill (type none)))".into(),
        "(label \"A\" (at 10 10 0) (fields_autoplaced yes))".into(),
        "(global_label \"A\" (shape passive) (at 10 10 0) (property \"Intersheetrefs\" \"${INTERSHEET_REFS}\" (at 0 0 0)))"
            .into(),
        "(junction (at 10 10) (diameter 1) (color 0 0 0 0))".into(),
        "(bus_alias \"USB\" (members \"DP\" \"DM\"))".into(),
        "(sheet_instances (path \"/\" (page \"7\")))".into(),
        "(embedded_fonts no)".into(),
        line("(width 0) (type default)"),
        symbol("R", "(exclude_from_sim yes) (dnp yes) (property \"Sim.Enable\" \"0\" (at 0 0 0))"),
        symbol("R", "(property \"Maker\" \"x\" (at 0 0 0) (hide yes)) (property \"Link\" \"\" (at 0 0 0))"),
        symbol("Logo", ""),
        sheet(&format!("(exclude_from_sim yes) (instances (project \"\" (path \"{path}\" (page \"2\"))))")),
        sheet("(pin \"A\" passive (at 0 0 0))"),
    ];
    for contents in cases {
        assert_eq!(left_out(&contents, 2), [], "{contents}");
    }
}

/// The copy of a symbol counts once, however often the symbol stands there, and not at all when it does not.
#[test]
fn t_kicad_03_losses_of_symbols_are_listed_at_their_copies() {
    let copy = "(lib_symbols (symbol \"Test:New\"\n\
                (property \"ki_fp_filters\" \"R_*\" (at 0 0 0)) (property \"Maker\" \"x\" (at 0 0 0))\n\
                (symbol \"New_1_1\"\n(pin passive line (at 0 0 0) (length 1) (name \"A\") (number \"1\") (hologram))\n)))";
    assert_eq!(left_out(copy, 1), []);
    let contents = format!("{copy} {} {}", symbol("New", ""), symbol("New", "").replace("{n}", "8"));
    let expected = [("footprint filters".to_owned(), 1, 3), ("unknown contents `hologram`".to_owned(), 1, 5)];
    assert_eq!(left_out(&contents, 1), expected);
}

/// What several sheets of one file lose is lost once.
#[test]
fn t_kicad_03_a_file_that_is_used_twice_counts_once() {
    let within = |name: &str, x: i32| {
        format!(
            "(sheet (at {x} 10) (size 10 10) (uuid \"{name}\") (property \"Sheetname\" \"{name}\" (at 0 0 0)) \
             (property \"Sheetfile\" \"sub.kicad_sch\" (at 0 0 0)))"
        )
    };
    let files = Files::from([
        ("small.kicad_sch".to_owned(), file(&(within("A", 100) + &within("B", 200)))),
        ("sub.kicad_sch".to_owned(), file("\n(text \"${WEATHER}\" (at 10 10 0)) (image (at 0 0))")),
    ]);
    let reading = read(&files).unwrap();
    assert_eq!(summary(&reading.left_out), [("pictures", 1, 3), ("text variables", 1, 3)]);
    assert!(reading.left_out.iter().all(|loss| loss.file == "sub.kicad_sch"));
}

#[test]
fn t_kicad_03_what_the_model_refuses_is_listed_with_its_reason() {
    let long = "x".repeat(20_000);
    let cases = [
        (format!("(text \"{long}\" (at 10 10 0))"), "texts: "),
        ("(text \"x\" (at 3000 10 0))".into(), "texts: "),
        ("(wire (pts (xy 0 0) (xy 3000 0)))".into(), "wires: "),
        ("(label \"A\" (at 3000 10 0))".into(), "names of nets: "),
        (symbol("GND", "(at 3000 10 0)"), "supply symbols: "),
        (symbol("R", "(at 3000 10 0)"), "components: "),
        (symbol("R", &format!("(property \"Value\" \"{long}\" (at 0 0 0))")), "components: "),
        (symbol("R", &format!("(property \"Maker\" \"{long}\" (at 0 0 0) (hide yes))")), "components: "),
        (
            format!(
                "(lib_symbols (symbol \"Test:New\" (symbol \"New_1_1\" (pin passive line (at 0 0 0) (length 1) \
                 (name \"{long}\") (number \"1\"))))) {}",
                symbol("New", "")
            ),
            "symbol `New`: ",
        ),
        (symbol(&long, "(lib_name \"Test:R\")"), "symbol `xxx"),
    ];
    for (contents, expected) in cases {
        let found = left_out(&contents, 1);
        let start: String = contents.chars().take(80).collect();
        assert!(matches!(found.as_slice(), [(what, 1, 2)] if what.starts_with(expected)), "{start}: {found:?}");
    }
}

#[test]
fn t_kicad_03_strange_files_do_not_make_the_list_endless() {
    let contents: String = (0..500).map(|number| format!("(thing{number} 1)\n")).collect();
    let found = left_out(&contents, 1);
    assert!(found.len() <= 101 && found.iter().map(|(_, count, _)| count).sum::<u32>() == 500, "{}", found.len());
    let names: String =
        (0..500).map(|number| symbol(&format!("Lost{number}"), "").replace("{n}", &number.to_string())).collect();
    assert_eq!(left_out(&names, 1), [("symbols of which the file has no copy".to_owned(), 500, 2)]);
}

#[test]
fn t_kicad_03_a_sheet_whose_file_is_missing_is_listed() {
    let id = id("Lost");
    let contents = format!(
        "(sheet (at 10 10) (size 10 10) (uuid \"{id}\") (property \"Sheetname\" \"Lost\" (at 0 0 0)) \
         (property \"Sheetfile\" \"lost.kicad_sch\" (at 0 0 0)))"
    );
    let reading = read(&Files::from([("small.kicad_sch".to_owned(), file(&contents))])).unwrap();
    assert_eq!(summary(&reading.left_out), [("the sheet lost.kicad_sch, whose file is missing", 1, 2)]);
    assert_eq!(reading.item.circuit.unwrap().pages.len(), 1);
}
