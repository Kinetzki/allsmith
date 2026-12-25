//! T-KICAD-03: what allsmith has no place for is left out and listed, with its number and the first line.

use allsmith_kicad_format::read_symbols;

use crate::parts::support::{footprint, library, source, summary, symbol};

const PAD: &str = "(pad \"1\" smd rect (at 0 0) (size 1 1) (layers \"F.Cu\")";
const OUTLINE: &str = "(polygon (pts (xy 0 0) (xy 1 0) (xy 1 1)))";
const FONT: &str = "(font (size 1 1) (thickness 0.1))";

#[test]
fn t_kicad_03_unknown_contents_of_footprints_are_listed() {
    let cases = [
        (format!("(zone (layer \"F.Cu\") (attr (teardrop (type padvia))) {OUTLINE})"), "teardrops"),
        (format!("{PAD} (teardrops (best_length_ratio 0.5) (enabled yes)))"), "teardrops"),
        ("(dimension (type aligned) (layer \"Dwgs.User\") (pts (xy 0 0) (xy 1 0)) (height 1))".into(), "dimensions"),
        ("(image (at 0 0) (layer \"F.SilkS\") (data \"aGVsbG8=\"))".into(), "pictures"),
        ("(fp_rect (start 0 0) (end 1 1) (stroke (width 0.1)) (fill hatch) (layer \"F.Fab\"))".into(), "hatched areas"),
        (
            "(fp_text user \"x\" (at 0 0) (layer \"F.Fab\") (effects (font (face \"Arial\") (size 1 1))))".into(),
            "other fonts",
        ),
        (format!("(zone (layer \"F.Cu\") {OUTLINE})"), "copper areas"),
        (format!("(zone (layer \"F.Cu\") (placement (enabled yes) (sheetname \"A\")) {OUTLINE})"), "placement areas"),
        ("(group \"\" (members \"00000000-0000-4000-8000-000000000001\"))".into(), "groups"),
        ("(table (column_count 1) (layer \"F.Fab\"))".into(), "tables"),
        ("(barcode (at 0 0) (layer \"F.SilkS\") (text \"x\"))".into(), "barcodes"),
        ("(point (at 0 0) (size 1) (layer \"F.Fab\"))".into(), "points"),
        ("(variant (name \"A\"))".into(), "variants"),
        ("(embedded_fonts yes)".into(), "embedded fonts"),
        ("(embedded_files (file (name \"a.step\") (type model)))".into(), "embedded files"),
        ("(duplicate_pad_numbers_are_jumpers yes)".into(), "pads joined inside a part"),
        ("(layer \"B.Cu\")".into(), "sides of footprints"),
        ("(property \"Maker\" \"Example\" (at 0 0) (layer \"F.Fab\") (hide yes))".into(), "additional fields"),
        ("(fp_line (start 0 0) (end 1 0) (stroke (width 0.1) (type dash)) (layer \"F.Fab\"))".into(), "line patterns"),
        ("(fp_line (start 0 0) (end 1 0) (stroke (width 0.1)) (layer \"Rescue\"))".into(), "unknown layers"),
        (format!("(fp_text user \"${{SHEETNAME}}\" (at 0 0) (layer \"F.Fab\") (effects {FONT}))"), "text variables"),
        (
            format!("(fp_text user \"x\" (at 0 0) (layer \"F.SilkS\" knockout) (effects {FONT}))"),
            "texts cut out of their background",
        ),
        (format!("{PAD} (property pad_prop_heatsink))"), "uses of pads, such as heat sinks"),
        (format!("{PAD} (die_length 1.5))"), "lengths of wires inside a part"),
        (format!("{PAD} (thermal_bridge_angle 45))"), "angles of thermal spokes"),
        (format!("{PAD} (remove_unused_layers yes))"), "pad rings left out on unused layers"),
        (
            format!("{PAD} (padstack (mode front_inner_back) (layer \"B.Cu\" (shape rect) (size 1 1))))"),
            "pads that differ from layer to layer",
        ),
        ("(model \"${KICAD10_3DMODEL_DIR}/a.step\" (hide yes) (offset (xyz 0 0 0)))".into(), "hidden 3D shapes"),
        ("(news (of 2027))".into(), "unknown contents `news`"),
        (format!("{PAD} (news 1))"), "unknown contents `news`"),
    ];
    for (contents, what) in &cases {
        let alone = footprint(contents);
        assert_eq!(summary(&alone.left_out), [(*what, 1, 2)], "{contents}");
        let twice = footprint(&format!("\n\n{contents}\n{contents}"));
        assert_eq!(summary(&twice.left_out), [(*what, 2, 4)], "{contents}");
    }
}

