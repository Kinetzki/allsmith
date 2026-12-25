//! Puts the router beside the programs, where `RouterProgram::beside_current_exe` looks for it.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

fn main() -> io::Result<()> {
    let variable = |name| env::var_os(name).map(PathBuf::from).ok_or_else(|| io::Error::other(format!("no {name}")));
    let fetched = variable("CARGO_MANIFEST_DIR")?.join("../../../.deps/router");
    // The folder has to exist so that cargo can see the router arrive in it.
    fs::create_dir_all(&fetched)?;
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", fetched.display());
    if fs::read_dir(&fetched)?.next().is_none() {
        println!("cargo:warning=there is no automatic router yet, scripts/fetch-router.ps1 gets it");
        return Ok(());
    }
    let out = variable("OUT_DIR")?;
    // OUT_DIR is <profile folder>/build/<package>-<hash>/out. Tests run in the folder `deps`.
    let profile = out.ancestors().nth(3).ok_or_else(|| io::Error::other("OUT_DIR has an unexpected layout"))?;
    for folder in [profile.to_path_buf(), profile.join("deps")] {
        let router = folder.join("router");
        if router.exists() {
            fs::remove_dir_all(&router)?;
        }
        link(&fetched, &router)?;
    }
    Ok(())
}

/// The files take no more room than once.
fn link(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir_all(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let (from, to) = (entry.path(), to.join(entry.file_name()));
        if entry.file_type()?.is_dir() {
            link(&from, &to)?;
        } else if fs::hard_link(&from, &to).is_err() {
            // The other folder is on another drive.
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}
