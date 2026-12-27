use allsmith_model_reader::ModelFile;

use crate::{names, read_file};

fn left_out(found: &ModelFile) -> Vec<(usize, &str)> {
    found.left_out.iter().map(|left_out| (left_out.line, &*left_out.statement)).collect()
}

#[test]
fn t_reader_03_statements_for_a_run_are_left_out_and_listed() {
    let found = read_file(
        "\
An amplifier, tried out
.options reltol=1e-4
.model D1 D
.tran 1u 10m
.probe V(out)
.control
run
shell calc
.endc
V1 in 0 5
.step param R list 1 2
.ic V(in)=3
.END
",
    );
    assert_eq!((names(&found.models), &found.refused[..]), (vec!["D1"], &[][..]));
    let expected = [
        (1, "An amplifier, tried out"),
        (2, ".options reltol=1e-4"),
        (4, ".tran 1u 10m"),
        (5, ".probe V(out)"),
        (6, ".control"),
        (10, "V1 in 0 5"),
        (11, ".step param R list 1 2"),
        (12, ".ic V(in)=3"),
        (13, ".END"),
    ];
    assert_eq!(left_out(&found), expected);
}

#[test]
fn t_reader_03_they_are_left_out_of_a_part_too() {
    let found = read_file(".subckt x a b\n.options gmin=1e-10\nR1 a b 1k\n.print tran V(a)\n.ends\n");
    assert_eq!(found.models[0].lines, [".subckt x a b", "R1 a b 1k", ".ends x"]);
    assert_eq!(left_out(&found), [(2, ".options gmin=1e-10"), (4, ".print tran V(a)")]);
}

#[test]
fn what_only_describes_a_transistor_is_left_out_of_its_model() {
    let found = read_file(".model Q1 NPN(BF=200\n+ mfg=ACME type=switching VCEO=40)");
    assert_eq!(found.models[0].lines[2], ".model Q1 NPN(BF=200 VCEO=40)");
    assert_eq!(left_out(&found), [(1, "mfg=ACME"), (1, "type=switching")]);

    let found = read_file(".model D1 D(IS=1n mfg='ACME; http://a.example' RS=2 type=\"fast\")");
    assert_eq!(found.models[0].lines[2], ".model D1 D(IS=1n RS=2)");
    assert_eq!(found.models[0].needs, [""; 0]);
    assert_eq!(left_out(&found), [(1, "mfg='ACME; http://a.example'"), (1, "type=\"fast\"")]);
}
