use std::{
    fmt::Write as _,
    time::{Duration, Instant},
};

use allsmith_model_reader::{ModelFile, Refused, read};

use crate::{names, read_file};

const MEGABYTE: usize = 1024 * 1024;
const TOO_LARGE_TOGETHER: &str = "all models of the file together are larger than 32 MB";

fn within(limit: Duration, file: &[u8]) -> Result<ModelFile, Refused> {
    let start = Instant::now();
    let found = read(file);
    assert!(start.elapsed() < limit, "{:?}", start.elapsed());
    found
}

fn soon(file: &[u8]) -> Result<ModelFile, Refused> {
    within(Duration::from_secs(1), file)
}

/// For files that would take a minute or much more if the reader did all that they ask for.
fn in_the_end(file: &str) -> ModelFile {
    within(Duration::from_secs(4), file.as_bytes()).unwrap()
}

fn whole(file: &[u8]) -> String {
    let refused = soon(file).unwrap_err();
    assert_eq!((refused.model, refused.line), (None, None));
    refused.reason
}

#[test]
fn t_reader_07_a_file_that_is_no_model_file_is_refused() {
    let mut large = b".model D1 D\n".to_vec();
    large.resize(2 * MEGABYTE, b'*');
    assert_eq!(names(&soon(&large).unwrap().models), ["D1"]);
    large.push(b'*');
    assert_eq!(whole(&large), "it is larger than 2 MB");
    assert_eq!(whole(b""), "there is no model in it");
    assert_eq!(whole(b"\n\n\r\n   \t"), "there is no model in it");
    assert_eq!(whole(&[0; 100]), "it is not a text file");
    assert_eq!(whole(b".model D1 D\n\0"), "it is not a text file");
    assert_eq!(whole(b"PK\x03\x04 not a text \xff\xfe either"), "there is no model in it");
}

#[test]
fn t_reader_07_a_last_line_without_an_end() {
    assert_eq!(names(&read_file(".model D1 D").models), ["D1"]);
    assert_eq!(names(&read_file(".subckt x a b\nR1 a b 1k\n.ends").models), ["x"]);
    let refused = read(b".model D1 D\n.subckt x a b\n.subckt y a b\nR1 a b 1k\n.ends").unwrap_err();
    assert_eq!(refused.to_string(), "x cannot be used: line 2, `.subckt x a b`: it has no .ends");
}

#[test]
fn t_reader_07_deep_brackets_and_long_chains_are_refused() {
    let deep = "its brackets go too deep into one another";
    let long = "it is longer than 100,000 characters";
    for (count, expected) in [(1_000, deep), (100_000, long)] {
        for (before, behind) in [("(", ")"), ("(", ""), ("-", ""), ("!", ""), ("abs(", ")"), ("1?2:", ""), ("1?", "")] {
            let formula = format!("{}1{}", before.repeat(count), behind.repeat(count));
            let found = soon(format!(".subckt x a b\nB1 a b V={{{formula}}}\n.ends\n.model D1 D").as_bytes()).unwrap();
            assert_eq!(names(&found.models), ["D1"]);
            assert_eq!(found.refused[0].reason, expected, "{before}");
        }
    }
    let nested = format!("{}{}", ".subckt x a b\n".repeat(50_000), ".ends\n".repeat(50_000));
    let refused = soon(nested.as_bytes()).unwrap_err();
    assert_eq!((refused.line, &*refused.reason), (Some(10), "too many parts stand inside one another"));
}

/// Each needs the next one, and nothing may go through them by calling itself.
#[test]
fn t_reader_07_long_rows_of_things_that_need_one_another() {
    let mut file = ".subckt x a b\nR1 a b {p0}\n".to_owned();
    for index in 0..20_000 {
        writeln!(file, ".param p{index}={{p{}}}", index + 1).unwrap();
    }
    file += ".param p20000=1\n.ends\n.subckt y a b\nR1 a b {f0(1)}\n";
    for index in 0..5_000 {
        writeln!(file, ".func f{index}(x) {{f{}(x)}}", index + 1).unwrap();
    }
    file += ".func f5000(x) {x}\n.ends\n";
    let found = read(file.as_bytes()).unwrap();
    assert_eq!(names(&found.models), ["x"]);
    assert_eq!(found.refused[0].reason, "it calls more than 100 functions");
}

