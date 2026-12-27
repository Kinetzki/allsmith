use allsmith_model_reader::{read, read_again, usable_name, with_names, with_own_names};

use crate::read_file;

const FILE: &str = "\
.subckt TOP a b PARAMS: k=1
X1 a b LOW h={k*2}
R1 a b 1k
.ends
.subckt LOW a b PARAMS: h=1
R1 a b {h}
.ends
";

fn lines() -> Vec<String> {
    read(FILE.as_bytes()).unwrap().models.remove(0).lines
}

/// The lines with one more in the first part.
fn with(line: &str) -> Vec<String> {
    let mut lines = lines();
    lines.insert(2, line.to_owned());
    lines
}

#[test]
fn stored_lines_give_the_same_model_again() {
    let model = read(FILE.as_bytes()).unwrap().models.remove(0);
    assert_eq!(read_again("top", &model.lines), Ok(model.clone()));
    assert_eq!(read_again("LOW", &model.lines[4..]).unwrap().pins, ["a", "b"]);
}

#[test]
fn what_somebody_put_into_stored_lines_is_refused_with_its_line() {
    let outside = "this does not belong into the text of a model";
    for (line, reason) in [
        (".tran 1u 1m", outside),
        (".options gmin=1", outside),
        (".include evil.lib", "other files are not read, add the one with the model itself"),
        ("A1 a b evil", "parts that are made of program code are not supported"),
    ] {
        let refused = read_again("TOP", &with(line)).unwrap_err();
        assert_eq!((refused.line, &*refused.statement, &*refused.reason), (Some(3), line, reason));
    }
    let two_in_one = read_again("TOP", &with("C1 a b 1u\n.tran 1u 1m")).unwrap_err();
    assert_eq!((two_in_one.line, &*two_in_one.reason), (Some(4), outside));
    // Everything behind it belongs to it, so that the part has no end.
    let commands = read_again("TOP", &with(".control")).unwrap_err();
    assert_eq!((commands.line, &*commands.reason), (Some(1), "it has no .ends"));
}

#[test]
fn a_changed_spelling_comes_out_as_the_reader_writes_it() {
    let lines = read_again("TOP", &with("c1 A b 1UF ; more")).unwrap().lines;
    assert_eq!(lines[2], "c1 A b 1u");
    assert_eq!(read_again("TOP", &lines).unwrap().lines, lines);
}

#[test]
fn a_model_that_is_not_in_its_lines_is_refused() {
    let refused = read_again("BOTTOM", &lines()).unwrap_err();
    assert_eq!(refused.to_string(), "the file cannot be used: it has no model BOTTOM");
    assert_eq!(read_again("TOP", &[]).unwrap_err().reason, "there is no model in it");
}

#[test]
fn t_reader_11_each_part_gets_the_mark_and_nothing_else_does() {
    let file = "\
.subckt TOP in out
X1 in out inner k=5
X_inner out in INNER_m3 PARAMS: k={if(1==1,2,3)}
R1 in out inner 1k
D1 in out TOP
.model inner R(TC1=0)
.model TOP D(IS=1n)
.ends TOP
.subckt INNER a b PARAMS: k=1
R1 a b {k}
.ends INNER
.subckt inner_m3 a b PARAMS: k=2
R1 a b {k}
.ends
";
    let expected = "\
.subckt TOP_m3 in out
X1 in out inner_m3 k=5
X_inner out in INNER_m3_m3 k={if((1)==(1),2,3)}
R1 in out inner 1k
D1 in out TOP
.model inner R(TC1=0)
.model TOP D(IS=1n)
.ends TOP_m3
.subckt INNER_m3 a b k=1
R1 a b {k}
.ends INNER_m3
.subckt inner_m3_m3 a b k=2
R1 a b {k}
.ends inner_m3_m3";
    let model = read_file(file).models.remove(0);
    assert_eq!(with_own_names(&model.lines, "_m3").join("\n"), expected);
}

#[test]
fn parts_can_be_called_something_else() {
    let named = |name: &str| if name == "TOP" { "1N4148".to_owned() } else { format!("{name}_2") };
    let renamed = with_names(&lines(), named);
    let expected = [
        ".subckt 1N4148 a b k=1",
        "X1 a b LOW_2 h={k*2}",
        "R1 a b 1k",
        ".ends 1N4148",
        ".subckt LOW_2 a b h=1",
        "R1 a b {h}",
        ".ends LOW_2",
    ];
    assert_eq!(renamed, expected);
    assert_eq!(read_again("1N4148", &renamed).unwrap().lines, renamed);
}

#[test]
fn every_text_becomes_a_name_that_a_part_can_have() {
    let names = [("LTST-C191", "LTST-C191"), ("LM 317/N", "LM_317_N"), ("µA741", "_A741"), ("Temper", "Temper_")];
    for (text, name) in names {
        assert_eq!(usable_name(text), name);
    }
    for text in ["1N4148", "Temper", "x-TEMPER+1", "", "//", "a (b)=c", "東京", &"-".repeat(300)] {
        let name = usable_name(text);
        let part = read(format!(".subckt {name} a b\nR1 a b 1k\n.ends").as_bytes()).unwrap();
        assert_eq!(part.models.first().map(|model| model.name.as_str()), Some(&*name), "{text}: {:?}", part.refused);
    }
}
