//! T-KICAD-01 with whole projects: the demos that come with KiCad 10, and small schematics of KiCad 8 and 9.

use std::{
    fs,
    path::{Path, PathBuf},
};

use allsmith_kicad_format::{
    KicadProject, read_project,
    testing::{kicad, no_models},
};

use super::{
    compare::{compare, differences},
    export, netlist,
    support::{Files, check_model, read},
};

/// More would hide the first ones, which usually explain the rest.
const SHOWN: usize = 20;

/// Copies the schematics and settings below a folder, and returns those of all projects without their ending.
fn copied(from: &Path, to: &Path) -> Vec<PathBuf> {
    fs::create_dir_all(to).unwrap();
    let mut projects = Vec::new();
    let mut entries: Vec<_> = fs::read_dir(from).unwrap().map(|entry| entry.unwrap().path()).collect();
    entries.sort();
    for source in entries {
        let target = to.join(source.file_name().unwrap());
        if source.is_dir() {
            projects.extend(copied(&source, &target));
        } else if source.extension().is_some_and(|ending| ending == "kicad_sch" || ending == "kicad_pro") {
            // A copy made by the system would keep the mark that KiCad's own files cannot be written.
            fs::write(&target, fs::read(&source).unwrap()).unwrap();
            if source.extension().unwrap() == "kicad_pro" && source.with_extension("kicad_sch").is_file() {
                projects.push(target.with_extension(""));
            }
        }
    }
    projects
}

fn read_ours(project: &Path) -> KicadProject {
    let folder = project.parent().unwrap();
    let read = |file: &str| Ok::<_, std::io::Error>(fs::read(folder.join(file)).ok());
    let project = read_project(project.file_name().unwrap().to_str().unwrap(), &read, &no_models).unwrap().item;
    check_model(&project);
    project
}

/// The netlist of KiCad lists neither components that are not on the board nor those whose reference begins with `#`
/// (`NETLIST_EXPORTER_XML::makeListOfNets`). All other pins are compared.
#[test]
#[ignore = "needs KiCad 10"]
fn t_kicad_01_every_pin_of_the_demo_projects_is_on_kicads_net() {
    let folder = tempfile::tempdir().unwrap();
    let projects = copied(&kicad().join("share/kicad/demos"), folder.path());
    let (mut pins, mut report) = (0, String::new());
    for project in &projects {
        let theirs = export::netlist(&project.with_extension("kicad_sch"));
        let ours = read_ours(project);
        pins += compare(&ours, &theirs.nets).pins;
        let found = differences(&ours, &theirs);
        if !found.is_empty() {
            let name = project.file_name().unwrap().display();
            let shown: Vec<_> = found.iter().take(SHOWN).map(String::as_str).collect();
            report += &format!("{name} has {} differences, such as\n  {}\n", found.len(), shown.join("\n  "));
        }
    }
    assert!(report.is_empty(), "{report}");
    assert!(projects.len() >= 35 && pins >= 18_000, "only {} projects with {pins} pins", projects.len());
}

/// The same schematic, written as either version does it: a sheet that stands there twice, a bus into both, a part with
/// three units and one with hidden supply pins. What KiCad 10 made of it is in `small.net`.
#[test]
fn t_kicad_01_files_of_kicad_8_and_9_have_kicads_nets() {
    let versions = [
        [include_str!("files/kicad8/small.kicad_sch"), include_str!("files/kicad8/stage.kicad_sch")],
        [include_str!("files/kicad9/small.kicad_sch"), include_str!("files/kicad9/stage.kicad_sch")],
    ];
    let kicad = netlist::read(include_str!("files/small.net"));
    assert_eq!((kicad.nets.len(), kicad.parts.len()), (12, 14));
    for [first, stage] in versions {
        let files = [("small.kicad_sch", first), ("stage.kicad_sch", stage)];
        let files: Files = files.into_iter().map(|(name, text)| (name.to_owned(), text.to_owned())).collect();
        let project = read(&files).unwrap().item;
        assert_eq!(compare(&project, &kicad.nets).pins, 40);
        assert_eq!(differences(&project, &kicad), [""; 0]);
    }
}
