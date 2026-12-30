//! Several parts that become STL files at once.

use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use allsmith_desktop_lib::{
    dialogs::Existing,
    exchange::{export_all_as_user, export_names},
};
use allsmith_doc_model::{ExportItem, Part, PartId, Project};
use allsmith_project_store::check_file_name;
use allsmith_session::{ErrorCode, ExportFormat, Session, SessionError, testing::samples::box_part};
use serde_json::json;
use tempfile::TempDir;

use crate::support::{Window, on_disk};

fn project(names: &[&str]) -> Project {
    let mut project = Project::new("Parts");
    project.parts = names
        .iter()
        .map(|name| Part { id: PartId::new(), name: (*name).to_owned(), left_out_of_export: false, features: vec![] })
        .collect();
    project
}

/// In the order of the parts.
fn files(names: &[&str]) -> Vec<String> {
    let project = project(names);
    let files = export_names(&project, ExportFormat::Stl);
    project.parts.iter().map(|part| files[&ExportItem::Part(part.id)].clone()).collect()
}

#[test]
fn t_shell_49_files_are_called_like_the_parts_as_far_as_windows_allows() {
    let cases = [
        ("Antenna holder", "Antenna holder.stl"),
        ("Gehäuse 変速機 v1.2", "Gehäuse 変速機 v1.2.stl"),
        ("M3/8: \"left\" <old>", "M3_8_ _left_ _old_.stl"),
        ("..\\..\\Nose", ".._.._Nose.stl"),
        ("Nose. .", "Nose.stl"),
        ("CON", "_CON.stl"),
        ("lpt1.old", "_lpt1.old.stl"),
        ("Console", "Console.stl"),
        ("...", "untitled.stl"),
    ];
    for (name, file) in cases {
        assert_eq!(files(&[name]), [file], "{name}");
        check_file_name(file).unwrap_or_else(|reason| panic!("{file}: {reason}"));
    }
}

#[test]
fn t_shell_49_no_two_parts_share_a_file() {
    let names = ["Bracket", "Bracket (2)", "bracket", "Bracket", "a/b", "a:b", "nul", "_NUL", "ΜΕΡΟΣ", "μεροσ"];
    let named = files(&names);
    assert_eq!(
        named,
        [
            "Bracket.stl",
            "Bracket (2).stl",
            "bracket (3).stl",
            "Bracket (4).stl",
            "a_b.stl",
            "a_b (2).stl",
            "_nul.stl",
            "_NUL (2).stl",
            "ΜΕΡΟΣ.stl",
            "μεροσ (2).stl"
        ]
    );
    let folder = TempDir::new().unwrap();
    for file in &named {
        fs::write(folder.path().join(file), file).unwrap();
    }
    assert_eq!(fs::read_dir(folder.path()).unwrap().count(), names.len(), "Windows takes none of them for another");
}

/// Returns the folder, or nothing when nothing was written.
fn export(
    session: &Session,
    parts: &[PartId],
    pick: impl FnMut() -> Result<Option<PathBuf>, SessionError>,
    ask: impl FnMut(&[&str]) -> Existing,
) -> Result<Option<PathBuf>, SessionError> {
    let items: Vec<_> = parts.iter().copied().map(ExportItem::Part).collect();
    let written = export_all_as_user(session, &items, ExportFormat::Stl, false, pick, ask)?;
    Ok(written.map(|written| {
        assert_eq!(written.exported.len(), parts.len());
        written.folder
    }))
}

struct Printing {
    window: Window,
    folder: TempDir,
    nose: PartId,
    holder: PartId,
}

impl Printing {
    /// Three boxes, and a folder in which a slicer has saved its own file beside an old one of ours.
    fn new() -> Self {
        let window = Window::new(|disk| (on_disk(), vec![disk.to_owned()]), false);
        window.open(window.disk.path());
        let [nose, holder, _] = ["Nose", "Holder", "Plate"].map(|name| {
            let sample = box_part(name, [30.0, 20.0, 10.0]);
            window.call("change_apply", json!({ "commands": sample.commands, "label": null }));
            sample.part
        });
        let folder = TempDir::new().unwrap();
        for (file, content) in [("Nose.stl", "old"), ("print.3mf", "slicer")] {
            fs::write(folder.path().join(file), content).unwrap();
        }
        Self { window, folder, nose, holder }
    }

