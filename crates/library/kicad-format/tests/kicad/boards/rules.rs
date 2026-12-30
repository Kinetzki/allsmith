//! Rules and openings: what holds for a whole board.

use std::{collections::BTreeSet, convert::Infallible};

use allsmith_electronics_model::{CopperLayer, Layer, Length, NetClass, NetName, Openings, Ratio, Side};
use allsmith_kicad_format::{read_project, testing::no_models};

use super::support::{board_file, length, read, read_file, read_with_settings};

const SETTINGS: &str = r#"{
    "board": {"design_settings": {
        "rules": {"min_clearance": 0.15, "min_copper_edge_clearance": 0.4, "min_resolved_spokes": 1}
    }},
    "net_settings": {
        "classes": [
            {"name": "Default", "clearance": 0.2, "track_width": 0.25, "via_diameter": 0.7, "via_drill": 0.35},
            {"name": "Power", "priority": 0, "clearance": 0.3, "track_width": 0.5}
        ],
        "netclass_patterns": [{"netclass": "Power", "pattern": "/V*"}],
        "netclass_assignments": {"/SCL": ["Power"], "D{slash}C": ["Power"]}
    }
}"#;

#[test]
fn classes_name_the_nets_as_the_board_does() {
    let vias: String = ["/VCC", "/Supply/VIN", "/SCL", "SCL", "/SDA", "D{slash}C", "VDD"]
        .iter()
        .map(|net| format!("(via (at 1 1) (size 0.6) (drill 0.3) (layers \"F.Cu\" \"B.Cu\") (net \"{net}\"))"))
        .collect();
    let read = read_with_settings(&board_file(&vias), Some(SETTINGS)).unwrap();
    let rules = &read.board.rules;
    let usual = NetClass {
        clearance: length(0.2),
        track_width: length(0.25),
        via_diameter: length(0.7),
        via_hole: length(0.35),
        ..NetClass::default()
    };
    assert_eq!(rules.default, usual);
    assert_eq!((rules.minimum.clearance, rules.minimum.copper_to_edge), (length(0.15), length(0.4)));
    assert_eq!((rules.minimum.spokes, read_file(&board_file("")).unwrap().board.rules.minimum.spokes), (1, 2));
    let [power] = rules.classes.as_slice() else { panic!("{:?}", rules.classes) };
    assert_eq!((power.name.as_str(), power.class.track_width), ("Power", length(0.5)));
    // `/VCC` is called `VCC` on our boards, but `/SCL` keeps its slash because there is another `SCL`.
    let nets = ["VCC", "/SCL", "D/C"].map(NetName::new);
    assert_eq!(power.nets.iter().cloned().collect::<BTreeSet<_>>(), BTreeSet::from(nets));
}

#[test]
fn openings_are_those_of_the_board() {
    let usual = Openings::default();
    let covers = |front: bool, back: bool| Openings { covers_vias: [front, back], ..usual };
    let cases = [
        ("", usual),
        (
            "(pad_to_mask_clearance 0.05) (pad_to_paste_clearance -0.02) (pad_to_paste_clearance_ratio -0.1)",
            Openings {
                mask_margin: length(0.05),
                paste_margin: Length::from_um(-20),
                paste_ratio: Ratio::try_from(-0.1).unwrap(),
                ..usual
            },
        ),
        ("(tenting (front yes) (back no))", covers(true, false)),
        ("(tenting (front no) (back no))", covers(false, false)),
        // As KiCad 9 writes it.
        ("(tenting front back)", covers(true, true)),
        ("(tenting back)", covers(false, true)),
        ("(tenting none)", covers(false, false)),
        // KiCad 8 has it among the settings for plotting, where the mark says that vias stay open.
        ("(pcbplotparams (viasonmask yes))", covers(false, false)),
        ("(pcbplotparams (viasonmask no))", covers(true, true)),
        ("(pcbplotparams (viasonmask false))", covers(true, true)),
    ];
    for (setup, openings) in cases {
        let head = "(version 20240108) (layers (0 \"F.Cu\" signal) (31 \"B.Cu\" signal))";
        let read = read_file(&format!("(kicad_pcb {head} (setup {setup}))")).unwrap();
        assert_eq!(read.board.openings, openings, "{setup}");
        assert_eq!(read.left_out, [], "{setup}");
    }
}

