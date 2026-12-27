use crate::{element, inside, model, reason};

#[test]
fn t_reader_02_long_lines_and_comments() {
    let lines = inside(
        "\
* first a word about it
.subckt x a b ; pins
R1 a c 1k ; not c
* between
+ TC=1m
R2 c b
+ 2k $ from here on
$ and here
+ TC=2m,3u
R3 c$1 b 1k //and here
R4 c$1 c 1k
// one that goes over the whole line
.ends x
",
    );
    let expected = ["R1 a c 1k tc1=1m", "R2 c b 2k tc1=2m tc2=3u", "R3 c$1 b 1k", "R4 c$1 c 1k"];
    assert_eq!(lines, expected);
}

/// Nobody shall simulate half of a formula, whether the rest of the line is gone or not.
#[test]
fn t_reader_02_a_comment_in_the_middle_of_a_formula_is_refused() {
    for (sign, in_quotes) in [("//", "`/` is not understood"), (";", "`'` is missing")] {
        assert_eq!(reason(&format!("R1 a b {{2{sign}3}}")), "a closing bracket is missing");
        assert_eq!(reason(&format!(".param k={{2{sign}3}}\nR1 a b {{k}}")), "a closing bracket is missing");
        assert_eq!(reason(&format!("R1 a b '2{sign}3'")), in_quotes);
    }
}

#[test]
fn t_reader_02_a_comment_begins_behind_quotes_and_not_within() {
    let lines = inside(".subckt x a b\nR1 a b '1k+ ; more\n+ 2k' ; not c\nR2 a b '3k' // that's all\n.ends");
    assert_eq!(lines, ["R1 a b {1k+2k}", "R2 a b 3k"]);
}

#[test]
fn t_reader_02_formulas_in_braces_and_quotes() {
    let expected = "E1 a b VALUE={V(c)*(1+2*V(d,b))}";
    for written in [
        "E1 a b VALUE={V(c)*(1+2*V(d,b))}",
        "E1 a b value = { v(c) * ( 1 + 2 * v(d , b) ) }",
        "E1 a b VALUE {V(c)*(1+2*V(d,b))}",
        "E1 a b VALUE='V(c)*{1+2*V(d,b)}'",
        "E1 a b VALUE=\"((V(c)))*(1+(2*V(d,b)))\"",
        // Makers mix them up, and then only their count is right.
        "E1 a b VALUE={V(c)*{1+2*V(d,b))}",
    ] {
        assert_eq!(element(written), expected);
    }
    assert_eq!(element("B1 a b I = V(c)**2/{3-1}"), "B1 a b I={V(c)**2/(3-1)}");
    assert_eq!(element("R1 a b {2k}"), "R1 a b 2k");
}

/// The simulator misreads some of these without brackets, or takes `^` for another operator.
#[test]
fn t_reader_02_conditions_get_their_brackets() {
    for (written, expected) in [
        ("IF(V(c)>1 & V(d)<-2, 1, 0)", "if((V(c)>1)&&(V(d)<(-2)),1,0)"),
        ("IF(V(c)>1 | V(d)>1 | V(e)>1, 1, 0)", "if((V(c)>1)||(V(d)>1)||(V(e)>1),1,0)"),
        ("IF(V(c)>1 ^ V(d)>1, 1, 0)", "if((V(c)>1)!=(V(d)>1),1,0)"),
        ("IF(!(V(c)>1), 1, 0)", "if(!(V(c)>1),1,0)"),
        ("IF(~V(c), 1, 0)", "if(!(V(c)),1,0)"),
        ("V(c)>1 ? 5 : V(d)>1 ? 3 : 0", "if(V(c)>1,5,if(V(d)>1,3,0))"),
        ("V(c)^2", "V(c)**2"),
        ("-V(c)**2", "-V(c)**2"),
        ("(-V(c))**2", "(-V(c))**2"),
        ("2**-V(c)", "2**(-V(c))"),
        ("1-(2-V(c))", "1-(2-V(c))"),
        ("1/(2*V(c))", "1/(2*V(c))"),
        ("1+(2+V(c))", "1+(2+V(c))"),
    ] {
        assert_eq!(element(&format!("B1 a b V={{{written}}}")), format!("B1 a b V={{{expected}}}"));
    }
}

