//! T-KICAD-12: marks that say where a part belongs.

use allsmith_electronics_model::{Mount, Presence};

use crate::parts::support::{footprint, summary, symbol};

const EVERYWHERE: Presence = Presence { on_board: true, in_bill: true, in_placement: true };

#[test]
fn t_kicad_12_marks_of_symbols_are_kept() {
    let cases = [
        ("", EVERYWHERE),
        ("(in_bom yes) (on_board yes) (in_pos_files yes)", EVERYWHERE),
        ("(on_board no)", Presence { on_board: false, ..EVERYWHERE }),
        ("(in_bom no)", Presence { in_bill: false, ..EVERYWHERE }),
        ("(in_pos_files no)", Presence { in_placement: false, ..EVERYWHERE }),
    ];
    for (marks, expected) in cases {
        let reading = symbol(marks);
        assert_eq!(reading.item.part.presence, expected, "{marks}");
        assert_eq!(reading.left_out, []);
    }
}

#[test]
fn t_kicad_12_marks_of_footprints_are_kept() {
    let cases = [
        ("", Mount::Other, EVERYWHERE),
        ("(attr smd)", Mount::Surface, EVERYWHERE),
        ("(attr through_hole)", Mount::ThroughHole, EVERYWHERE),
        ("(attr exclude_from_bom)", Mount::Other, Presence { in_bill: false, ..EVERYWHERE }),
        ("(attr smd exclude_from_pos_files)", Mount::Surface, Presence { in_placement: false, ..EVERYWHERE }),
        (
            "(attr exclude_from_pos_files exclude_from_bom)",
            Mount::Other,
            Presence { on_board: true, in_bill: false, in_placement: false },
        ),
    ];
    for (marks, mount, presence) in cases {
        let reading = footprint(marks);
        assert_eq!((reading.item.part.mount, reading.item.part.presence), (mount, presence), "{marks}");
        assert_eq!(reading.left_out, []);
    }
}

#[test]
fn t_kicad_12_marks_of_footprints_without_a_place_are_listed() {
    let cases = [
        ("board_only", "marks for parts outside the schematic"),
        ("dnp", "marks for parts that are not fitted"),
        ("allow_missing_courtyard", "marks for a missing courtyard"),
        ("allow_soldermask_bridges", "marks for bridges in the solder mask"),
        ("something_new", "unknown marks"),
    ];
    for (mark, what) in cases {
        assert_eq!(summary(&footprint(&format!("(attr smd {mark})")).left_out), [(what, 1, 2)]);
    }
}

#[test]
fn t_kicad_12_pads_of_a_net_tie_stay_together() {
    let pad = |number: &str| format!("(pad \"{number}\" smd rect (at 0 0) (size 1 1) (layers \"F.Cu\"))");
    let pads = ["1", "2", "3", "4,5"].map(pad).join(" ");
    let cases: [(&str, &[&[&str]]); 4] = [
        (r#""1, 2""#, &[&["1", "2"]]),
        (r#""1,2,3""#, &[&["1", "2", "3"]]),
        (r#""1, 2" "3, 4\\,5""#, &[&["1", "2"], &["3", "4,5"]]),
        ("", &[]),
    ];
    for (groups, expected) in cases {
        let reading = footprint(&format!("(net_tie_pad_groups {groups}) {pads}"));
        assert_eq!(reading.item.part.net_ties, expected, "{groups}");
        assert_eq!(reading.left_out, []);
    }
}