    fn found(&self) -> BTreeMap<String, String> {
        files_in(self.folder.path())
    }
}

/// What lies in a folder, by name.
fn files_in(folder: &Path) -> BTreeMap<String, String> {
    let entries = fs::read_dir(folder).unwrap().map(Result::unwrap);
    entries.map(|entry| (entry.file_name().into_string().unwrap(), read(&entry.path()))).collect()
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap()
}

#[test]
fn t_shell_50_existing_files_are_asked_about_once_and_only_they_are_replaced() {
    let printing = Printing::new();
    let Printing { folder, nose, holder, .. } = &printing;
    let session = printing.window.session();
    let before = printing.found();
    let mut asked = Vec::new();
    let mut print = |parts: &[PartId], answer| {
        let ask = |names: &[&str]| {
            asked.push(names.join(", "));
            answer
        };
        let written = export(&session, parts, || Ok(Some(folder.path().to_owned())), ask).unwrap();
        written.map(|written| assert_eq!(written, folder.path())).is_some()
    };

    assert!(!print(&[*holder, *nose], Existing::Keep));
    assert_eq!(printing.found(), before);
    assert!(print(&[*holder], Existing::Keep), "nothing is in its way");
    assert!(print(&[*holder, *nose], Existing::Replace));
    assert_eq!(asked, ["Nose.stl", "Holder.stl, Nose.stl"]);
    let after = printing.found();
    assert_eq!(after.keys().collect::<Vec<_>>(), ["Holder.stl", "Nose.stl", "print.3mf"]);
    assert!(after["Nose.stl"].contains("Nose") && after["Holder.stl"].contains("Holder"), "{after:?}");
    assert_eq!(after["print.3mf"], "slicer");
}

#[test]
fn t_shell_50_all_files_go_to_another_folder_instead_or_nowhere() {
    let printing = Printing::new();
    let Printing { folder, nose, holder, .. } = &printing;
    let session = printing.window.session();
    let (before, other) = (printing.found(), TempDir::new().unwrap());
    let print = |folders: &[&Path]| {
        let mut folders = folders.iter();
        let pick = || Ok(folders.next().map(|folder| folder.to_path_buf()));
        export(&session, &[*nose, *holder], pick, |_| Existing::PickAgain).unwrap()
    };

    assert_eq!(print(&[folder.path()]), None, "the user picks no other");
    assert_eq!(print(&[folder.path(), other.path()]).as_deref(), Some(other.path()));
    assert_eq!(printing.found(), before);
    assert_eq!(files_in(other.path()).keys().collect::<Vec<_>>(), ["Holder.stl", "Nose.stl"]);
}

#[test]
fn t_shell_50_a_file_that_nobody_was_asked_about_is_never_replaced() {
    let printing = Printing::new();
    let Printing { folder, nose, holder, .. } = &printing;
    let session = printing.window.session();
    let late = folder.path().join("Holder.stl");
    let pick = || Ok(Some(folder.path().to_owned()));
    let refused = export(&session, &[*nose, *holder], pick, |names| {
        assert_eq!(names, ["Nose.stl"]);
        fs::write(&late, "somebody else's").unwrap();
        Existing::Replace
    });
    assert_eq!(refused.unwrap_err().code, ErrorCode::FileExists);
    assert_eq!(read(&late), "somebody else's");
}

#[test]
fn t_shell_50_nobody_picks_a_folder_for_a_part_that_is_gone() {
    let printing = Printing::new();
    let parts = [printing.nose, PartId::new()];
    let gone = export(&printing.window.session(), &parts, || panic!("a folder"), |_| panic!("a question"));
    assert_eq!(gone.unwrap_err().code, ErrorCode::NotFound);
}
