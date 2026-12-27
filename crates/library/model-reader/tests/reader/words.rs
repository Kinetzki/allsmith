//! Names that the simulator would take for its own words.

use crate::{
    refusal,
    simulated::{Tried, is_close, simulated},
};

/// Found by trying every word of its source. It would calculate with its own value, with 0, or give up.
const WORDS: [&str; 76] = [
    "abs",
    "ac",
    "acos",
    "acosh",
    "agauss",
    "area",
    "arctan",
    "asin",
    "asinh",
    "atan",
    "atanh",
    "aunif",
    "ceil",
    "cos",
    "cosh",
    "cur",
    "dc",
    "ddt",
    "e",
    "exp",
    "floor",
    "gauss",
    "gmin",
    "gnd",
    "hertz",
    "ic",
    "if",
    "int",
    "last",
    "limit",
    "ln",
    "log",
    "log10",
    "m",
    "max",
    "min",
    "model",
    "nint",
    "noiseless",
    "noisy",
    "off",
    "params",
    "pi",
    "poly",
    "pow",
    "print",
    "pulse",
    "pwl",
    "pwr",
    "pwrs",
    "save",
    "scale",
    "sgn",
    "sin",
    "sinh",
    "sqr",
    "sqrt",
    "subckt",
    "t_abs",
    "t_measured",
    "t_rel_global",
    "table",
    "tan",
    "tanh",
    "tc",
    "tc1",
    "temp",
    "temper",
    "ternary_fcn",
    "time",
    "unif",
    "uramp",
    "var",
    "vec",
    "vol",
    "vt",
];

/// Those that no model and no part can be called.
const UNUSABLE: [&str; 5] = ["gnd", "t_abs", "t_measured", "t_rel_global", "temper"];

/// How a word can be a name, and the voltage between the first two pins with 2 V at the third one.
const USES: [(&str, f64); 14] = [
    ("E1 p1 p2 VALUE={V(p3)*NAME}\n.param NAME=7", 14.0),
    ("E1 p1 p2 p3 0 {NAME*2}\n.param NAME=7", 28.0),
    ("E1 p1 p2 p3 0 {other}\n.param other={NAME*2} NAME=7", 28.0),
    ("E1 p1 p2 VALUE={IF(V(p3)>1&NAME>1,f1(NAME),0)}\n.func f1(q1) {q1*NAME}\n.param NAME=7", 49.0),
    ("I1 p2 p1 1\nR1 p1 p2 {NAME}\n.param NAME=7", 7.0),
    ("V1 p1 p2 {NAME}\n.param NAME=7", 7.0),
    ("V1 p1 p2 PULSE({NAME} 1 {NAME} {NAME})\n.param NAME=7", 7.0),
    ("I1 p2 p1 1\nS1 p1 p2 p3 0 M1\n.model M1 VSWITCH(RON={NAME} ROFF=1k VON=1 VOFF=0)\n.param NAME=7", 7.0),
    ("E1 p1 p2 p3 0 3.5\nR1 p1 n1 1\nQ1 n1 n1 p2 M1 {NAME}\n.model M1 NPN(BF={NAME})\n.param NAME=7", 7.0),
    ("E1 p1 p2 VALUE={f1(V(p3))}\n.func f1(NAME) {NAME*3}", 6.0),
    ("E1 p1 p2 VALUE={NAME(V(p3))}\n.func NAME(q1) {q1*3}", 6.0),
    ("X1 p1 p2 p3 IN PARAMS: NAME=7\n.subckt IN a b c PARAMS: NAME=1\nE1 a b VALUE={V(c)*NAME}\n.ends", 14.0),
    ("X1 p1 p2 p3 IN\n.subckt IN NAME b c\nE1 1 0 c 0 3\nR1 1 NAME 1\nR2 NAME b 2\nR3 b 0 1m\n.ends", 4.0),
    ("VNAME n1 0 2\nR1 n1 0 1\nH1 n2 0 VNAME 3\nR2 n2 0 1\nE1 p1 p2 VALUE={I(VNAME)+V(n2)}", -8.0),
];

const PART: &str = "\
I1 p2 p1 1
XNAME p1 p2 p3 NAME
.subckt NAME a b c
SNAME a b c 0 NAME
.model NAME VSWITCH(RON=7 ROFF=1k VON=1 VOFF=0)
.ends";

#[test]
fn t_reader_17_names_that_are_words_of_the_simulator() {
    let mut tried: Vec<(String, f64)> =
        USES.iter().flat_map(|(lines, right)| WORDS.map(|word| (lines.replace("NAME", word), *right))).collect();
    let usable = WORDS.iter().filter(|word| !UNUSABLE.contains(word));
    tried.extend(usable.map(|word| (PART.replace("NAME", word), 7.0)));
    for tried in tried.chunks(200) {
        let parts: Vec<Tried> = tried
            .iter()
            .map(|(lines, _)| Tried::read(&format!(".subckt m1 p1 p2 p3\n{lines}\n.ends"), &[0.0, 2.0]))
            .collect();
        for ((lines, right), found) in tried.iter().zip(simulated(&parts)) {
            assert!(is_close(found, *right), "{lines}\n{found} instead of {right}");
        }
    }
    for word in UNUSABLE {
        assert_eq!(refusal(&format!(".model {word} D")).reason, format!("it cannot be called {word}"));
    }
}
