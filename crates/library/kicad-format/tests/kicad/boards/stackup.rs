//! T-KICAD-26: what a board says about its layers one by one. The copper is kept, and the rest is listed when KiCad would
//! not assume it by itself.

use allsmith_electronics_model::CopperThickness;

use super::support::{length, read};

/// In the order in which they lie on each other.
const TWO: [&str; 2] = ["F.Cu", "B.Cu"];
const FOUR: [&str; 4] = ["F.Cu", "In1.Cu", "In2.Cu", "B.Cu"];
/// Of the board that `OF_KICAD` belongs to.
const FOUR_LAYERS: &str = r#"(layers (0 "F.Cu" signal) (4 "In1.Cu" signal) (6 "In2.Cu" signal) (2 "B.Cu" signal))"#;

/// What KiCad assumes by itself for four layers and 1.6 mm. Its demo board `video` has it like this, but with colours and a
/// finish.
pub const OF_KICAD: &str = r#"(stackup
    (layer "F.SilkS" (type "Top Silk Screen"))
    (layer "F.Paste" (type "Top Solder Paste"))
    (layer "F.Mask" (type "Top Solder Mask") (thickness 0.01))
    (layer "F.Cu" (type "copper") (thickness 0.035))
    (layer "dielectric 1" (type "core") (thickness 0.48) (material "FR4") (epsilon_r 4.5) (loss_tangent 0.02))
    (layer "In1.Cu" (type "copper") (thickness 0.035))
    (layer "dielectric 2" (type "prepreg") (thickness 0.48) (material "FR4") (epsilon_r 4.5) (loss_tangent 0.02))
    (layer "In2.Cu" (type "copper") (thickness 0.035))
    (layer "dielectric 3" (type "core") (thickness 0.48) (material "FR4") (epsilon_r 4.5) (loss_tangent 0.02))
    (layer "B.Cu" (type "copper") (thickness 0.035))
    (layer "B.Mask" (type "Bottom Solder Mask") (thickness 0.01))
    (layer "B.Paste" (type "Bottom Solder Paste"))
    (layer "B.SilkS" (type "Bottom Silk Screen"))
    (copper_finish "None")
    (dielectric_constraints no))"#;

const DIFFERENT: &str = "different thicknesses of copper, of which the thinnest counts";
const IMPOSSIBLE: &str = "thicknesses of copper that are not above 0 or above 1 mm";
const USUAL: [f64; 2] = [0.035, 0.0175];

/// The thickness outside and inside, and what was left out how often.
#[track_caller]
fn assert_reads(contents: &str, [outer, inner]: [f64; 2], left_out: &[(&str, u32)]) {
    let read = read(contents);
    let thickness = CopperThickness { outer: length(outer), inner: length(inner) };
    assert_eq!(read.board.copper_thickness, thickness, "{contents}");
    let listed: Vec<_> = read.summary().into_iter().map(|(what, count, _)| (what, count)).collect();
    assert_eq!(listed, left_out, "{contents}");
}

/// A board with so many layers. Those without a thickness say none.
fn board(thicknesses: &[&str]) -> String {
    let names = if thicknesses.len() == TWO.len() { &TWO[..] } else { &FOUR };
    let layers: String = names.iter().zip(0..).map(|(name, number)| format!("({number} \"{name}\" signal)")).collect();
    format!("(layers {layers}) (setup (stackup {}))", copper(names, thicknesses))
}

fn copper(names: &[&str], thicknesses: &[&str]) -> String {
    let thickness = |given: &str| if given.is_empty() { String::new() } else { format!("(thickness {given})") };
    let layers = names.iter().zip(thicknesses);
    layers.map(|(name, given)| format!("(layer \"{name}\" (type \"copper\") {})", thickness(given))).collect()
}

#[test]
fn t_kicad_26_the_copper_is_as_thick_as_the_board_says() {
    assert_reads("", USUAL, &[]);
    assert_reads(FOUR_LAYERS, USUAL, &[]);
    assert_reads("(setup (stackup))", USUAL, &[]);

    assert_reads(&board(&["0.07", "0.07"]), [0.07, 0.0175], &[]);
    assert_reads(&board(&["0.035", "0.0152", "0.0152", "0.035"]), [0.035, 0.0152], &[]);
    assert_reads(&board(&["1", "0.000001", "0.000001", "1"]), [1.0, 0.000_001], &[]);
    assert_reads(&board(&["", "", "", ""]), USUAL, &[]);
    assert_reads(&board(&["0.07 locked", "0.07"]), [0.07, 0.0175], &[("locks of anything but footprints", 1)]);
}