/// As in one of KiCad's demo boards. A metre is the most that we take away, and closes every opening, too.
#[test]
fn a_pad_can_take_away_its_whole_opening() {
    let pad = |margin: &str| {
        let pad = format!("(pad \"1\" smd rect (at 0 0) (size 1 1) (layers \"F.Cu\" \"F.Paste\") {margin})");
        board_file(&format!("(footprint \"F\" (at 110 110) {pad})"))
    };
    for (margin, expected) in [("-0.05", -0.05), ("-1518.485687", -1000.0)] {
        let read = read_file(&pad(&format!("(solder_paste_margin {margin})"))).unwrap();
        assert_eq!(read.footprints[0].pads[0].rules.paste_margin, Some(length(expected)), "{margin}");
        let read = read_file(&pad(&format!("(solder_mask_margin {margin})"))).unwrap();
        assert_eq!(read.footprints[0].pads[0].rules.mask_margin, Some(length(expected)), "{margin}");
    }
    let of_all =
        "(solder_paste_margin -1518.485687) (pad \"1\" smd rect (at 0 0) (size 1 1) (layers \"F.Paste\" \"F.Cu\"))";
    let read = read(&format!("(footprint \"F\" (at 110 110) {of_all})"));
    assert_eq!(read.footprints[0].pads[0].rules.paste_margin, Some(length(-1000.0)));
    for wrong in ["(solder_paste_margin 1518.485687)", "(solder_mask_margin -1e999)", "(clearance -1518.485687)"] {
        assert!(read_file(&pad(wrong)).is_err(), "{wrong}");
    }
}

/// Which is the same for what is drawn on the board and in a footprint.
#[test]
fn openings_over_drawn_copper_have_the_margin_of_the_board() {
    let line = "line (start 1 1) (end 3 2) (stroke (width 0.2))";
    let disc = "circle (center 1 1) (end 2 1) (stroke (width 0)) (fill yes)";
    let cases = [
        (0.05, line, "", 0.3, 0),
        (0.05, line, "(solder_mask_margin 0.1)", 0.4, 0),
        (0.05, line, "(solder_mask_margin 0)", 0.2, 0),
        (-0.15, line, "", 0.0, 0),
        (0.05, disc, "", 0.1, 0),
        // KiCad makes such a disc smaller than the copper below it, which ours cannot be.
        (-0.05, disc, "", 0.0, 1),
    ];
    for (of_board, shape, own, width, listed) in cases {
        let setup = format!("(setup (pad_to_mask_clearance {of_board}))");
        let layers = "(layers \"F.Cu\" \"F.Mask\")";
        let on_board = read(&format!("{setup} (gr_{shape} {own} {layers})"));
        let in_footprint = read(&format!("{setup} (footprint \"F\" (at 110 110) (fp_{shape} {own} {layers}))"));
        let drawings: Vec<_> = on_board.board.drawings.iter().map(|item| item.drawing.clone()).collect();
        for drawings in [&drawings, &in_footprint.footprints[0].drawings] {
            let [copper, opening] = drawings.as_slice() else { panic!("{drawings:?}") };
            assert_eq!((copper.layer, opening.layer), (Layer::Copper(CopperLayer::FRONT), Layer::Mask(Side::Front)));
            assert_eq!(opening.width, length(width), "{of_board} {shape} {own}");
        }
        assert_eq!((on_board.left_out.len(), in_footprint.left_out.len()), (listed, listed), "{of_board} {shape}");
    }
}

#[test]
fn a_board_is_called_like_its_file() {
    let name = |project: &str| {
        let file = |path: &str| Ok::<_, Infallible>(path.ends_with(".kicad_pcb").then(|| board_file("").into_bytes()));
        read_project(project, &file, &no_models).unwrap().item.board.unwrap().name
    };
    assert_eq!(name("Lamp 2.1"), "Lamp 2.1");
    // As long as Windows allows it, but longer than names can be.
    assert_eq!(name(&"L".repeat(245)), "L".repeat(200));
}
