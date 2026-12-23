use std::{
    fs,
    path::{Path, PathBuf},
};

use allsmith_project_store::{ExportScope, FolderRepository, ProjectRepository};

use crate::support::{PART, Workspace, create_junction, describe, files_below};

const CONTENT: &[u8] = b"exported";

/// Neither writing nor reading may work, and nothing on the disk may change.
fn assert_refused(workspace: &Workspace, repository: &FolderRepository, path: &str) {
    let before = files_below(workspace.outer());
    for overwrite in [false, true] {
        let error = repository
            .write_export(Path::new(path), CONTENT, overwrite, ExportScope::ProjectOnly)
            .expect_err(&format!("{path:?} was written"));
        assert_eq!(describe(&error), ("OutsideProject", path.to_owned()), "writing {path:?}");
    }
    assert_eq!(files_below(workspace.outer()), before, "{path:?}");
}

fn assert_unreadable(repository: &FolderRepository, path: &str) {
    let error =
        repository.read_external(Path::new(path), ExportScope::ProjectOnly).expect_err(&format!("{path:?} was read"));
    assert_eq!(describe(&error), ("OutsideProject", path.to_owned()), "reading {path:?}");
}

#[test]
fn t_store_06_agent_paths_cannot_leave_the_project() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    fs::write(workspace.outer().join("secret.step"), "secret").expect("writes");
    workspace.write("models/a.step", "mine");
    let outer = workspace.outer().display();
    let project = workspace.project.display();
    let mut paths = vec![
        String::new(),
        ".".to_owned(),
        "models/..".to_owned(),
        "../secret.step".to_owned(),
        "models/../../secret.step".to_owned(),
        "missing/../../secret.step".to_owned(),
        "../bracket/a.step".to_owned(),
        "../bracket2/a.step".to_owned(),
        format!("{outer}/secret.step"),
        format!("{project}/../secret.step"),
        format!("{project}"),
        format!("{project}2/a.step"),
    ];
    if cfg!(windows) {
        paths.extend([
            r"..\secret.step".to_owned(),
            r"\secret.step".to_owned(),
            "C:secret.step".to_owned(),
            r"\\localhost\C$\secret.step".to_owned(),
            r"\\server.invalid\share\a.step".to_owned(),
            format!(r"\\?\{outer}\secret.step"),
            format!(r"\\?\{project}\..\secret.step"),
            format!(r"\\?\{project}\a.step"),
            format!(r"\\.\{project}\a.step"),
            r"\\.\pipe\allsmith".to_owned(),
            r"\\.\PhysicalDrive0".to_owned(),
            r"\\?\GLOBALROOT\Device\Null".to_owned(),
        ]);
    }
    for path in paths {
        assert_refused(&workspace, &repository, &path);
        assert_unreadable(&repository, &path);
    }
}

#[test]
fn t_store_06_names_with_a_special_meaning_are_refused_everywhere_in_the_path() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    workspace.write("a.step", "mine");
    let paths = [
        "CON",
        "con.step",
        "NUL",
        "nul.step",
        "models/AUX",
        "PRN.pdf",
        "COM1",
        "com1.step",
        "LPT9.dxf",
        "COM¹",
        "NUL/a.step",
        "CONOUT$",
        "a.step:x",
        "a.step::$DATA",
        "models:x/a.step",
        "a.step.",
        "a.step ",
        "a.step. .",
        "models./a.step",
        "models /a.step",
        "a?.step",
        "a*.step",
        "a|b.step",
        "a\u{1}.step",
        ".allsmith::$INDEX_ALLOCATION/x",
    ];
    for path in paths {
        assert_refused(&workspace, &repository, path);
        assert_unreadable(&repository, path);
    }
    assert_eq!(workspace.read("a.step"), "mine");
}

#[test]
fn t_store_06_links_that_lead_out_are_refused() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    let elsewhere = workspace.outer().join("elsewhere");
    fs::create_dir(&elsewhere).expect("creates");
    fs::write(elsewhere.join("secret.step"), "secret").expect("writes");
    create_junction(&workspace.file("out"), &elsewhere);
    create_junction(&workspace.file("up"), workspace.outer());
    create_junction(&workspace.file("detour"), &workspace.file("up"));
    let gone = workspace.outer().join("gone");
    fs::create_dir(&gone).expect("creates");
    create_junction(&workspace.file("dangling"), &gone);
    fs::remove_dir(&gone).expect("removes");
    let circle = workspace.file("circle");
    fs::create_dir(&circle).expect("creates");
    create_junction(&workspace.file("round"), &circle);
    fs::remove_dir(&circle).expect("removes");
    create_junction(&circle, &workspace.file("round"));

    let absolute = workspace.file("out").join("a.step").display().to_string();
    for path in [
        "out/secret.step",
        "out/a.step",
        "out/new/a.step",
        "up/a.step",
        "detour/elsewhere/secret.step",
        "dangling/a.step",
        "dangling",
        "circle/a.step",
        "out",
        &absolute,
    ] {
        assert_refused(&workspace, &repository, path);
        assert_unreadable(&repository, path);
    }
    assert!(!gone.exists());
}

