//! T-KICAD-13, and T-KICAD-27 for the copper: KiCad's demo boards are for us what they are for KiCad.

use super::{
    compare::differences,
    kicad::Demos,
    measured::{self, MeasuredBoard},
    ours,
    python::ask,
};

/// More would hide the first ones, which usually explain the rest.
const SHOWN: usize = 20;

#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_13_t_kicad_27_demo_boards_are_the_same_for_us_as_for_kicad() {
    let demos = Demos::copied();
    assert!(demos.boards.len() >= 19, "KiCad 10 comes with 19 demo boards, but here are {}", demos.boards.len());
    let mut report = String::new();
    let (measured, _): (Vec<MeasuredBoard>, _) = ask(measured::SCRIPT, &demos.boards);
    for (path, kicad) in demos.boards.iter().zip(measured) {
        let state = ours::state(ours::read(path).item);
        let found = differences(&kicad, &ours::measured(&state, &kicad));
        if !found.is_empty() {
            let name = path.file_stem().unwrap().display();
            let shown: Vec<_> = found.iter().take(SHOWN).map(String::as_str).collect();
            report += &format!("{name} has {} differences, such as\n  {}\n", found.len(), shown.join("\n  "));
        }
    }
    assert!(report.is_empty(), "{report}");
}
