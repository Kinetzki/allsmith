//! T-KICAD-06: a board that is not right is refused, with the place of the mistake or the version that wrote it.

use allsmith_kicad_format::{KicadError, MAX_BYTES};

use super::support::{FILE, LAMPS, board_file, read_file};

const HEAD: &str = "(kicad_pcb (version 20260206)";

fn unreadable(line: u32, reason: &str) -> KicadError {
    KicadError::Unreadable { file: FILE.to_owned(), line, reason: reason.to_owned() }
}

fn version(found: &str) -> KicadError {
    KicadError::Version { file: FILE.to_owned(), found: found.to_owned() }
}

fn error(text: &str) -> Option<KicadError> {
    read_file(text).err()
}

#[test]
fn t_kicad_06_a_board_that_is_not_right_is_refused() {
    let deep = "(".repeat(100_000);
    let cases = [
        (format!("{HEAD}\n(general (thickness 1.6))\n"), unreadable(3, "it ends before its last bracket is closed")),
        (format!("{HEAD}\n(gr_text \"x"), unreadable(2, "a text is not closed on its line")),
        (format!("{HEAD}\n{deep}"), unreadable(2, "its brackets are more than 100 deep")),
        (
            format!("{HEAD}\n(general)))\n\n(net 1 \"A\"))\n"),
            unreadable(2, "it goes on after its last bracket is closed"),
        ),
        (format!("{HEAD})\n\n(net 1 \"A\"))\n"), unreadable(3, "it goes on after its last bracket is closed")),
        (" ".repeat(MAX_BYTES + 1), unreadable(1, "it is larger than 200 MB")),
        ("(kicad_pcb (version 20221018) (layers))".into(), version("7 or older, format 20221018")),
        ("(kicad_pcb (version 4) (host pcbnew 4.0.7) (layers))".into(), version("7 or older, format 4")),
        ("(kicad_pcb (version 20990101) (layers))".into(), version("newer than 10, format 20990101")),
        (
            "(kicad_pcb (version 20990101) (generator_version \"99.0\") (layers))".into(),
            version("99.0, format 20990101"),
        ),
        ("(kicad_pcb (layers))".into(), version("7 or older")),
        (String::new(), unreadable(1, "this is not a board of KiCad")),
        ("PCBNEW-BOARD Version 1".into(), unreadable(1, "this is not a board of KiCad")),
        ("(kicad_sch (version 20250114))".into(), unreadable(1, "this is not a board of KiCad")),
    ];
    for (text, expected) in cases {
        let start: String = text.chars().take(80).collect();
        assert_eq!(error(&text), Some(expected), "{start}");
    }
}

#[test]
fn t_kicad_06_a_mistake_is_named_with_its_line() {
    let cases = [
        ("(segment (start 1 x) (end 2 2))", "`x` is not a number"),
        ("(segment (start 1) (end 2 2))", "something is missing in `start`"),
        ("(segment (start 1 1) (layer \"F.Cu\"))", "`segment` has no `end`"),
        ("(arc (start 1 1) (end 2 2) (layer \"F.Cu\"))", "`arc` has no `mid`"),
        ("(segment (start 1 1) (end 2 2) (net 7))", "the board has no net with the number 7"),
        ("(net GND \"GND\")", "`GND` is not the number of a net"),
        ("(layers (0 \"F.Cu\" signal))", "a board has an even number of copper layers from 2 to 32, not 1"),
        ("(gr_arc (start 1 1) (end 2 2) (layer \"F.SilkS\"))", "`gr_arc` has no `mid`"),
        ("(gr_curve (pts (xy 1 1)) (layer \"F.SilkS\"))", "a curve needs exactly four points"),
        ("(gr_rect (start 1 1) (end 2 2) (fill maybe))", "`maybe` is no filling"),
        ("(zone (priority -1))", "`-1` is no priority"),
        ("(zone (polygon (pts (point 1 1))))", "an outline holds something other than points and arcs"),
        ("(via (at 1 1) (tenting (side yes)))", "a via is closed on its front or its back"),
        ("(via (at 1 1) (capping maybe))", "`maybe` is neither yes, no nor none"),
        ("(footprint \"F\" (pad \"1\" glued rect))", "`glued` is no kind of pad"),
        ("(footprint \"F\" (fp_line (start 5000 0) (end 0 0)))", "5000 mm is more than the 1000 mm allowed"),
    ];
    for (contents, reason) in cases {
        assert_eq!(error(&board_file(&format!("\n{contents}"))), Some(unreadable(3, reason)), "{contents}");
    }
    let footprints = "(footprint \"F\")\n".repeat(5_001);
    assert_eq!(error(&board_file(&footprints)), Some(unreadable(5_002, "it has more than 5000 footprints")));
}

#[test]
fn t_kicad_06_a_board_can_be_cut_off_anywhere() {
    for lamp in LAMPS.map(str::trim_end) {
        for end in (0..lamp.len()).step_by(7) {
            assert!(read_file(&lamp[..end]).is_err(), "{end}");
        }
    }
}

/// Whatever comes out, it has to come out.
#[test]
#[ignore = "slow"]
fn t_kicad_06_a_single_wrong_sign_on_a_board_is_no_danger() {
    let lamp = LAMPS[0];
    for at in (0..lamp.len()).step_by(3) {
        for sign in ["(", ")", "\"", "-", "9", "\\", "\n"] {
            let _ = read_file(&[&lamp[..at], sign, &lamp[at + 1..]].concat());
        }
    }
}
