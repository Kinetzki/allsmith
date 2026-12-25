//! What the nets of a board are called. Two of them never become one (A118).

use allsmith_electronics_model::NetName;
use allsmith_kicad_format::KicadError;

use super::support::{FILE, Read, net, read, read_file};

fn via(net: &str) -> String {
    format!("(via (at 110 110) (size 0.6) (drill 0.3) (layers \"F.Cu\" \"B.Cu\") {net})\n")
}

fn nets_of_vias(read: &Read) -> Vec<&str> {
    read.board.vias.iter().map(|via| via.net.as_ref().map_or("", NetName::as_str)).collect()
}

#[test]
fn nets_of_the_top_sheet_lose_their_slash() {
    let cases: [(&[&str], &[&str]); 9] = [
        (&["GND", "/SDA", "/Supply/VIN", "Net-(R1-Pad1)"], &["GND", "SDA", "/Supply/VIN", "Net-(R1-Pad1)"]),
        (&["/SDA", "SDA"], &["/SDA", "SDA"]),
        (&["unconnected-(U1-NC-Pad3)", ""], &["", ""]),
        // KiCad shows the letters of its escapes. A slash that someone wrote does not name a sheet.
        (&["D{slash}C", "/A{slash}B", "/~{RESET}"], &["D/C", "A/B", "~{RESET}"]),
        (&["/A{slash}B", "A{slash}B"], &["/A/B", "A/B"]),
        (&["/A{slash}B", "/A/B"], &["A/B", "/A/B"]),
        // Names that look the same get numbers, in the order of the alphabet.
        (&["A{slash}B", "A/B"], &["A/B_2", "A/B"]),
        (&["A{slash}B", "A/B", "A/B_2"], &["A/B_3", "A/B", "A/B_2"]),
        (&["/"], &["/"]),
    ];
    for (names, expected) in cases {
        let mut vias: Vec<String> = names.iter().map(|name| via(&format!("(net \"{name}\")"))).collect();
        assert_eq!(nets_of_vias(&read(&vias.concat())), expected, "{names:?}");
        vias.reverse();
        let mut found = read(&vias.concat());
        found.board.vias.reverse();
        assert_eq!(nets_of_vias(&found), expected, "{names:?} in the opposite order");
    }
}

#[test]
fn everything_on_a_net_has_the_same_name_for_it() {
    let square = "(polygon (pts (xy 110 110) (xy 120 110) (xy 120 120)))";
    let read = read(&format!(
        "{}
        (segment (start 110 110) (end 120 110) (width 0.2) (layer \"F.Cu\") (net \"/SDA\"))
        (arc (start 110 110) (mid 111 111) (end 112 110) (width 0.2) (layer \"F.Cu\") (net \"/SDA\"))
        (zone (net \"/SDA\") (layer \"F.Cu\") {square})
        (gr_line (start 110 110) (end 120 110) (width 0.2) (layer \"F.Cu\") (net \"/SDA\"))
        (footprint \"F\" (at 110 110) (pad \"1\" smd rect (at 0 0) (size 1 1) (layers \"F.Cu\") (net \"/SDA\")))",
        via("(net \"/SDA\")")
    ));
    let board = &read.board;
    assert!(board.tracks.len() > 2);
    assert_eq!((board.vias.len(), board.areas.len(), board.drawings.len(), board.loose.len()), (1, 1, 1, 1));
    // One for each of them.
    assert_eq!(board.nets().count(), board.tracks.len() + 4);
    assert!(board.nets().all(|name| Some(name) == net("SDA").as_ref()));
}

#[test]
fn nets_with_numbers_have_the_names_of_the_list() {
    let board = |contents: &str| {
        format!(
            "(kicad_pcb (version 20241229) (layers (0 \"F.Cu\" signal) (2 \"B.Cu\" signal))
            (net 0 \"\") (net 1 \"GND\") (net 2 \"/SDA\") (net 7 \"5\") (net 8 \"unconnected-(U1-Pad8)\")
            {contents})"
        )
    };
    let vias = ["(net 1)", "(net 2)", "(net 7)", "(net 8)", "(net 0)", "(net -1)", ""].map(via).concat();
    assert_eq!(nets_of_vias(&read_file(&board(&vias)).unwrap()), ["GND", "SDA", "5", "", "", "", ""]);

    let pad =
        "(footprint \"F\" (at 110 110) (pad \"1\" smd rect (at 0 0) (size 1 1) (layers \"F.Cu\") (net 2 \"/SDA\")))";
    assert_eq!(read_file(&board(pad)).unwrap().board.loose[0].pads["1"].as_str(), "SDA");

    let reason = "the board has no net with the number 3".to_owned();
    let missing = KicadError::Unreadable { file: FILE.to_owned(), line: 3, reason };
    assert_eq!(read_file(&board(&via("(net 3)"))).err(), Some(missing));
}

/// Wires can also join pins that are meant to lead nowhere. KiCad then names their net as it does for a single pin.
#[test]
fn t_kicad_08_pads_that_lead_nowhere_together_are_on_one_net() {
    let pad = |number: &str, net: &str| {
        format!("(pad \"{number}\" smd rect (at 0 0) (size 1 1) (layers \"F.Cu\") (net \"unconnected-({net})\"))")
    };
    let first = pad("1", "U1-A-Pad1") + &pad("2", "U1-A-Pad1") + &pad("3", "U1-B-Pad3") + &pad("4", "U1-C-Pad4");
    let read = read(&format!(
        "(footprint \"F\" (at 110 110) {first}) (footprint \"F\" (at 120 110) {}) {}",
        pad("1", "U1-C-Pad4"),
        ["U1-A-Pad1", "U1-B-Pad3", "U1-C-Pad4"].map(|net| via(&format!("(net \"unconnected-({net})\")"))).concat()
    ));
    let nets = |index: usize| -> Vec<_> {
        read.board.loose[index].pads.iter().map(|(number, net)| (number.as_str(), net.as_str())).collect()
    };
    let [two, three] = ["unconnected-(U1-A-Pad1)", "unconnected-(U1-C-Pad4)"];
    assert_eq!(nets(0), [("1", two), ("2", two), ("4", three)]);
    assert_eq!(nets(1), [("1", three)]);
    assert_eq!(nets_of_vias(&read), [two, "", three]);
}

/// KiCad 10 has no list any more, so a name in quotes stands for itself.
#[test]
fn a_name_can_be_a_number() {
    assert_eq!(nets_of_vias(&read(&(via("(net \"5\")") + &via("(net \"0\")")))), ["5", "0"]);
}
