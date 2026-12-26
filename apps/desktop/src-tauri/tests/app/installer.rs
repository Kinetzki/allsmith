//! What our hooks add to Tauri's installer, tried out in one that brings nothing but a router. Unlike the real one, it
//! leaves no traces in Windows.

use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

/// The parts of Tauri's script that the hooks rely on, in its order.
const SCRIPT: &str = r#"
Unicode true
SilentInstall silent
RequestExecutionLevel user
!include LogicLib.nsh
!include x64.nsh
!define MAINBINARYNAME "allsmith-desktop"
!define PRODUCTNAME "allsmith"
Var PassiveMode
!macro CheckIfAppIsRunning executablePath productName
  ${If} ${FileExists} "${executablePath}.is-running"
    Abort
  ${EndIf}
!macroend
!include "@HOOKS@"
Name "${PRODUCTNAME}"
OutFile "setup.exe"
InstallDir "$TEMP\allsmith"
Section
  SetOutPath $INSTDIR
  !insertmacro NSIS_HOOK_PREINSTALL
  !insertmacro CheckIfAppIsRunning "$INSTDIR\${MAINBINARYNAME}.exe" "${PRODUCTNAME}"
  CreateDirectory "$INSTDIR\router"
  File "/oname=router\freerouting.jar" "new.jar"
SectionEnd
"#;

/// `npm run bundle` downloads it into Tauri's own folder.
fn makensis() -> PathBuf {
    let tools = PathBuf::from(env::var_os("LOCALAPPDATA").unwrap()).join("tauri");
    let folders = fs::read_dir(&tools).unwrap().map(|entry| entry.unwrap().path());
    let mut programs = folders.map(|folder| folder.join("makensis.exe")).filter(|program| program.is_file());
    programs.next().unwrap_or_else(|| panic!("{} has no NSIS; run `npm run bundle`", tools.display()))
}

fn setup(folder: &Path) -> PathBuf {
    let hooks = Path::new(env!("CARGO_MANIFEST_DIR")).join("installer-hooks.nsh");
    fs::write(folder.join("setup.nsi"), SCRIPT.replace("@HOOKS@", hooks.to_str().unwrap())).unwrap();
    fs::write(folder.join("new.jar"), "new").unwrap();
    // The other hook is not used here, which makensis would only warn about.
    let built = Command::new(makensis()).args(["/V2", "setup.nsi"]).current_dir(folder).output().unwrap();
    assert!(built.status.success(), "{}", String::from_utf8_lossy(&built.stdout));
    folder.join("setup.exe")
}

/// Files with what each of them says.
type Files<'a> = &'a [(&'a str, &'a str)];

/// What is there, with what each file says.
fn files(folder: &Path) -> Vec<(String, String)> {
    let mut found = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        for path in fs::read_dir(next).unwrap().map(|entry| entry.unwrap().path()) {
            if path.is_dir() {
                folders.push(path);
            } else {
                let name = path.strip_prefix(folder).unwrap().to_str().unwrap().replace('\\', "/");
                found.push((name, fs::read_to_string(path).unwrap()));
            }
        }
    }
    found.sort();
    found
}

#[test]
#[ignore = "needs NSIS, which `npm run bundle` downloads"]
fn t_shell_08_an_update_keeps_nothing_of_an_older_router_or_simulator() {
    let scratch = tempfile::tempdir().unwrap();
    let setup = setup(scratch.path());
    let old = [
        ("my project/part.json", "own"),
        ("router/freerouting.jar", "old"),
        ("router/runtime/lib/old.dll", "old"),
        ("simulator/bin/ngspice.exe", "old"),
        ("simulator/lib/ngspice/old.cm", "old"),
    ];
    let running = [&old[..], &[("allsmith-desktop.exe.is-running", "")]].concat();
    let foreign = [("router/settings.txt", "own"), ("simulator/settings.txt", "own")];
    let new = ("router/freerouting.jar", "new");
    let cases: [(&str, Files, Files); 4] = [
        ("an older version", &old, &[old[0], new]),
        ("an older version that is running, and is not to be closed", &running, &running),
        ("a folder that is not ours", &foreign, &[new, foreign[0], foreign[1]]),
        ("nothing", &[], &[new]),
    ];
    for (number, (name, before, after)) in cases.into_iter().enumerate() {
        let folder = scratch.path().join(format!("installed {number}"));
        for (file, content) in before {
            let path = folder.join(file);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, content).unwrap();
        }
        // NSIS wants the folder last and without quotes, even if there are spaces in it.
        let mut run = Command::new(&setup);
        std::os::windows::process::CommandExt::raw_arg(&mut run, format!("/S /D={}", folder.display()));
        run.status().unwrap();
        let mut after: Vec<_> = after.iter().map(|(file, content)| (file.to_string(), content.to_string())).collect();
        after.sort();
        assert_eq!(files(&folder), after, "{name}");
    }
}
