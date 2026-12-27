use allsmith_model_reader::ModelKind;

use crate::{model, names, read_file, reason, refusal};

#[test]
fn t_reader_06_everything_that_a_model_uses_comes_along() {
    let found = read_file(
        "\
.param rise=2 unused=7
.func twice(x) {x*rise}
.model DX D(IS=1n)
.subckt TOP a b
X1 a b MID k=4
.ends
.subckt MID p q PARAMS: k=1
X1 p c LOW
R1 c q {k*rise}
.ends
.subckt LOW p q
D1 p q DX
B1 p q I={twice(V(p,q))}
.ends
.subckt OTHER a b
R1 a b 1k
.ends
",
    );
    assert_eq!(names(&found.models), ["DX", "TOP", "MID", "LOW", "OTHER"]);
    let expected = [
        ".subckt TOP a b",
        "X1 a b MID k=4",
        ".ends TOP",
        ".subckt MID p q k=1",
        ".param rise=2",
        "X1 p c LOW",
        "R1 c q {k*rise}",
        ".ends MID",
        ".subckt LOW p q",
        ".param rise=2",
        ".func twice(x) {x*rise}",
        "D1 p q DX",
        "B1 p q I={twice(V(p,q))}",
        ".model DX D(IS=1n)",
        ".ends LOW",
    ];
    assert_eq!(found.models[1].lines, expected);
    assert_eq!(found.models[4].lines.len(), 3);
}

#[test]
fn t_reader_06_a_part_inside_another_comes_along() {
    let lines = model(
        "\
.subckt TOP a b PARAMS: k=1
.model DX D
.subckt INNER p q
R1 p q {k*k}
D1 p q DX
.ends INNER
X1 a b INNER
.subckt UNUSED p q
.ends UNUSED
.ends TOP
",
    )
    .lines;
    let expected = [
        ".subckt TOP a b k=1",
        "X1 a b INNER",
        ".subckt INNER p q",
        "R1 p q {k*k}",
        "D1 p q DX",
        ".model DX D",
        ".ends INNER",
        ".ends TOP",
    ];
    assert_eq!(lines, expected);
}

#[test]
fn t_reader_06_what_is_missing_is_named() {
    assert_eq!(reason("X1 a b LM358"), "the part LM358 is not in the file");
    assert_eq!(reason("D1 a b DFAST"), "the model DFAST is not in the file");
    let found = read_file(".subckt TOP a b\nX1 a b MID\n.ends\n.subckt MID a b\nX1 a b LOW\n.ends");
    let messages: Vec<String> = found.refused.iter().map(ToString::to_string).collect();
    let expected = [
        "TOP cannot be used: line 5, `X1 a b LOW`: the part LOW is not in the file, in the part MID, which it uses",
        "MID cannot be used: line 5, `X1 a b LOW`: the part LOW is not in the file",
    ];
    assert_eq!(messages, expected);
}

#[test]
fn t_reader_06_a_circle_is_refused() {
    let found =
        read_file(".subckt A a b\nX1 a b B\n.ends\n.subckt B a b\nX1 a b A\n.ends\n.subckt C a b\nX1 a b C\n.ends");
    let reasons: Vec<&str> = found.refused.iter().map(|refused| &*refused.reason).collect();
    let expected = [
        "it contains itself: A → B → A, in the part B, which it uses",
        "it contains itself: A → B → A",
        "it contains itself: C → C",
    ];
    assert_eq!(reasons, expected);
}

#[test]
fn t_reader_06_values_and_functions_in_a_circle_are_refused() {
    assert_eq!(reason("R1 a b {p}\n.param p={q} q={p}"), "a value depends on itself: p → q → p");
    assert_eq!(reason("R1 a b {f(1)}\n.func f(x) {g(x)}\n.func g(x) {f(x)}"), "the function calls itself");
    assert_eq!(reason("R1 a b {p}\n.param p={f(1)}\n.func f(x) {x*p}"), "a value depends on itself: p → f → p");
}

/// The simulator looks a name up where a function or a part is used, and others where it is defined.
#[test]
fn a_name_that_would_change_its_meaning_is_refused() {
    let part = |lines: &str| refusal(&format!(".subckt x a b PARAMS: gain=5\n{lines}")).reason;
    let of_function = part("B1 a b V={amp(V(a))}\n.ends\n.param gain=2\n.func amp(q) {q*gain}");
    assert_eq!(of_function, "gain has another meaning in the function amp");
    let of_model = part("D1 a b DX\n.ends\n.param gain=2\n.model DX D(IS={gain})");
    assert_eq!(of_model, "gain has another meaning in the model DX");
    let of_part = read_file(".subckt x a b PARAMS: gain=5\nX1 a b y\n.ends\n.subckt y a b\nR1 a b {gain}\n.ends");
    assert_eq!(of_part.refused[0].reason, "gain has another meaning in the part y");
    assert_eq!(names(&of_part.models), ["y"]);
    let of_parameter = part("B1 a b V={g(1)}\n.param p=10\n.func f(q) {p*q}\n.func g(p) {f(p)}\n.ends");
    assert_eq!(of_parameter, "p has another meaning in the function f");
}

