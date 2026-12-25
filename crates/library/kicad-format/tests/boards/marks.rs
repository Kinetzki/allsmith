//! T-KICAD-11 and T-KICAD-12: marks and 3D shapes of footprints on a board.

use allsmith_electronics_model::{Mount, Presence};

use super::support::read;

#[test]
fn t_kicad_11_a_shape_from_elsewhere_is_listed_and_not_opened() {
    let paths = ["${KIPRJMOD}/../secret.step", "C:/secret.step", "/etc/shape.step", r"\\\\server\\share\\shape.step"];
    for path in paths {
        let read = read(&format!("(footprint \"F\" (at 100 100)\n(model \"{path}\" (offset (xyz 0 0 0))))"));
        assert_eq!(read.footprints[0].models, [], "{path}");
        assert_eq!(read.summary(), [("3D shapes from elsewhere", 1, 3)], "{path}");
    }
}

#[test]
fn t_kicad_12_every_component_keeps_its_own_marks() {
    let everywhere = Presence { on_board: true, in_bill: true, in_placement: true };
    let cases = [
        ("smd", everywhere, true),
        ("smd exclude_from_bom", Presence { in_bill: false, ..everywhere }, true),
        ("smd exclude_from_pos_files", Presence { in_placement: false, ..everywhere }, true),
        ("smd board_only exclude_from_bom dnp", Presence { in_bill: false, ..everywhere }, false),
    ];
    let footprint = |(marks, _, _): &(&str, _, _)| format!("(footprint \"F\" (at 100 100) (attr {marks}))\n");
    let read = read(&cases.iter().map(footprint).collect::<String>());
    let found: Vec<_> = read.board.loose.iter().map(|loose| (loose.presence, loose.fitted)).collect();
    assert_eq!(found, cases.map(|(_, presence, is_fitted)| (presence, is_fitted)));
    // They are the same footprint nevertheless, which has the marks of the first one.
    assert_eq!(read.footprints.len(), 1);
    assert_eq!((read.footprints[0].presence, read.footprints[0].mount), (everywhere, Mount::Surface));
    assert_eq!(read.left_out, []);
}

#[test]
fn t_kicad_12_a_plated_hole_has_copper_on_every_layer_like_in_kicad() {
    let pad = |kind: &str| {
        format!("(pad \"1\" {kind} circle (at 0 0) (size 2 2) (drill 1) (layers \"F.Cu\" \"B.Cu\" \"F.Mask\"))")
    };
    let read = read(&format!("(footprint \"F\" (at 100 100) {} {})", pad("thru_hole"), pad("np_thru_hole")));
    let layers: Vec<_> = read.footprints[0].pads.iter().map(|pad| pad.layers.names()).collect();
    assert_eq!(layers, [vec!["*.Cu", "F.Mask"], vec!["F.Cu", "B.Cu", "F.Mask"]]);
}

#[test]
fn t_kicad_12_pads_of_a_net_tie_stay_together() {
    let pad = |number: &str, net: &str| {
        format!("(pad \"{number}\" smd rect (at {number} 0) (size 1 1) (layers \"F.Cu\") (net \"{net}\"))")
    };
    let pads = pad("1", "GND") + &pad("2", "GNDA");
    let read = read(&format!("(footprint \"F\" (at 100 100) (net_tie_pad_groups \"1, 2\") {pads})"));
    assert_eq!(read.footprints[0].net_ties, [["1", "2"]]);
    assert_eq!(read.left_out, []);
}