#[test]
fn t_store_06_links_back_into_the_private_parts_are_refused() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    create_junction(&workspace.file("alias"), &workspace.file("parts"));
    create_junction(&workspace.file("root"), &workspace.project);
    create_junction(&workspace.file("state"), &workspace.file(".allsmith"));
    for path in [
        "alias/a.step",
        "root/parts/a.step",
        "root/project.json",
        "root/root/alias/a.step",
        "state/journal",
        "state/a.step",
    ] {
        assert_refused(&workspace, &repository, path);
    }
    for (path, expected) in
        [("root/exports/a.step", "bracket/exports/a.step"), ("root/root/exports/b.step", "bracket/exports/b.step")]
    {
        let written = repository
            .write_export(Path::new(path), CONTENT, false, ExportScope::ProjectOnly)
            .expect("a link that stays inside is fine");
        assert!(written.ends_with(expected), "{written:?}");
    }
}

#[test]
fn t_store_06_a_symbolic_link_that_leads_out_is_refused() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    let secret = workspace.outer().join("secret.step");
    fs::write(&secret, "secret").expect("writes");
    if let Err(error) = symlink_file(&secret, &workspace.file("link.step")) {
        println!("SKIPPED: this Windows account may not create symbolic links ({error})");
        return;
    }
    symlink_file(&workspace.outer().join("new.step"), &workspace.file("dangling.step")).expect("links");
    for path in ["link.step", "dangling.step"] {
        assert_refused(&workspace, &repository, path);
        assert_unreadable(&repository, path);
    }
    assert_eq!(fs::read_to_string(&secret).expect("reads"), "secret");
}

#[cfg(windows)]
fn symlink_file(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::windows::fs::symlink_file(target, link)
}

#[cfg(not(windows))]
fn symlink_file(target: &Path, link: &Path) -> std::io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

#[test]
fn t_store_06_the_projects_own_files_are_not_export_targets() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    let paths = [
        "project.json",
        "PROJECT.JSON",
        "./models/../project.json",
        PART,
        "parts/a.step",
        "Parts/a.step",
        "parts/sub/a.step",
        "assemblies/a.step",
        "drawings/a.pdf",
        "Drawings/a.pdf",
        "imports/a.step",
        "IMPORTS",
        ".allsmith/journal",
        ".allsmith/lock",
        ".AllSmith/save/committed",
        ".allsmith",
    ];
    for path in paths {
        assert_refused(&workspace, &repository, path);
    }
    let absolute = workspace.file("project.json").display().to_string();
    assert_refused(&workspace, &repository, &absolute);
}

#[test]
#[cfg(windows)]
fn t_store_06_short_names_do_not_hide_the_projects_own_files() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    let mut tested = 0;
    for (short, path) in
        [("ALLSMI~1", "ALLSMI~1/a.step"), ("ASSEMB~1", "ASSEMB~1/a.step"), ("PROJEC~1.JSO", "PROJEC~1.JSO")]
    {
        if workspace.file(short).exists() {
            assert_refused(&workspace, &repository, path);
            tested += 1;
        }
    }
    if tested == 0 {
        println!("SKIPPED: this volume has no short file names");
    }
}

#[test]
fn t_store_06_paths_inside_the_project_work() {
    let workspace = Workspace::new();
    let repository = workspace.open_with_project();
    let absolute = workspace.file("absolute.step");
    let through_parent = workspace.outer().join("bracket").join("..").join("bracket").join("parent.step");
    let cases: Vec<(PathBuf, &str)> = vec![
        ("a.step".into(), "a.step"),
        ("./exports/new/b.stl".into(), "exports/new/b.stl"),
        ("exports/../Gehäuse Ø 5.pdf".into(), "Gehäuse Ø 5.pdf"),
        ("projects.json".into(), "projects.json"),
        ("exports/parts/c.step".into(), "exports/parts/c.step"),
        (absolute, "absolute.step"),
        (through_parent, "parent.step"),
    ];
    for (path, expected) in cases {
        let written = repository
            .write_export(&path, CONTENT, false, ExportScope::ProjectOnly)
            .unwrap_or_else(|error| panic!("{path:?}: {error:?}"));
        assert_eq!(fs::read(workspace.file(expected)).expect("written"), CONTENT, "{path:?}");
        assert!(written.is_absolute() && !written.to_string_lossy().starts_with(r"\\?\"), "{written:?}");
        assert_eq!(
            fs::canonicalize(&written).expect("exists"),
            fs::canonicalize(workspace.file(expected)).expect("exists")
        );
        assert_eq!(repository.read_external(&path, ExportScope::ProjectOnly).expect("reads"), CONTENT, "{path:?}");
    }
}

#[test]
fn a_missing_file_inside_the_project_is_named_relative_to_it() {
    let workspace = Workspace::new();
    let repository = workspace.open();
    let error = repository
        .read_external(&workspace.file("models").join("a.step"), ExportScope::ProjectOnly)
        .expect_err("missing");
    assert_eq!(error.to_string(), "could not access models/a.step");
}
