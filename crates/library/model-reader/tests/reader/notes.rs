use allsmith_model_reader::Model;

use crate::read_file;

fn notes(file: &str) -> Vec<Vec<String>> {
    read_file(file).models.into_iter().map(|model| model.notes).collect()
}

#[test]
fn t_reader_13_comments_at_a_part_come_along() {
    let file = "\
* About the file

*********************************
*       An amplifier            *
*********************************
* connections:   in
*                | ground
*                | | output
*                | | |
.subckt AMP      1 2 3
*$
* Node 1 -> IN

+ PARAMS: gain=2
*\tand\x07more
E1 3 2 1 2 {gain}
* inside
.ends
* PINOUT 1 2
.subckt NEXT 1 2
R1 1 2 1k
.ends
";
    let expected = [
        "      An amplifier",
        "connections:   in",
        "               | ground",
        "               | | output",
        "Node 1 -> IN",
        "and more",
    ];
    assert_eq!(notes(file), [&expected[..], &["PINOUT 1 2"]]);
    let Model { lines, .. } = read_file(file).models.remove(0);
    assert_eq!(lines, [".subckt AMP 1 2 3 gain=2", "E1 3 2 1 2 {gain}", ".ends AMP"]);
}

#[test]
fn t_reader_13_below_a_model_statement_the_next_one_begins() {
    let file = "* A diode\n.model D1 D\n* A transistor\n.model Q1 NPN\n* the end";
    assert_eq!(notes(file), [["A diode"], ["A transistor"]]);
}

#[test]
fn t_reader_13_the_nearest_lines_are_kept() {
    let rows = |name: &str, count: usize| (1..=count).map(|row| format!("* {name} {row}\n")).collect::<String>();
    let part = |above, below| {
        let file = format!("{}.subckt x a b\n{}R1 a b 1k\n.ends", rows("above", above), rows("below", below));
        notes(&file).remove(0)
    };
    let found = part(50, 10);
    assert_eq!((found.len(), &*found[0], &*found[29], &*found[30]), (40, "above 21", "above 50", "below 1"));
    let found = part(1, 50);
    assert_eq!((found.len(), &*found[0], &*found[39]), (40, "below 1", "below 40"));
    let long = format!("*{}\n.model D1 D", "ä".repeat(100_000));
    assert_eq!(notes(&long), [["ä".repeat(200)]]);
}
