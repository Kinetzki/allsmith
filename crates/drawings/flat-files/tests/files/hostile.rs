//! Files that are broken, or made to harm.

use std::time::{Duration, Instant};

use allsmith_flat_files::{MAX_FILE_BYTES, NotRead, read};

use crate::drawing::{Drawing, tags};

const LONGEST: Duration = Duration::from_secs(1);

/// The error, which has to come soon.
#[track_caller]
fn refused(bytes: &[u8]) -> NotRead {
    let begun = Instant::now();
    let error = read(bytes, None).expect_err("this file should be refused");
    assert!(begun.elapsed() < LONGEST, "took {:?}: {error}", begun.elapsed());
    error
}

#[track_caller]
fn reason(drawing: &Drawing) -> String {
    refused(&drawing.bytes()).to_string()
}

fn everything() -> Drawing {
    Drawing::of(&[
        "0 LINE|8 0|10 0|20 0|11 5.25|21 5",
        "0 CIRCLE|8 0|10 0|20 0|40 5",
        "0 LWPOLYLINE|8 0|90 2|70 1|10 0|20 0|42 1|10 5|20 5",
        "0 SPLINE|8 0|70 8|71 2|72 6|73 3|40 0|40 0|40 0|40 1|40 1|40 1|10 0|20 0|10 5|20 5|10 10|20 0",
        "0 POLYLINE|8 0|66 1|70 0",
        "0 VERTEX|8 0|10 0|20 9",
        "0 VERTEX|8 0|10 7|20 9",
        "0 SEQEND|8 0",
        "0 INSERT|8 0|2 A|10 5|20 5|41 2|42 2|50 45",
        "0 MTEXT|8 0|1 text",
    ])
    .block("A", &["0 ARC|8 0|10 0|20 0|40 5|50 0|51 90"])
    .layer("0", 7, 0)
    .in_unit(4)
}

#[test]
fn t_flatfile_03_a_file_that_is_cut_off_anywhere_is_refused() {
    let whole = everything().bytes();
    read(&whole, None).unwrap();
    let end = whole.len() - "\n".len();
    for length in (0..end).step_by(if cfg!(debug_assertions) { 7 } else { 1 }).chain(0..end / 100 * 100) {
        refused(&whole[..length]);
    }
}

#[test]
fn t_flatfile_03_random_bytes_never_end_in_a_panic() {
    let mut state = 0x9E37_79B9_7F4A_7C15_u64;
    let mut random = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    for _ in 0..50 {
        let bytes: Vec<u8> = (0..2_000).map(|_| random() as u8).collect();
        refused(&bytes);
    }
    // Some of the values are changed, and all codes stay where they are.
    let whole = String::from_utf8(everything().bytes()).unwrap();
    let odd =
        ["", "-1", "0", "1e308", "-1e308", "nan", "inf", "LINE", "ENDSEC", "EOF", "VERTEX", "9999999999", "-0", "A"];
    for _ in 0..3_000 {
        let mut lines: Vec<&str> = whole.lines().collect();
        for _ in 0..=random() % 3 {
            let line = random() as usize % lines.len();
            lines[line] = odd[random() as usize % odd.len()];
        }
        let begun = Instant::now();
        let _ = read(lines.join("\n").as_bytes(), None);
        assert!(begun.elapsed() < LONGEST);
    }
}

#[test]
fn t_flatfile_03_a_block_that_contains_itself_is_named() {
    let insert = |name: &str| format!("0 INSERT|2 {name}|10 1|20 1");
    let (a, b) = (insert("Part"), insert("Other"));
    let itself = Drawing::of(&[&a]).block("PART", &[&a]);
    assert!(reason(&itself).contains("the block Part contains itself"), "{}", reason(&itself));
    let in_turn = Drawing::of(&[&a]).block("Part", &[&b]).block("Other", &["0 LINE|10 0|20 0|11 5|21 5", &a]);
    assert!(reason(&in_turn).contains("contains itself"), "{}", reason(&in_turn));
}

#[test]
fn t_flatfile_03_numbers_that_are_none_are_refused_with_their_line() {
    for (number, why) in
        [("nan", "is not a number"), ("inf", "is not a number"), ("1e308", "is too large"), ("5,5", "is not a number")]
    {
        let reason = reason(&Drawing::of(&[&format!("0 LINE|10 {number}|20 0|11 5|21 5")]));
        assert!(reason.contains(&format!("\"{number}\" {why}")) && reason.contains("line "), "{reason}");
    }
    let far = reason(&Drawing::of(&["0 LINE|10 0|20 0|11 5e11|21 5"]));
    assert!(far.contains("too far away"), "{far}");
    // Nobody reads the numbers of what is left out.
    let mut drawing = everything();
    drawing.entities.push_str(&tags("0 MTEXT|10 nan|20 1e308"));
    read(&drawing.bytes(), None).unwrap();
}

