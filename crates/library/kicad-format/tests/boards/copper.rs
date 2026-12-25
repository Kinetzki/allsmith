//! T-KICAD-07: tracks and vias on a board with many layers. Curves become straight pieces (A127).

use allsmith_electronics_model::{CopperLayer, Layer, LayerDrawing, Shape, Side};

use super::support::{length, mm, net, read, read_file};

/// KiCad's names for the copper layers of this board, from the front.
const TWELVE: [&str; 12] = [
    "F.Cu", "In1.Cu", "In2.Cu", "In3.Cu", "In4.Cu", "In5.Cu", "In6.Cu", "In7.Cu", "In8.Cu", "In9.Cu", "In10.Cu", "B.Cu",
];

fn board_of_twelve_layers(contents: &str) -> String {
    let layers: String = TWELVE.iter().map(|name| format!("(0 \"{name}\" signal)")).collect();
    format!(
        "(kicad_pcb (version 20260206) (layers {layers} (5 \"F.SilkS\" user)) (setup (aux_axis_origin 100 100)) {contents})"
    )
}

fn layer(name: &str) -> CopperLayer {
    name.parse().unwrap()
}

#[test]
fn t_kicad_07_all_layers_of_a_board_are_there() {
    let track =
        |name: &&str| format!("(segment (start 100 100) (end 110 100) (width 0.2) (layer \"{name}\") (net \"\"))");
    let tracks: String = TWELVE.iter().map(track).collect();
    let read = read_file(&board_of_twelve_layers(&tracks)).unwrap();
    assert_eq!(read.board.copper_layers, 12);
    assert_eq!(read.board.tracks.iter().map(|track| track.layer).collect::<Vec<_>>(), TWELVE.map(layer));
    assert_eq!(read.left_out, []);
}

#[test]
fn t_kicad_07_a_curved_track_becomes_straight_pieces() {
    // A quarter of a circle around the origin with a radius of 10 mm.
    let read = read(
        "(arc (start 110 100) (mid 107.071068 92.928932) (end 100 90) (width 0.25) (layer \"B.Cu\") (net \"CLOCK\"))",
    );
    let tracks = &read.board.tracks;
    assert_eq!((tracks[0].from, tracks[tracks.len() - 1].to), (mm(10.0, 0.0), mm(0.0, 10.0)));
    assert!(tracks.windows(2).all(|pair| pair[0].to == pair[1].from));
    let center = mm(0.0, 0.0);
    for track in tracks {
        let half = mm((track.from.mm()[0] + track.to.mm()[0]) / 2.0, (track.from.mm()[1] + track.to.mm()[1]) / 2.0);
        assert!((track.from.distance(center) - 10e6).abs() < 2.0, "{track:?}");
        assert!((0.0..=900.0).contains(&(10e6 - half.distance(center))), "{track:?}");
        assert_eq!((track.layer, track.width, &track.net), (CopperLayer::BACK, length(0.25), &net("CLOCK")));
    }
    // A piece that is 0.9 µm away from this curve in its middle covers 1.537 degrees.
    assert_eq!(tracks.len(), 59);
    assert_eq!(read.left_out, []);
}

#[test]
fn t_kicad_07_a_curve_that_ends_where_it_starts_is_a_circle() {
    let read = read("(arc (start 110 100) (mid 90 100) (end 110 100) (width 0.2) (layer \"F.Cu\") (net \"\"))");
    let tracks = &read.board.tracks;
    assert_eq!(tracks[0].from, tracks[tracks.len() - 1].to);
    let around: f64 = tracks.iter().map(|track| track.from.distance(track.to)).sum();
    assert!((62.8e6..62.84e6).contains(&around), "{around}");
}

#[test]
fn t_kicad_07_vias_end_where_they_did() {
    let cases = [
        ("", "\"F.Cu\" \"B.Cu\"", ["F.Cu", "B.Cu"]),
        // KiCad drills such a via through everything, whatever the file names.
        ("", "\"F.Cu\" \"In3.Cu\"", ["F.Cu", "B.Cu"]),
        ("blind", "\"F.Cu\" \"In2.Cu\"", ["F.Cu", "In2.Cu"]),
        ("blind", "\"B.Cu\" \"In9.Cu\"", ["In9.Cu", "B.Cu"]),
        ("buried", "\"In3.Cu\" \"In8.Cu\"", ["In3.Cu", "In8.Cu"]),
        ("buried", "\"In8.Cu\" \"In3.Cu\"", ["In3.Cu", "In8.Cu"]),
    ];
    for (kind, layers, ends) in cases {
        let via = format!("(via {kind} (at 103 98) (size 0.6) (drill 0.3) (layers {layers}) (net \"GND\"))");
        let read = read_file(&board_of_twelve_layers(&via)).unwrap();
        let via = &read.board.vias[0];
        assert_eq!([via.from, via.to], ends.map(layer), "{kind} {layers}");
        assert_eq!((via.at, via.diameter, via.hole, &via.net), (mm(3.0, 2.0), length(0.6), length(0.3), &net("GND")));
        assert_eq!(read.left_out, []);
    }
}

#[test]
fn a_track_without_solder_mask_has_an_opening_beside_it() {
    let track = "(start 101 101) (end 103 102) (width 0.3)";
    let cases = [
        ("(solder_mask_margin 0.1)", 0.0, 0.5),
        ("", 0.05, 0.4),
        ("(solder_mask_margin 0)", 0.05, 0.3),
        ("(solder_mask_margin -0.2)", 0.0, 0.0),
    ];
    for (margin, of_board, width) in cases {
        let read = read(&format!(
            "(setup (pad_to_mask_clearance {of_board})) (segment {track} (layers \"B.Cu\" \"B.Mask\") {margin} (net \"A\"))"
        ));
        let opening = LayerDrawing {
            layer: Layer::Mask(Side::Back),
            shape: Shape::Lines { points: vec![mm(1.0, -1.0), mm(3.0, -2.0)] },
            width: length(width),
            filled: false,
        };
        let [drawing] = read.board.drawings.as_slice() else { panic!("{margin}: {:?}", read.board.drawings) };
        assert_eq!((&drawing.drawing, &drawing.net), (&opening, &None), "{margin}");
        assert_eq!(read.board.tracks[0].layer, CopperLayer::BACK);
        assert_eq!(read.summary(), [("openings in the solder mask along tracks", 1, 2)]);
    }
}
