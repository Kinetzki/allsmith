//! T-FAB-03, T-FAB-05, T-FAB-09, T-FAB-13: the factory files of KiCad's demo boards show the same as those that KiCad writes.

use std::{fs, path::Path, sync::LazyLock};

use allsmith_electronics_state::BoardState;
use allsmith_fabrication_writer::{jlcpcb, package};
use serde::Deserialize;

use super::{kicad::Demos, ours, python::ask};

/// The first has 2 copper layers, pads with shapes of their own and many components on the back at odd angles. The second
/// has 4 layers, and components that are not fitted or that a mark keeps out of a list.
const BOARDS: [&str; 2] = ["StickHub", "One-Air-Max"];
/// Both work in KiCad's own Python.
const WRITE: &str = include_str!("factory.py");
const COMPARE: &str = concat!(include_str!("gerber.py"), include_str!("pictures.py"));

#[derive(Deserialize)]
struct Differences {
    pictures: Vec<String>,
    lists: Vec<String>,
    order: Vec<String>,
    job: Vec<String>,
}

/// Writing all the files takes long, so the tests share them.
static FOUND: LazyLock<Vec<Differences>> = LazyLock::new(|| {
    let demos = Demos::copied();
    let boards = demos.named(&BOARDS);
    let (first_places, _): (Vec<[i64; 2]>, _) = ask(WRITE, &boards);
    for (board, first) in boards.iter().zip(first_places) {
        let folder = board.parent().unwrap();
        let read = ours::read(board).item;
        let state = ours::state(read.clone());
        pack(&state, &folder.join("bare"));
        let settled = ours::settled(read);
        pack(&settled, folder);
        fs::write(folder.join("order.zip"), &jlcpcb(&settled, None).unwrap().files["gerbers.zip"]).unwrap();
        // On KiCad's sheet y points down, in factory files it points up.
        let own = state.footprints[0].at;
        let shift = [first[0] - own.x, -first[1] - own.y];
        fs::write(folder.join("shift.json"), serde_json::to_vec(&shift).unwrap()).unwrap();
    }
    ask(COMPARE, &boards).0
});

fn pack(state: &BoardState, folder: &Path) {
    fs::write(folder.join("ours.zip"), package(state, None).unwrap()).unwrap();
}

fn assert_same(of: impl Fn(&Differences) -> &Vec<String>) {
    let mut report = String::new();
    for (name, differences) in BOARDS.iter().zip(FOUND.iter()) {
        of(differences).iter().for_each(|line| report += &format!("{name}: {line}\n"));
    }
    assert!(report.is_empty(), "\n{report}");
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_fab_03_pictures_and_holes_are_those_of_kicad() {
    assert_same(|found| &found.pictures);
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_fab_05_placements_and_bill_of_materials_are_those_of_kicad() {
    assert_same(|found| &found.lists);
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_fab_09_endings_and_drill_files_for_jlcpcb_are_those_of_kicad() {
    assert_same(|found| &found.order);
}

#[test]
#[ignore = "needs KiCad 10"]
fn t_fab_13_the_job_file_says_the_same_as_that_of_kicad() {
    assert_same(|found| &found.job);
}
