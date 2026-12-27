use crate::{element, names, read_file};

/// The file has a good diode, too. Nothing with the word `evil` may come out.
fn survives(file: &str) -> Vec<String> {
    let found = read_file(file);
    let lines = found.models.iter().flat_map(|model| &model.lines);
    for line in lines {
        assert!(!line.to_lowercase().contains("evil"), "{line}\n{file}");
    }
    let names = names(&found.models);
    assert!(names.contains(&"GOOD"), "{names:?}\n{file}");
    names.into_iter().map(str::to_owned).collect()
}

#[test]
fn t_reader_04_nothing_that_starts_programs_or_touches_files_comes_out() {
    for statement in [
        ".control\nshell evil.exe\n.endc",
        ".CONTROL\nSHELL evil.exe\n.ENDC",
        ".control\nshell evil.exe",
        ".include evil.lib",
        ".INC 'evil.lib'",
        ".include\n+ evil.lib",
        "+ .include evil.lib",
        "* a comment\n+ .include evil.lib",
        ".lib C:\\evil.lib tt",
        ".LIB \"evil.lib\"",
        ".csparam a={evil}",
        ".func f(x) {system(\"evil.exe\")}",
        ".param a='shell evil.exe'",
        ".model PROCESS d_process(process_file=\"evil.exe\")",
        ".model PROCESS D_PROCESS (process_file=\"evil.exe\")",
        ".model PROCESS d_cosim(simulation=\"evil.dll\")",
        ".model FILE filesource (file=\"evil.txt\" amploffset=[0 0])",
        ".model FILE d_source(input_file=\"evil.txt\")",
        ".model TABLE table2d(file=\"evil.txt\")",
        ".model D2 D(IS=1n file=\"evil.txt\")",
        ".model D2 D(IS=1n) \n+ .include evil.lib",
        "A1 [a b] null PROCESS evil",
        "shell evil.exe",
    ] {
        assert_eq!(survives(&format!(".model GOOD D\n.param between=1\n{statement}\n")), ["GOOD"], "{statement}");
    }
}

#[test]
fn t_reader_04_a_part_that_tries_it_is_refused() {
    for statement in [
        ".include evil.lib",
        ".LIB evil.lib",
        "R1 a b 1k\n.inc evil.lib",
        "R1 a b 1k\n+ .include evil.lib",
        "R1 a b 1k\r.include evil.lib",
        "R1 a b 1k\u{2028}.include evil.lib",
        "R1 a b 1k\u{b}.include evil.lib",
        "R1 a b 1k $evil.exe",
        "R1 a b \"evil.exe\"",
        "R1 a{shell(evil.exe)} b 1k",
        "R1 a b {`evil`}",
        "V1 a b PWL FILE=evil.txt",
        "V1 a b PWL(FILE=\"evil.txt\")",
        "V1 a b PWL(0 0 1 1) file=\"evil.txt\"",
        "V1 a b wavefile=evil.wav chan=0",
        "V1 a b filesource(evil)",
        "V1 a b DC 1 external evil.exe",
        "B1 a b V={system(\"evil.exe\")}",
        "B1 a b V={evil(1)}",
        "B1 a b V={V(a)}\n+ .include evil.lib",
        "E1 a b VALUE={TABLE(V(a), file=\"evil.txt\")}",
        "E1 a b TABLE {V(a)} = (file, evil.txt)",
        "A1 a b evil.exe",
        "X1 a b evil.exe",
        "D1 a b PROCESS\n.model PROCESS d_process(process_file=\"evil.exe\")",
        "A1 a b FILE\n.model FILE filesource(file=\"evil.txt\")",
    ] {
        let file = format!(".model GOOD D\n.subckt BAD a b\n{statement}\n.ends\n");
        assert_eq!(survives(&file), ["GOOD"], "{statement}");
    }
}

#[test]
fn t_reader_04_what_stands_in_a_comment_goes_with_it() {
    for comment in
        ["; .include evil.lib", "$ .include evil.lib", ";\n* evil\n$ evil", "; \"\n.control\nshell evil.exe\n.endc"]
    {
        let file = format!(".model GOOD D\n.subckt PART a b\nR1 a b 1k {comment}\n.ends\n");
        assert_eq!(survives(&file), ["GOOD", "PART"], "{comment}");
    }
}

#[test]
fn a_shape_of_a_source_stays_one() {
    assert_eq!(element("V1 a b EXP(0 5 0 1u 2u 1u)"), "V1 a b EXP(0 5 0 1u 2u 1u)");
}
