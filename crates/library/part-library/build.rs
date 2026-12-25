//! Puts the packed library beside the programs, where `Places::beside_current_exe` looks for it.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

fn main() -> io::Result<()> {
    let variable = |name| env::var_os(name).map(PathBuf::from).ok_or_else(|| io::Error::other(format!("no {name}")));
    let fetched = variable("CARGO_MANIFEST_DIR")?.join("../../../.deps/library");
    // The folder has to exist so that cargo can see the library arrive in it.
    fs::create_dir_all(&fetched)?;
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", fetched.display());
    let library = fetched.join("kicad.parts");
    if !library.is_file() {
        println!(
            "cargo:warning=there is no library of symbols and footprints yet, scripts/fetch-libraries.ps1 gets it"
        );
        return Ok(());
    }
    let out = variable("OUT_DIR")?;
    // OUT_DIR is <profile folder>/build/<package>-<hash>/out. Tests run in the folder `deps`.
    let profile = out.ancestors().nth(3).ok_or_else(|| io::Error::other("OUT_DIR has an unexpected layout"))?;
    [profile.to_path_buf(), profile.join("deps")].iter().try_for_each(|folder| copy(&library, &folder.join("library")))
}

fn copy(library: &Path, folder: &Path) -> io::Result<()> {
    fs::create_dir_all(folder)?;
    fs::copy(library, folder.join("kicad.parts"))?;
    Ok(())
}