#[test]
fn t_kicad_03_unknown_contents_of_symbols_are_listed() {
    let unit = |contents: &str| format!("(symbol \"S_1_1\" {contents})");
    let pin = |contents: &str| {
        unit(&format!("(pin input line (at 0 0 0) (length 1) (name \"A\") (number \"1\") {contents})"))
    };
    let circle = |looks: &str| unit(&format!("(circle (center 0 0) (radius 1) {looks})"));
    let text = |font: &str| unit(&format!("(text \"x\" (at 0 0 0) (effects (font (size 1.27 1.27) {font})))"));
    let cases = [
        (pin("(alternate \"B\" output line)"), "alternative functions of pins"),
        (pin("(name \"A\" (effects (font (size 1 1))))"), "text sizes of pins"),
        (circle("(fill (type hatch))"), "hatched areas"),
        (circle("(stroke (width 0.1) (type dash))"), "line patterns"),
        (circle("(stroke (width 0.1) (color 255 0 0 1))"), "colours"),
        (text("(face \"Arial\")"), "other fonts"),
        (text("(line_spacing 1.5)"), "line spacings"),
        ("(symbol \"S_1_2\" (circle (center 0 0) (radius 1)))".into(), "alternative bodies"),
        ("(power local)".into(), "supply names that hold on one sheet only"),
        ("(exclude_from_sim yes)".into(), "marks for simulation"),
        ("(duplicate_pin_numbers_are_jumpers yes)".into(), "pins joined inside a part"),
        ("(jumper_pin_groups (\"1\" \"2\"))".into(), "pins joined inside a part"),
        ("(embedded_fonts yes)".into(), "embedded fonts"),
        ("(property \"Footprint\" \"SO-8\" (hide yes))".into(), "footprints without a library"),
        ("(property \"Datasheet\" \"x.pdf\" (at 0 0 0))".into(), "fields shown besides reference and value"),
        ("(property \"ki_locked\" \"\")".into(), "units that must not be swapped"),
        ("(property \"ki_fp_filters\" \"SO*\")".into(), "footprint filters"),
        ("(property \"Maker\" \"Example\" (hide yes))".into(), "additional fields"),
        ("(property \"Value\" \"x\" (show_name yes))".into(), "shown names of fields"),
        ("(property private \"Note\" \"x\")".into(), "private contents"),
        ("(property \"Value\" \"${DATASHEET}\")".into(), "text variables"),
        ("(news)".into(), "unknown contents `news`"),
    ];
    for (contents, what) in &cases {
        assert_eq!(summary(&symbol(contents).left_out), [(*what, 1, 2)], "{contents}");
        let twice = symbol(&format!("\n\n{contents}\n{contents}"));
        assert_eq!(summary(&twice.left_out), [(*what, 2, 4)], "{contents}");
    }
}

#[test]
fn t_kicad_03_a_derived_symbol_lists_what_its_original_left_out_too() {
    let text = library("(news)) (symbol \"T\" (extends \"S\")\n(property \"Maker\" \"Example\")");
    let symbols = read_symbols(source(&text)).unwrap();
    let left_out: Vec<_> = symbols.iter().map(|symbol| summary(&symbol.as_ref().unwrap().left_out)).collect();
    let original = ("unknown contents `news`", 1, 2);
    assert_eq!(left_out, [vec![original], vec![original, ("additional fields", 1, 3)]]);
}

#[test]
fn t_kicad_03_what_changes_nothing_is_not_listed() {
    let footprint = footprint(
        r#"(generator "pcbnew") (generator_version "10.0") (uuid "00000000-0000-4000-8000-000000000001") (tedit 0)
            (locked yes) (embedded_fonts no) (duplicate_pad_numbers_are_jumpers no) (path "/1") (sheetname "A")
            (property "Datasheet" "" (at 0 0 0) (layer "F.Fab") (hide yes))
            (property "Footprint" "A:F" (at 0 0 0) (layer "F.Fab") (hide yes))
            (fp_line (start 0 0) (end 1 0) (stroke (width 0.1) (type default) (color 0 0 0 0)) (layer "F.Fab") (tstamp 0))
            (pad "1" smd rect (locked yes) (at 0 0) (size 1 1) (layers "F.Cu") (property none) (die_length 0)
                (net 1 "GND") (pinfunction "A") (pintype "passive") (remove_unused_layers no) (thermal_bridge_angle 90)
                (teardrops (enabled no)) (uuid "00000000-0000-4000-8000-000000000002"))"#,
    );
    assert_eq!(footprint.left_out, []);
    let symbol = symbol(
        r#"(exclude_from_sim no) (duplicate_pin_numbers_are_jumpers no) (jumper_pin_groups) (embedded_fonts no)
            (body_styles demorgan) (property "ki_fp_filters" "") (property "Maker" "") (property "Value" "S" (id 1)
                (show_name no) (do_not_autoplace no))"#,
    );
    assert_eq!(symbol.left_out, []);
}

#[test]
fn unknown_contents_cannot_make_the_list_endless() {
    let contents: String = (0..500).map(|number| format!("(news{number})")).collect();
    let left_out = footprint(&contents).left_out;
    assert_eq!(left_out.len(), 101);
    assert_eq!(left_out.iter().map(|entry| entry.count).sum::<u32>(), 500);
}