/// Each of the small ones comes with the large one.
#[test]
fn t_reader_07_a_large_part_that_many_use() {
    let mut file = ".subckt large a\n".to_owned();
    for index in 0..10_000 {
        writeln!(file, "R{index} a 0 1k").unwrap();
    }
    file += ".ends\n";
    for index in 0..10_000 {
        writeln!(file, ".subckt p{index} a\nX1 a large\n.ends").unwrap();
    }
    let found = in_the_end(&file);
    assert_eq!(found.models.len() + found.refused.len(), 10_001);
    assert!(found.models.len() > 100);
    assert_eq!(found.refused[0].reason, TOO_LARGE_TOGETHER);
}

/// Each step in which `exp` stands in another one doubles the text.
#[test]
fn t_reader_07_formulas_that_grow() {
    let growing = |input: &str| format!("{}{input}{}", "exp(".repeat(10), ")".repeat(10));
    let mut file = ".subckt grows a b\n".to_owned();
    for index in 0..2_000 {
        writeln!(file, "E{index} a b VALUE={{{}}}", growing("V(a)")).unwrap();
    }
    file += ".ends\n.model D1 D\n";
    let found = in_the_end(&file);
    assert_eq!((names(&found.models), &*found.refused[0].reason), (vec!["D1"], "it becomes larger than 2 MB"));

    for index in 0..2_000 {
        writeln!(file, ".func f{index}(q) {{{}}}", growing("q")).unwrap();
    }
    let found = in_the_end(&file);
    assert!(found.refused.iter().all(|refused| refused.reason == TOO_LARGE_TOGETHER), "{:?}", found.refused);
}

/// Those that are refused in the end take their time, too.
#[test]
fn t_reader_07_parts_that_fail_late() {
    let mut file = String::new();
    for index in 0..4_000 {
        writeln!(file, ".subckt s{index} a\nR1 a 0 1\n.ends").unwrap();
    }
    file += ".subckt large a\n";
    for index in 0..4_000 {
        writeln!(file, "X{index} a s{index}").unwrap();
    }
    file += ".ends\n";
    for index in 0..4_000 {
        writeln!(file, ".subckt p{index} a\nX1 a large\nZ1 a\n.ends").unwrap();
    }
    let found = in_the_end(&file);
    assert_eq!(found.models.len() + found.refused.len(), 8_001);
}

#[test]
fn t_reader_07_functions_that_call_many_others() {
    let mut file: String = (0..99).map(|index| format!(".func f{index}(q) {{f{}(q)}}\n", index + 1)).collect();
    file += ".func f99(q) {q}\n.subckt x a b\nR1 a b {g0(1)}\n.ends\n";
    let calls = vec!["f0(q)"; 1_000].join("+");
    for index in 0..50 {
        writeln!(file, ".func g{index}(q) {{{calls}}}").unwrap();
    }
    assert_eq!(names(&in_the_end(&file).models), ["x"]);
}

#[test]
fn t_reader_07_many_functions_that_call_too_many_others() {
    let mut file: String = (0..3_000).map(|index| format!(".func f{index}(q) {{q}}\n")).collect();
    let all: Vec<_> = (0..3_000).map(|index| format!("f{index}(q)")).collect();
    write!(file, ".func all(q) {{{}}}\n.subckt x a b\nR1 a b {{g0(1)}}\n.ends\n", all.join("+")).unwrap();
    writeln!(file, ".func g0(q) {{all(q)}}").unwrap();
    assert_eq!(soon(file.as_bytes()).unwrap().refused[0].reason, "it calls more than 100 functions");
    for index in 1..10_000 {
        writeln!(file, ".func g{index}(q) {{all(q)}}").unwrap();
    }
    assert_eq!(in_the_end(&file).refused.len(), 1);
}

/// Without limits a small file could become a huge text.
#[test]
#[ignore = "slow"]
fn t_reader_07_what_grows_too_large_is_refused() {
    let mut file = String::new();
    for index in 0..3_000 {
        writeln!(file, ".subckt p{index} a b\nX1 a b p{}\n.ends", index + 1).unwrap();
    }
    file += ".subckt p3000 a b\nR1 a b 1k\n.ends\n";
    let found = read(file.as_bytes()).unwrap();
    assert_eq!(found.models.len() + found.refused.len(), 3_001);
    let reason = found.refused[0].reason.split(',').next();
    assert_eq!(reason, Some(TOO_LARGE_TOGETHER));
}
