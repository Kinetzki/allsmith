//! Boards of KiCad 8, 9 and 10 (A151). The same small board, as each of them writes it.

use allsmith_electronics_model::{AreaFill, AreaJoin, AreaKind, Islands, Openings};

use super::{
    compare::differences,
    measured::MeasuredBoard,
    ours::measured,
    support::{LAMPS, length, mm, net, read_file},
};

#[test]
fn boards_of_all_versions_lie_where_kicad_has_them() {
    let kicad: MeasuredBoard = serde_json::from_str(include_str!("files/lamp.json")).unwrap();
    for lamp in LAMPS {
        let read = read_file(lamp).unwrap();
        assert_eq!(read.left_out, []);
        assert_eq!(differences(&kicad, &measured(&read.state(), &kicad)), Vec::<String>::new());
    }
}

#[test]
fn boards_of_all_versions_have_the_same_settings() {
    let fill = AreaFill {
        clearance: length(0.3),
        min_width: length(0.2),
        pads: AreaJoin::Spokes,
        spoke_gap: length(0.4),
        spoke_width: length(0.35),
        islands: Islands::Remove,
    };
    for lamp in LAMPS {
        let board = read_file(lamp).unwrap().board;
        assert_eq!((board.name.as_str(), board.thickness), ("board", length(1.2)));
        let openings = Openings { mask_margin: length(0.05), covers_vias: [false, false], ..Openings::default() };
        assert_eq!(board.openings, openings);
        assert_eq!(board.areas[0].kind, AreaKind::Copper { net: net("GND"), priority: 1, fill });
    }
}

/// Release candidates of KiCad 9.0.0 wrote settings of teardrops without the bracket before `filter_ratio`. KiCad reads
/// them, and so everything after them has to be there.
#[test]
fn a_bracket_that_kicad_9_forgot_ends_nothing() {
    let teardrops = "(teardrops (max_width 2) (curved_edges no)filter_ratio 0.9) (enabled yes))";
    let pad = |number: u8| {
        format!("(pad \"{number}\" smd rect (at {number} 0) (size 1 1) (layers \"F.Cu\") {teardrops} (net 1 \"A\"))\n")
    };
    let via =
        |x: u8| format!("(via (at {x} 100) (size 0.6) (drill 0.3) (layers \"F.Cu\" \"B.Cu\") {teardrops} (net 1))\n");
    let read = read_file(&format!(
        "(kicad_pcb (version 20241229) (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal)) (setup (aux_axis_origin 100 100))
        (net 1 \"A\") (footprint \"F\" (at 100 100)
        {}{}) {}{})",
        pad(1),
        pad(2),
        via(110),
        via(120)
    ))
    .unwrap();
    assert_eq!(read.footprints[0].pads.iter().map(|pad| pad.at).collect::<Vec<_>>(), [mm(1.0, 0.0), mm(2.0, 0.0)]);
    let vias: Vec<_> = read.board.vias.iter().map(|via| (via.at, via.net.clone())).collect();
    assert_eq!(vias, [(mm(10.0, 0.0), net("A")), (mm(20.0, 0.0), net("A"))]);
    assert_eq!(read.summary(), [("teardrops", 4, 3)]);
}