#[test]
fn t_flatfile_03_too_much_is_refused() {
    let lines = |count: usize| -> Vec<String> {
        (0..count).map(|index| format!("0 LINE|10 {index}|20 0|11 {index}|21 5")).collect()
    };
    let drawn = |count| {
        let lines = lines(count);
        Drawing::of(&lines.iter().map(String::as_str).collect::<Vec<_>>()).bytes()
    };
    assert_eq!(read(&drawn(4_000), None).unwrap().curves.len(), 4_000);
    let error = refused(&drawn(4_001));
    assert_eq!(error, NotRead::TooManyCurves { count: 4_001 });
    assert_eq!(error.to_string(), "the file has 4001 curves, but only 4000 can be taken");

    let mut large = drawn(1);
    large.resize(MAX_FILE_BYTES + 1, b' ');
    assert_eq!(refused(&large), NotRead::TooLarge);

    // Their list would fill the memory, although none of it is drawn.
    let repeated = |entity: &str, more: &str, count: usize| {
        let entities = tags(entity) + &tags(more).repeat(count);
        read(&Drawing { entities, ..Drawing::default() }.bytes(), None).unwrap_err().to_string()
    };
    let objects = repeated("0 POINT", "0 POINT", 200_000);
    assert!(objects.contains("more than 200000 objects"), "{objects}");
    let object = repeated("0 LWPOLYLINE|70 0", "10 0|20 0", 200_000);
    assert!(object.contains("is too long"), "{object}");
}

/// Each of them is a small file that stands for more than any computer can draw.
#[test]
fn t_flatfile_03_blocks_that_multiply_are_refused_soon() {
    let copies = |name: &str| format!("0 INSERT|2 {name}|10 0|20 0|70 1000|71 1000|44 1|45 1");
    let nested = (0..8).fold(Drawing::of(&[&copies("B0")]), |drawing, level| {
        drawing.block(&format!("B{level}"), &[&copies(&format!("B{}", level + 1))])
    });
    assert!(reason(&nested).contains("copies"), "{}", reason(&nested));
    let nothing = Drawing::of(&["0 INSERT|2 A|10 0|20 0|70 2000000000|71 2000000000"]).block("A", &[]);
    assert!(reason(&nothing).contains("copies"), "{}", reason(&nothing));
    let lines = Drawing::of(&[&copies("A")]).block("A", &["0 LINE|10 0|20 0|11 5|21 5"]);
    let error = refused(&lines.bytes());
    assert_eq!(error.to_string(), "the file has more than 50000 curves, but only 4000 can be taken");
    // Each larger than the one around it.
    let grows = |name: &str| format!("0 INSERT|2 {name}|10 1e9|20 0|41 1e9|42 1e9");
    let growing = Drawing::of(&[&grows("A")]).block("A", &[&grows("B")]).block("B", &["0 CIRCLE|10 0|20 0|40 5"]);
    assert!(reason(&growing).contains("too large"), "{}", reason(&growing));
}

#[test]
fn t_flatfile_03_a_curve_that_would_become_too_many_lines_is_refused_soon() {
    let ellipse = Drawing::of(&["0 ELLIPSE|10 0|20 0|11 9e10|21 0|40 0.5|41 0|42 6.283185307179586"]);
    assert_eq!(refused(&ellipse.bytes()), NotRead::TooManyCurves { count: 50_001 });
    let spline = "0 SPLINE|70 8|71 2|40 0|40 0|40 0|40 1|40 1|40 1|10 0|20 0|10 9e10|20 9e10|10 1e10|20 0";
    assert_eq!(refused(&Drawing::of(&[spline]).bytes()), NotRead::TooManyCurves { count: 50_001 });
    let arc = "0 LWPOLYLINE|90 2|70 0|10 0|20 0|42 0.5|10 9e10|20 0";
    assert_eq!(refused(&Drawing::of(&[arc]).bytes()), NotRead::TooManyCurves { count: 50_001 });
}

#[test]
fn t_flatfile_03_other_files_are_told_by_their_beginning() {
    for (bytes, expected) in [
        (&b"AutoCAD Binary DXF\r\n\x1a\0\0\0SECTION\0"[..], "binary DXF"),
        (b"AC1032\0\0\0\0", "DWG"),
        (b"%PDF-1.7\n", "PDF"),
        (b"<?xml version=\"1.0\"?><svg/>", "SVG"),
        (b"PK\x03\x04\x14\0", "ZIP"),
        (b"", "ends in the middle"),
        (b"solid cube\nfacet normal 0 0 1\n", "line 1"),
    ] {
        let error = refused(bytes).to_string();
        assert!(error.contains(expected), "{error}");
    }
}