/// A part sees its own values and those of the file, and not those of whoever uses it.
#[test]
fn each_part_has_the_values_of_the_file_itself() {
    let lines = model(
        "\
.subckt x a b PARAMS: k=3
X1 a b HELP
.ends
.param k=5
.subckt HELP a b
R1 a b {k}
.ends
",
    )
    .lines;
    let expected =
        [".subckt x a b k=3", "X1 a b HELP", ".ends x", ".subckt HELP a b", ".param k=5", "R1 a b {k}", ".ends HELP"];
    assert_eq!(lines, expected);
}

#[test]
fn a_call_has_to_fit_the_part() {
    let with = |line: &str| {
        let file =
            format!(".subckt x a b\n{line}\n.ends\n.subckt LOW p q PARAMS: k=1\n.param h=2\nR1 p q {{k*h}}\n.ends");
        refusal(&file).reason
    };
    assert_eq!(with("X1 a b a LOW"), "LOW has 2 pins, but it is called with 3");
    assert_eq!(with("X1 a b LOW h=3"), "LOW has no value h that can be set, or it is set twice");
    assert_eq!(with("X1 a b LOW k=3 K=4"), "LOW has no value K that can be set, or it is set twice");
}

#[test]
fn what_other_models_use_is_marked_also_when_they_are_refused() {
    let found = read_file(
        "\
.model DUSED D
.model DFREE D
.subckt BROKEN a b
X1 a b HELP
D1 a b DUSED
U1 a b
.ends
.subckt HELP a b
R1 a b 1k
.ends
",
    );
    let marks: Vec<_> = found.models.iter().map(|model| (&*model.name, model.is_used_by_others)).collect();
    assert_eq!(marks, [("DUSED", true), ("DFREE", false), ("HELP", true)]);
}

#[test]
fn two_of_the_same_name_are_refused_both() {
    let found =
        read_file(".model D1 D\n.model d1 D(IS=1n)\n.subckt P a b\nR1 a b 1\n.ends\n.subckt p a b\nR1 a b 2\n.ends");
    let refused: Vec<_> = found.refused.iter().map(|refused| (refused.line, &*refused.reason)).collect();
    let expected = [
        (Some(1), "D1 is defined twice"),
        (Some(2), "d1 is defined twice"),
        (Some(3), "P is defined twice"),
        (Some(6), "p is defined twice"),
    ];
    assert_eq!(refused, expected);
    assert_eq!(names(&found.models), [""; 0]);
}

/// Both can be there: `X` with the pins of the maker, and what it is made of.
#[test]
fn a_part_can_have_the_name_of_its_model() {
    let diode = model(".subckt BAT54 K A\nD1 A K BAT54\n.ends\n.model BAT54 D(IS=1u)");
    let expected = [".subckt BAT54 K A", "D1 A K BAT54", ".model BAT54 D(IS=1u)", ".ends BAT54"];
    assert_eq!((diode.kind, diode.lines), (ModelKind::Part, expected.map(str::to_owned).to_vec()));
}

#[test]
fn a_net_of_the_whole_circuit_is_refused() {
    let file = ".global VDD\n.subckt x a b\nR1 a VDD 1k\nR2 a b 1k\n.ends\n.subckt y a VDD\nR1 a VDD 1k\n.ends";
    let found = read_file(file);
    assert_eq!(names(&found.models), ["y"]);
    assert_eq!(found.refused[0].reason, "its net vdd is the same in the whole circuit, which is not supported");
}

#[test]
fn the_end_of_a_part_can_have_a_wrong_name_but_not_that_of_another_one() {
    let found = read_file(".subckt ONE_HB a b\nR1 a b 1k\n.ends ONE\n.subckt TWO a b\nR1 a b 1k\n.ends TWO");
    assert_eq!(names(&found.models), ["ONE_HB", "TWO"]);
    let found = read_file(".model GOOD D\n.subckt OUT a b\n.subckt IN a b\nR1 a b 1k\n.ends OUT\n.model TOO D");
    assert_eq!(names(&found.models), ["GOOD", "TOO"]);
    let refused = found.refused[0].to_string();
    assert_eq!(refused, "OUT cannot be used: line 5, `.ends OUT`: it ends the part OUT, but one inside is still open");
}
