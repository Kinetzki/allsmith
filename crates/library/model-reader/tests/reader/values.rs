use std::collections::BTreeMap;

use crate::{model, read_file};

#[test]
fn t_reader_10_values_that_the_file_uses_but_does_not_define() {
    let found = read_file(
        "\
.param half={V_out/2} given=3
.subckt x a b PARAMS: k={r_load*2}
E1 a b VALUE={half*given*V(c,vsense)*TEMP*TIME*PI*E*GMIN*VT*k}
R1 c b {v_OUT}
R2 vsense b 1k
X1 a b y h={r_trim}
.ends
.subckt y a b PARAMS: h=1
R1 a b {h*r_low}
.ends
",
    );
    assert_eq!(found.refused, []);
    assert_eq!(found.models[0].needs, ["r_load", "r_low", "r_trim", "V_out"]);
    assert_eq!(found.models[1].needs, ["r_low"]);
}

#[test]
fn t_reader_10_a_part_inside_needs_it_too() {
    let part = model(".subckt x a b\nX1 a b y\n.subckt y a b\nR1 a b {r_low}\n.ends y\n.ends x");
    assert_eq!(part.needs, ["r_low"]);
}

#[test]
fn t_reader_10_presets_have_the_text_of_their_value() {
    let part = model(".subckt x a b PARAMS: Rise=10n k={2*3} low=-1.5\nR1 a b {rise*K*low}\n.ends");
    let expected = [("Rise", "10n"), ("k", "{2*3}"), ("low", "-1.5")];
    assert_eq!(part.presets, expected.map(|(name, text)| (name.to_owned(), text.to_owned())).into());
    assert_eq!((part.needs, part.lines.len()), (Vec::new(), 3));
    assert_eq!(model(".model D1 D").presets, BTreeMap::new());
}

/// Nobody would know which of the two whoever sets one changes.
#[test]
fn a_preset_that_depends_on_another_value_is_refused() {
    let found = read_file(".subckt x a b PARAMS: k=1 h={k*2}\nR1 a b {h}\n.ends");
    assert_eq!(found.refused[0].reason, "the preset of h depends on other values, which is not supported");
}