#[test]
fn t_kicad_26_of_different_thicknesses_the_thinnest_counts() {
    assert_reads(&board(&["0.07", "0.035"]), USUAL, &[(DIFFERENT, 1)]);
    assert_reads(&board(&["0.035", "0.07"]), USUAL, &[(DIFFERENT, 1)]);
    assert_reads(&board(&["0.035", "0.035", "0.018", "0.035"]), [0.035, 0.018], &[(DIFFERENT, 1)]);
    // Once for the outside and once for the inside.
    assert_reads(&board(&["0.105", "0.07", "0.035", "0.07"]), [0.07, 0.035], &[(DIFFERENT, 2)]);
    assert_reads(&board(&["0.07", ""]), USUAL, &[(DIFFERENT, 1)]);
}

#[test]
fn t_kicad_26_impossible_copper_is_listed_and_the_usual_one_taken() {
    assert_reads(&board(&["0", "0"]), USUAL, &[(IMPOSSIBLE, 2)]);
    assert_reads(&board(&["-0.07", "0.035"]), USUAL, &[(IMPOSSIBLE, 1)]);
    assert_reads(&board(&["1.000001", "35"]), USUAL, &[(IMPOSSIBLE, 2)]);
    assert_reads(&board(&["0.035", "17.5", "17.5", "0.035"]), USUAL, &[(IMPOSSIBLE, 2)]);
}

/// KiCad does both as well.
#[test]
fn t_kicad_26_layers_that_are_there_twice_or_not_at_all_do_not_count() {
    let first = copper(&TWO, &["0.07", "0.07"]);
    let second = copper(&TWO, &["0.035", "0.018"]);
    let finish = "(copper_finish \"ENIG\")";
    let twice = format!("(setup (stackup {first} {second} (layer \"F.Mask\" (color \"Red\")) {finish}))");
    assert_reads(&twice, [0.07, 0.0175], &[("surface finishes", 1)]);

    let without_layer = format!("(setup (stackup {first} {}))", copper(&["In1.Cu"], &["0.1"]));
    assert_reads(&without_layer, [0.07, 0.0175], &[]);
}

#[test]
fn t_kicad_26_only_what_kicad_would_not_assume_is_listed() {
    let assert_lists = |stackup: &str, left_out: &[(&str, u32)]| {
        assert_reads(&format!("{FOUR_LAYERS} (setup {stackup})"), [0.035, 0.035], left_out);
    };
    assert_lists(OF_KICAD, &[]);
    let (thickness, material) = ("(thickness 0.48)", "(material \"FR4\")");
    let two_sheets =
        "(material \"FR4\") (epsilon_r 4.5) (loss_tangent 0.02) addsublayer (thickness 0.24) (material \"FR4\")";
    let cases = [
        ("(type \"Top Silk Screen\")", "(type \"Top Silk Screen\") (color \"White\")", "colours of layers"),
        (thickness, "(color \"FR4 natural\") (thickness 0.48)", "colours of layers"),
        (material, "(material \"PR2116\")", "materials of layers"),
        ("(epsilon_r 4.5)", "(epsilon_r 4.3)", "materials of layers"),
        ("(loss_tangent 0.02)", "(loss_tangent 0)", "materials of layers"),
        ("(type \"core\")", "(type \"prepreg\")", "materials of layers"),
        ("(type \"core\")", "(type \"prepreg\") (material \"PR2116\") (epsilon_r 4.1)", "materials of layers"),
        ("(thickness 0.01)", "(thickness 0.01) (material \"Dry Film\")", "materials of layers"),
        ("(thickness 0.01)", "(thickness 0.02)", "thicknesses of layers without copper"),
        (thickness, "(thickness 0.2)", "thicknesses of layers without copper"),
        (thickness, "(thickness 0.48 locked)", "locks of anything but footprints"),
        (
            "(thickness 0.48) (material \"FR4\")",
            &format!("(thickness 0.24) {two_sheets}"),
            "insulation of several sheets",
        ),
        ("(copper_finish \"None\")", "(copper_finish \"ENIG\")", "surface finishes"),
        ("(dielectric_constraints no)", "(dielectric_constraints yes)", "controlled impedances"),
        ("(dielectric_constraints no)", "(edge_connector yes)", "edge connectors"),
        ("(dielectric_constraints no)", "(edge_connector bevelled)", "edge connectors"),
        ("(dielectric_constraints no)", "(edge_plating yes)", "plated edges"),
        ("(dielectric_constraints no)", "(news 1)", "unknown contents `news`"),
        ("(type \"copper\")", "(type \"copper\") (news 1)", "unknown contents `news`"),
    ];
    for (from, to, what) in cases {
        let changed = OF_KICAD.replacen(from, to, 1);
        assert_ne!(changed, OF_KICAD, "{from}");
        assert_lists(&changed, &[(what, 1)]);
    }
    // Pads say themselves that they lie on the edge.
    assert_lists(&OF_KICAD.replace("(copper_finish \"None\")", "(castellated_pads yes)"), &[]);
}
