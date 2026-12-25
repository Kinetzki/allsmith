//! T-DSN-02: names that would break the file.

use allsmith_copper_geometry::testing::{Scene, footprint, mm, placed, rectangle, round, surface_pad};
use allsmith_electronics_model::Side;
use allsmith_electronics_state::PlacedFootprint;

use crate::support::{board, input_with, routed};

/// Two nets whose names begin like this. Everything else that has a name gets it too.
fn named(name: &str) -> Scene {
    let mut scene = board(2);
    let nets = [format!("{name} 1"), format!("{name} 2")];
    for (index, net) in nets.iter().enumerate() {
        for y in [0.0, 5.0] {
            let mut own = footprint(vec![surface_pad(round(0.5))]);
            own.name = name.into();
            own.pads[0].number = name.into();
            scene.footprint(PlacedFootprint {
                reference: name.into(),
                value: name.into(),
                nets: vec![Some(net.as_str().into())],
                ..placed(own, mm(index as f64, y), 0, Side::Front)
            });
        }
        scene.area_of(net, &["B.Cu"], &rectangle([index as f64, 0.0], [index as f64 + 0.5, 5.0])).name = name.into();
    }
    scene.class(0.3, &[&nets[0]]);
    scene.board.rules.classes[0].name = name.into();
    scene.board.name = name.into();
    scene
}

#[test]
fn t_dsn_02_no_name_gets_into_the_file_and_every_track_back_to_its_net() {
    let harmless = String::from_utf8(input_with(&named("SDA"), Vec::new(), None).file).unwrap();
    assert!(!harmless.contains("SDA"));
    let result = "(net N1 (wire (path L1 2000 0 0 0 50000) (type protect)) (via V1 0 20000 (type protect)))
        (net N2 (wire (path L2 2000 10000 0 10000 50000) (type protect)))";
    for (kind, name) in [
        ("quotes", "SDA\\"),
        ("quotes", "\"SDA"),
        ("quotes", "S'D\"A"),
        ("brackets", "(SDA"),
        ("brackets", "SDA) (net N1"),
        ("brackets", "))))"),
        ("spaces", " S D A"),
        ("spaces", "SDA\n(type fix)\t"),
        ("unicode", "Ω_µ·²"),
        ("unicode", "データ\u{202e}𝄞"),
        ("one of the file's own", "N1"),
        ("one of the file's own", "N1-P1"),
        ("nothing", ""),
    ] {
        let input = input_with(&named(name), Vec::new(), None);
        assert_eq!(String::from_utf8(input.file.clone()).unwrap(), harmless, "{kind}: {name:?}");
        let routed = routed(&input, result).unwrap();
        let nets = [format!("{name} 1"), format!("{name} 2")].map(|net| Some(net.as_str().into()));
        assert_eq!(routed.tracks.iter().map(|track| track.net.clone()).collect::<Vec<_>>(), nets, "{kind}: {name:?}");
        assert_eq!(routed.vias[0].net, nets[0], "{kind}: {name:?}");
    }
}