#[test]
fn t_reader_09_only_a_number_beside_exp_changes_a_logarithm() {
    let e = "2.718281828459045";
    let changed = format!("E1 a b VALUE={{if(V(c)>0,V(c)+log(1+2*pow({e},-V(c))),log(2+pow({e},V(c))))}}");
    for written in ["log(2+exp(V(c)))", "LN(EXP(V(c)) + 2)", "Log((2+(Exp((V(c))))))"] {
        assert_eq!(element(&format!("E1 a b VALUE={{{written}}}")), changed);
    }
    for (written, begins) in [
        ("log10(2+exp(V(c)))", "log10(2+pow("),
        ("log(2-exp(V(c)))", "log(2-pow("),
        ("log(-2+exp(V(c)))", "log(-2+pow("),
        ("log(2+3*exp(V(c)))", "log(2+3*(pow("),
        ("log(V(d)+exp(V(c)))", "log(V(d)+pow("),
        ("log(2+exp(V(c))+1)", "log(2+pow("),
        ("log(2+sinh(V(c)))", "log(2+sinh("),
    ] {
        let line = element(&format!("E1 a b VALUE={{{written}}}"));
        assert!(line.starts_with(&format!("E1 a b VALUE={{{begins}")), "{line}");
    }
    let own = inside(".subckt x a b\n.func exp(q) {q*3}\nE1 a b VALUE={log(2+exp(V(c)))}\n.ends");
    assert_eq!(own[1], "E1 a b VALUE={log(2+exp_(V(c)))}");
    // Without nets, the simulator calculates it as it is.
    let value = inside(".subckt x a b\n.param k=1\nR1 a b {log(2+exp(k))}\n.ends");
    assert_eq!(value[1], "R1 a b {log(2+exp(k))}");
}

#[test]
fn a_formula_that_can_be_read_in_two_ways_is_refused() {
    for formula in ["V(c)<V(d)<1", "2**V(c)**2", "!V(c)>1"] {
        let expected = "it can be read in two ways, because brackets are missing";
        assert_eq!(reason(&format!("B1 a b V={{{formula}}}")), expected, "{formula}");
    }
}

#[test]
fn t_reader_02_every_element_keeps_its_meaning() {
    for (written, expected) in [
        ("R1 a b 4.7K", "R1 a b 4.7k"),
        ("R1 a b R={1k*V(c)}", "R1 a b R={1k*V(c)}"),
        ("C1 a b 100uF IC=2V", "C1 a b 100u ic=2"),
        ("L1 a b 1.5mH", "L1 a b 1.5m"),
        ("E1 a b c d 100", "E1 a b c d 100"),
        ("E1 a b (c,d) 100", "E1 a b c d 100"),
        ("G1 a b POLY(2) (c,0) (d,0) 0 1m 2m", "G1 a b POLY(2) c 0 d 0 0 1m 2m"),
        ("E1 a b TABLE {V(c)} = (0,0) (1,5)", "E1 a b VALUE={pwl(V(c),-1e30,0,0,0,1,5,1e30,5)}"),
        ("E1 a b TABLE {V(c)} ((0,0) (1,5))", "E1 a b VALUE={pwl(V(c),-1e30,0,0,0,1,5,1e30,5)}"),
        ("G1 a b TABLE {V(c)} = (0,3)", "G1 a b VALUE={3}"),
        ("V1 a b", "V1 a b 0"),
        ("V1 a b DC 5 AC 1 90", "V1 a b 5"),
        ("V1 a b AC 1 SIN(0 1 1k)", "V1 a b SIN(0 1 1k)"),
        ("I1 a b AC", "I1 a b 0"),
        ("I1 a b PULSE(0 1m 0 1u 1u 5u 10u)", "I1 a b PULSE(0 1m 0 1u 1u 5u 10u)"),
        ("I1 a b PWL 0 0 1u 1m", "I1 a b PWL(0 0 1u 1m)"),
        ("V1 a b SINE(0 1 1k)", "V1 a b SIN(0 1 1k)"),
        ("T1 a 0 b 0 Z0=50 TD=1n", "T1 a 0 b 0 z0=50 td=1n"),
    ] {
        assert_eq!(element(written), expected);
    }
}

