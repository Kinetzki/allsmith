//! T-KICAD-08: a board without a schematic. Its components belong to it alone and keep their nets (A152).

use std::collections::BTreeMap;

use allsmith_electronics_model::{Angle, Side};

use super::support::{LAMPS, mm, read, read_file};

#[test]
fn t_kicad_08_components_belong_to_the_board_and_keep_their_nets() {
    for lamp in LAMPS {
        let read = read_file(lamp).unwrap();
        assert_eq!((read.board.circuit, read.board.placements.len()), (None, 0));
        let loose: Vec<_> =
            read.board.loose.iter().map(|loose| (&*loose.reference, &*loose.value, loose.side)).collect();
        assert_eq!(loose, [("R1", "330", Side::Front), ("D1", "red", Side::Back), ("J1", "Conn_01x03", Side::Front)]);
        let nets = |reference: &str| -> BTreeMap<String, String> {
            let pads = &read.loose(reference).pads;
            pads.iter().map(|(number, net)| (number.clone(), net.to_string())).collect()
        };
        let expected = BTreeMap::from([("1".into(), "LED".into()), ("2".into(), "GND".into())]);
        assert_eq!((nets("R1"), nets("D1")), (expected.clone(), expected));
        // The third pin leads nowhere, for which KiCad makes up a name.
        assert_eq!(nets("J1"), BTreeMap::from([("1".into(), "GND".into()), ("2".into(), "LED".into())]));
    }
}

#[test]
fn t_kicad_08_components_lie_where_kicad_has_them() {
    let read = read_file(LAMPS[2]).unwrap();
    let place = |reference: &str| {
        let loose = read.loose(reference);
        (loose.at, loose.angle, loose.locked)
    };
    // The lower left corner of the edge lies at 100, 120.
    assert_eq!(place("R1"), (mm(10.0, 15.0), Angle::from_degrees(90), false));
    assert_eq!(place("D1"), (mm(20.0, 10.0), Angle::ZERO, false));
    assert_eq!(place("J1"), (mm(5.0, 10.0), Angle::ZERO, true));
}

/// KiCad writes this on the board for a component without a value. Without a component it is a text like others.
#[test]
fn t_kicad_05_a_component_without_a_value_has_none_on_the_board() {
    for (path, value) in [("(path \"/1\")", ""), ("", "~")] {
        let field = "(property \"Value\" \"~\" (at 0 0 0) (layer \"F.Fab\"))";
        let read = read(&format!("(footprint \"F\" (at 100 100) {path} {field})"));
        assert_eq!(read.board.loose[0].value, value);
    }
}

/// Descriptions that come from other programs can be longer than ours.
#[test]
fn t_kicad_08_a_long_description_does_not_cost_the_component() {
    for (length, kept) in [(1_000, 1_000), (1_001, 1_000)] {
        let read = read(&format!("(footprint \"F\" (at 110 110) (descr \"{}\"))", "ü".repeat(length)));
        assert_eq!(read.board.loose.len(), 1);
        assert_eq!(read.footprints[0].description, "ü".repeat(kept));
    }
}

#[test]
fn t_kicad_08_pads_with_one_number_share_the_first_net() {
    let pad = |number: &str, net: &str| {
        format!("(pad \"{number}\" smd rect (at 0 0) (size 1 1) (layers \"F.Cu\") (net \"{net}\"))")
    };
    let cases = [
        (pad("1", "A") + &pad("1", "B") + &pad("2", "B"), vec![("1", "A"), ("2", "B")], 1),
        (pad("1", "") + &pad("1", "B"), vec![("1", "B")], 1),
        (pad("1", "A") + &pad("1", "A"), vec![("1", "A")], 0),
        (pad("", "A") + &pad("", "A"), vec![("", "A")], 0),
        (pad("", "A") + &pad("", "B"), vec![], 1),
        (pad("1", "unconnected-(U1-Pad1)"), vec![], 0),
        (pad("1", "unconnected-(U1-Pad1)") + &pad("1", "unconnected-(U1-Pad1)_1"), vec![], 0),
        (pad("1", "unconnected-(U1-Pad1)") + &pad("1", "B"), vec![("1", "B")], 1),
    ];
    for (pads, nets, listed) in cases {
        let read = read(&format!("(footprint \"F\" (at 100 100) {pads})"));
        let found: Vec<_> = read.board.loose[0].pads.iter().map(|(number, net)| (&**number, net.as_str())).collect();
        assert_eq!((found, read.left_out.len()), (nets, listed), "{pads}");
    }
}
