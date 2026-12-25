//! Footprints that are the same are kept once (A147), and others of the same name get a number (A174).

use allsmith_electronics_model::{Angle, Side, limits::MAX_NAME_CHARS};

use super::support::{Read, mm, read};

const PAD: &str = "(pad \"1\" smd rect (at -1 0) (size 1 0.6) (layers \"F.Cu\" \"F.Mask\"))";
const LINE: &str = "(fp_line (start -1 -0.5) (end 1 -0.5) (stroke (width 0.12)) (layer \"F.SilkS\"))";
const REFERENCE: &str = "(property \"Reference\" \"R1\" (at 0 -2) (layer \"F.SilkS\"))";

fn footprint(name: &str, contents: &str) -> String {
    format!("(footprint \"{name}\" (layer \"F.Cu\") (at 110 110) {contents})\n")
}

fn names(read: &Read) -> Vec<&str> {
    read.footprints.iter().map(|footprint| footprint.name.as_str()).collect()
}

/// The name of the shared one that each has become.
fn names_of_copies(read: &Read) -> Vec<&str> {
    let name = |id| &read.footprints.iter().find(|footprint| footprint.id == id).unwrap().name;
    read.board.loose.iter().map(|loose| name(loose.footprint).as_str()).collect()
}

/// As KiCad 10 stores one footprint on both sides and at several angles: what is inside keeps its places, while pads and
/// texts name their angles on the board. On the back, everything is turned over from top to bottom.
#[test]
fn copies_that_lie_in_other_ways_are_one_footprint() {
    let front = |angle: &str, end_of_line: &str| {
        format!(
            "(footprint \"Lib:R\" (layer \"F.Cu\") (at 110 110 {angle})
            (property \"Reference\" \"R1\" (at 0 -2 {angle}) (layer \"F.SilkS\") (effects (font (size 1 1))))
            (property \"Value\" \"1k\" (at 0 2 {angle}) (layer \"F.Fab\") (effects (font (size 1 1))))
            (fp_line (start -1 -0.5) (end {end_of_line} -0.5) (stroke (width 0.12)) (layer \"F.SilkS\"))
            (fp_text user \"+\" (at -1.5 0 {angle}) (layer \"F.SilkS\") (effects (font (size 1 1))))
            (pad \"1\" smd rect (at -1 0 {angle}) (size 1 0.6) (layers \"F.Cu\" \"F.Mask\"))
            (pad \"2\" smd rect (at 1 0 {angle}) (size 1 0.6) (layers \"F.Cu\" \"F.Mask\")))"
        )
    };
    let back = "(footprint \"Lib:R\" (layer \"B.Cu\") (at 120 110 90)
        (property \"Reference\" \"R3\" (at 0 2 90) (layer \"B.SilkS\") (effects (font (size 1 1)) (justify mirror)))
        (property \"Value\" \"1k\" (at 0 -2 90) (layer \"B.Fab\") (effects (font (size 1 1)) (justify mirror)))
        (fp_line (start -1 0.5) (end 1 0.5) (stroke (width 0.12)) (layer \"B.SilkS\"))
        (fp_text user \"+\" (at -1.5 0 90) (layer \"B.SilkS\") (effects (font (size 1 1)) (justify mirror)))
        (pad \"2\" smd rect (at 1 0 90) (size 1 0.6) (layers \"B.Cu\" \"B.Mask\"))
        (pad \"1\" smd rect (at -1 0 90) (size 1 0.6) (layers \"B.Cu\" \"B.Mask\")))";
    // KiCad has rounded the end of a line in a footprint that was turned.
    let read = read(&[front("0", "1"), front("90", "1"), front("37.5", "1.000002"), back.to_owned()].join("\n"));
    assert_eq!(names(&read), ["R"]);
    let places: Vec<_> = read.board.loose.iter().map(|loose| (loose.at, loose.angle.degrees(), loose.side)).collect();
    let here = mm(10.0, -10.0);
    let expected = [
        (here, 0.0, Side::Front),
        (here, 90.0, Side::Front),
        (here, 37.5, Side::Front),
        (mm(20.0, -10.0), 90.0, Side::Back),
    ];
    assert_eq!(places, expected);
    assert!(read.board.loose.iter().all(|loose| (loose.reference_text, loose.value_text) == (None, None)));
    assert_eq!(read.left_out, []);
}

#[test]
fn only_another_content_makes_another_footprint() {
    let whole = [PAD, LINE, REFERENCE].concat();
    let is_same = [
        [LINE, REFERENCE, PAD].concat(),
        whole.replace("(at -1 0)", "(at -1.000002 0)"),
        whole.clone() + "(attr exclude_from_bom dnp)",
        whole.replace("(at 0 -2)", "(at 3 3 90)"),
        whole.replace("\"R1\"", "\"R2\""),
        whole.clone() + "(locked yes) (path \"/1\") (tags \"resistor\")",
    ];
    let is_other = [
        whole.replace("(at -1 0)", "(at -1.000003 0)"),
        whole.replace("rect", "oval"),
        whole.replace("\"F.Mask\"", "\"F.Paste\""),
        whole.replace("(pad \"1\"", "(pad \"2\""),
        whole.replace("(end 1 -0.5)", "(end 1 0.5)"),
        whole.replace("0.12", "0.15"),
        whole.clone() + LINE,
        whole.clone() + "(fp_text user \"x\" (at 0 0) (layer \"F.Fab\"))",
        whole.clone() + "(descr \"Resistor\")",
        whole.clone() + "(attr smd)",
        whole.clone() + "(solder_mask_margin 0.1)",
        whole.replace("(layer \"F.SilkS\"))", "(layer \"F.Fab\"))"),
    ];
    for (others, expected) in [(&is_same[..], &["R"][..]), (&is_other, &["R", "R_2"])] {
        for other in others {
            let read = read(&(footprint("R", &whole) + &footprint("R", other)));
            assert_eq!(names(&read), expected, "{other}");
        }
    }
}

#[test]
fn the_numbers_of_copies_avoid_names_that_are_taken() {
    let [with_line, empty] = [LINE, ""];
    let cases = [
        (vec![("R", PAD), ("R", with_line), ("R", empty), ("R", with_line)], vec!["R", "R_2", "R_3", "R_2"]),
        (vec![("R", PAD), ("R_2", PAD), ("R", with_line)], vec!["R", "R_2", "R_3"]),
        (vec![("R", PAD), ("R", with_line), ("R_2", PAD)], vec!["R", "R_2", "R_2_2"]),
        // The same content from two libraries.
        (vec![("A:R", PAD), ("B:R", PAD), ("A:R", PAD)], vec!["R", "R_2", "R"]),
    ];
    for (footprints, expected) in cases {
        let read = read(&footprints.iter().map(|(name, contents)| footprint(name, contents)).collect::<String>());
        assert_eq!(names_of_copies(&read), expected, "{footprints:?}");
    }
    let long = "R".repeat(MAX_NAME_CHARS);
    let read = read(&(footprint(&long, PAD) + &footprint(&long, LINE)));
    assert_eq!(names(&read), [long.clone(), long[2..].to_owned() + "_2"]);
    assert_eq!(read.left_out, []);
}

/// KiCad begins an outline at another corner when it turns a footprint over.
#[test]
fn an_outline_can_begin_at_any_corner() {
    let drawn = |points: [&str; 5]| {
        let points: String = points.iter().map(|point| format!("(xy {point})")).collect();
        footprint("R", &format!("(fp_poly (pts {points}) (stroke (width 0)) (fill yes) (layer \"F.Cu\"))"))
    };
    let cases = [
        (["1 0", "2 1", "1 3", "0 2", "0 0"], 1),
        (["0 2", "1 3", "2 1", "1 0", "0 0"], 1),
        (["0 0", "2 1", "1 0", "1 3", "0 2"], 2),
    ];
    for (points, count) in cases {
        let read = read(&(drawn(["0 0", "1 0", "2 1", "1 3", "0 2"]) + &drawn(points)));
        assert_eq!(read.footprints.len(), count, "{points:?}");
    }
}

#[test]
fn every_copy_has_its_own_places_for_reference_and_value() {
    let field = |name: &str, place: &str| format!("(property \"{name}\" \"x\" (at {place}) (layer \"F.SilkS\"))");
    let copy = |reference: &str, value: &str| footprint("R", &(field("Reference", reference) + &field("Value", value)));
    let read = read(&[copy("0 -1", "0 1"), copy("2 -1 90", "0 1"), copy("0 -1", "0 1 0) (hide yes")].concat());
    assert_eq!(read.footprints.len(), 1);
    let [first, second, third] = &read.board.loose[..] else { panic!("the board has three footprints") };
    assert_eq!((first.reference_text, first.value_text), (None, None));
    let turned = second.reference_text.unwrap();
    assert_eq!((turned.at, turned.angle, turned.hidden), (mm(2.0, 1.0), Angle::from_degrees(90), false));
    assert_eq!((second.value_text, third.reference_text), (None, None));
    let hidden = third.value_text.unwrap();
    assert_eq!((hidden.at, hidden.hidden), (mm(0.0, -1.0), true));
}
