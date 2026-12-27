use crate::{element, inside, model};

#[test]
fn t_reader_08_values_without_a_sign_between() {
    let lines = inside(".subckt x a b\nR1 a b {p*q*r}\n.param p 1 q 2k\n.param r {p+q}\n.ends");
    assert_eq!(lines, [".param p=1", ".param q=2k", ".param r={p+q}", "R1 a b {p*q*r}"]);
}

#[test]
fn t_reader_08_presets_over_several_lines() {
    let model = model(
        "\
.subckt x a b
+ PARAMS: k 1
+ h 2 g = {3*4}
+ f={5}
X1 a b y PARAMS: s 4 t {k*h}
R1 a b {g*f}
.ends
.subckt y a b params: s=1, t=1
R1 a b {s*t}
.ends
",
    );
    assert_eq!(model.lines[..3], [".subckt x a b k=1 h=2 g={3*4} f=5", "X1 a b y s=4 t={k*h}", "R1 a b {g*f}"]);
}

#[test]
fn t_reader_08_a_number_with_a_gap_only_in_a_formula() {
    assert_eq!(element("B1 a b V={IF(V(a)<0 .5, 1 , 0)}"), "B1 a b V={if(V(a)<0.5,1,0)}");
    assert_eq!(element("E1 a b a 0 .45"), "E1 a b a 0 0.45");
    assert_eq!(element("G1 a b POLY(1) a 0 0 .5"), "G1 a b POLY(1) a 0 0 0.5");
    assert_eq!(element("V1 a b PWL(0 .5 1 .7)"), "V1 a b PWL(0 0.5 1 0.7)");
}

#[test]
fn t_reader_08_starting_voltages_stay() {
    let lines = inside(
        "\
.subckt x a b PARAMS: start=5
.ic V(c)=5 v(temp) = {start}
.IC V(d) {start*2}
R1 a c 1k
R2 c d 1k
R3 d temp 1k
C1 temp b 1u
.nodeset V(c)=2, V(d)=1m
.ends
",
    );
    let expected = [
        "R1 a c 1k",
        "R2 c d 1k",
        "R3 d temp_ 1k",
        "C1 temp_ b 1u",
        ".ic V(c)=5 V(temp_)={start}",
        ".ic V(d)={start*2}",
        ".nodeset V(c)=2 V(d)=1m",
    ];
    assert_eq!(lines, expected);
}

/// With a single factor the simulator does not know whether that is the constant or the gain.
#[test]
fn a_polynomial_with_one_factor_has_no_constant() {
    assert_eq!(element("E1 a b POLY(1) a 0 3"), "E1 a b POLY(1) a 0 0 3");
}
