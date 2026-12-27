use allsmith_model_reader::{Refused, read};

use crate::{names, read_file, reason, refusal};

#[test]
fn t_reader_05_a_part_with_something_unknown_is_refused_with_its_line() {
    let found = read_file(
        "\
.model GOOD D
.subckt GATE a b
R1 a b 1k
U1 BUF(1) DPWR DGND
+ a b D0_GATE IO_STD
.ends
.subckt BOX a b
A1 a b SPECIAL
.ends
.subckt SECRET a b
R1 a b 1k
$CDNENCSTART
9f3a77
$CDNENCFINISH
.ends
.subckt ODD a b
B1 a b V={hypot(V(a),V(b))}
.ends
",
    );
    assert_eq!(names(&found.models), ["GOOD"]);
    let refused: Vec<String> = found.refused.iter().map(ToString::to_string).collect();
    let expected = [
        "GATE cannot be used: line 4, `U1 BUF(1) DPWR DGND a b D0_GATE IO_STD`: digital parts are not supported",
        "BOX cannot be used: line 8, `A1 a b SPECIAL`: parts that are made of program code are not supported",
        "SECRET cannot be used: line 12, `$CDNENCSTART`: it is encrypted",
        "ODD cannot be used: line 17, `B1 a b V={hypot(V(a),V(b))}`: the function hypot is not supported",
    ];
    assert_eq!(refused, expected);
}

#[test]
fn t_reader_05_other_elements_and_words_say_what_is_wrong_with_them() {
    for (line, expected) in [
        ("E1 a b LAPLACE {V(a)} = {1/(1+s)}", "LAPLACE is not supported"),
        ("G1 a b FREQ {V(a)} = (0,0,0)", "FREQ is not supported"),
        ("Z1 a b 1k", "elements with the letter Z are not supported"),
        (".foo", "`.foo` is not supported"),
        ("R1 a b", "its value is missing"),
        ("R1 a b {2*(1+3}", "a closing bracket is missing"),
        ("B1 a b V={2*(1+V(a))}}", "`}` is not understood"),
        ("R1 a b 1k 2k", "it has two values"),
        ("R1 a b 1k\nr1 a b 2k", "there are two elements r1"),
        ("L1 a b 1u Rser=1m", "`rser=` is not supported here"),
        ("C1 a b Q={V(a)*1p}", "`q=` is not supported here"),
        ("C1 a b 1p IC={V(a)}", "nets and the time cannot be used in this value"),
        ("F1 a b V9 2", "there is no element V9 with the letter V in the part"),
        ("B1 a b V={I(R9)}", "there is no element r9 in the part"),
        ("B1 a b R=1", "it needs `V=` or `I=`"),
        ("B1 a b V={max(1,2,3)}", "the function max is called with 3 values"),
        ("E1 a b TABLE {V(a)} = (2,2) (1,1)", "the points of the table do not rise"),
        ("E1 a b VALUE={TABLE(V(a),2,2,1,1)}", "the points of the table do not rise"),
        ("E1 a b TABLE {V(a)} = (1,1) (2,2) (3)", "the points of a table have to be pairs of numbers or names"),
        (
            "E1 a b TABLE {V(a)} = (0,0) ({2*k},1)\n.param k=1",
            "the points of a table have to be pairs of numbers or names",
        ),
        ("E1 a b VALUE={PWL(V(a),0,0,k,1)}\n.param k=1", "the points of pwl have to be pairs of numbers"),
        ("E1 a b VALUE={PWL(V(a),-1e30,0,k,1)}\n.param k=1", "the points of pwl have to be pairs of numbers"),
        ("E1 a b VALUE={PWL(V(a),k,0,1e30,1)}\n.param k=1", "the points of pwl have to be pairs of numbers"),
        ("V1 a b SFFM(2 1 1k 1 100)", "`SFFM` is not supported for a source"),
        ("V1 a b PULSE(1 2 3 4 5 6 7 8)", "PULSE does not have 8 values"),
        ("M1 a b a b MOD\n.model MOD VDMOS", "a transistor of this kind has 3 nets and not 4"),
        ("Q1 a b a MOD\n.model MOD D", "the model MOD is that of a diode"),
        ("K1 L1 0.9\nL1 a b 1u", "it has to couple two inductors or more"),
        (".ic I(L1)=5", "`I` cannot be set here, only the voltage of a net"),
    ] {
        assert_eq!(reason(line), expected, "{line}");
    }
}

#[test]
fn t_reader_05_models_that_the_simulator_would_misunderstand() {
    for (model, expected) in [
        ("XYZ", "models of the kind `XYZ` are not supported"),
        ("AKO:OTHER D(IS=1n)", "models of the kind `AKO:OTHER` are not supported"),
        ("D(IS=1n DEV 5%)", "`DEV` is not understood"),
        ("D(Ron=1 Vfwd=0.6)", "ideal diodes of LTspice are not supported"),
        ("NMOS(LEVEL=5)", "MOS transistors of this LEVEL are not supported"),
        ("R(R=2)", "`R=` other than 1 is not supported"),
        ("C(VC1=1m)", "`VC1=` other than 0 is not supported"),
        ("L(Q=5)", "`Q=` is not supported here"),
        ("SW(VT=1 VH=-0.1)", "LTspice's switches with a soft change are not supported"),
        ("SW(VT=1 VON=2)", "a switch has either limits or a threshold"),
        ("SW(VT=1 Lser=1n)", "`Lser=` is not supported for a switch"),
    ] {
        let refused = refusal(&format!(".model M {model}"));
        assert_eq!((refused.model.as_deref(), refused.line, &*refused.reason), (Some("M"), Some(1), expected));
    }
}

#[test]
fn a_whole_file_that_nobody_can_read_has_no_line() {
    let refused = read(b"* LTspice Encrypted File\n* 12 34 56\n").unwrap_err();
    let expected = Refused { model: None, line: None, statement: String::new(), reason: "it is encrypted".to_owned() };
    assert_eq!(refused, expected);
    assert_eq!(refused.to_string(), "the file cannot be used: it is encrypted");
}

#[test]
fn a_statement_outside_every_part_is_refused_by_itself() {
    let found = read_file(".lib other.lib\n.model GOOD D\n.param a=\n.ends\n");
    assert_eq!(names(&found.models), ["GOOD"]);
    let refused: Vec<String> = found.refused.iter().map(ToString::to_string).collect();
    let expected = [
        "line 1, `.lib other.lib`: other files are not read, add the one with the model itself",
        "line 3, `.param a=`: it ends too early",
        "line 4, `.ends`: there is no .subckt before it",
    ];
    assert_eq!(refused, expected);
}

/// Messages go to people and to agents.
#[test]
fn a_message_never_becomes_long_or_turns_its_text_around() {
    let long = "x".repeat(50_000);
    for line in [
        format!("R1 a b {long}%"),
        format!("{long} a b 1k"),
        format!("X1 a b {long}"),
        "R1 a b \u{202e}k1\u{7}%".to_owned(),
        format!("R1 a b {}", "`".repeat(5_000)),
    ] {
        let refused = refusal(&format!(".subckt x a b\n{line}\n.ends"));
        let message = refused.to_string();
        assert!(message.chars().count() < 500, "{message}");
        assert!(!message.contains(['\u{202e}', '\u{7}', '\n']), "{message}");
        assert_eq!(refused.line, Some(2));
    }
}