#[test]
fn t_reader_02_elements_that_name_others() {
    let lines = inside(
        "\
.subckt x a b
V1 a c 0
V2 c d 0
F1 a b V1 10
F2 a b POLY(2) V1 V2 0 1 2
H1 e b V2 1k
L1 a b 1u
L2 e b 1u
K1 L1 L2 0.98
E1 f b VALUE={I(V1)*1k}
S1 a b e b SMOD
W1 a b V1 WMOD OFF
Q1 a e b QMOD
Q2 a e b 0 QMOD 2
Q3 a e b [d] QMOD
.model SMOD VSWITCH(VON=2 VOFF=1)
.model WMOD CSW(IT=1m IH=0)
.model QMOD NPN
.ends
",
    );
    let expected = [
        "V1 a c 0",
        "V2 c d 0",
        "F1 a b V1 10",
        "F2 a b POLY(2) V1 V2 0 1 2",
        "H1 e b V2 1k",
        "L1 a b 1u",
        "L2 e b 1u",
        "K1 L1 L2 0.98",
        "E1 f b VALUE={I(V1)*1k}",
        "S1 a b e b SMOD",
        "W1 a b V1 WMOD OFF",
        "Q1 a e b QMOD",
        "Q2 a e b 0 QMOD 2",
        "Q3 a e b d QMOD",
        ".model SMOD VSWITCH(ron=1 roff=1meg von=2 voff=1)",
        ".model WMOD CSW(ron=1 roff=1e12 it=1m ih=0)",
        ".model QMOD NPN",
    ];
    assert_eq!(lines, expected);
}

/// The simulator takes letters behind a number for its size, wherever they come from.
#[test]
fn t_reader_02_units_behind_numbers_say_nothing() {
    for (written, expected) in [
        ("10A", "10"),
        ("1e-14A", "1e-14"),
        ("5V", "5"),
        ("2ohm", "2"),
        ("100pF", "100p"),
        ("1MEGOHM", "1meg"),
        ("3Mohm", "3m"),
        ("1mil", "25.4u"),
        ("007", "7"),
        (".5", "0.5"),
        ("5.", "5"),
        ("1.5E+3", "1.5e3"),
        ("2e3k", "2e6"),
        ("-3", "-3"),
        ("+3", "3"),
    ] {
        assert_eq!(element(&format!("I1 a b {written}")), format!("I1 a b {expected}"));
    }
    for unclear in ["4K7", "5d3", "1e", "1_000"] {
        assert_eq!(reason(&format!("I1 a b {unclear}")), format!("`{unclear}` is not a number"));
    }
}

/// The simulator puts its own values into these names, wherever they stand.
#[test]
fn names_that_the_simulator_takes_for_its_own_get_a_mark() {
    let model = model(
        "\
.subckt x temp b PARAMS: time=5
R1 temp VT+ {time*e}
R2 VT+ b {sin(2)}
E1 value b VALUE={V(temp,VT+)*E}
.param e=3
.func sin(q) {q*7}
.ends
",
    );
    assert_eq!(model.pins, ["temp_", "b"]);
    let expected = [
        ".subckt x temp_ b time_=5",
        ".param e_=3",
        ".func sin_(q) {q*7}",
        "R1 temp_ VT_+ {time_*e_}",
        "R2 VT_+ b {sin_(2)}",
        "E1 value_ b VALUE={V(temp_,VT_+)*E_}",
        ".ends x",
    ];
    assert_eq!(model.lines, expected);
}
