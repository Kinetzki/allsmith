use std::{
    env, fs,
    path::{Path, PathBuf},
};

use crate::{
    libraries::{LINKED, LOADED},
    locate::Occt,
};

/// Windows looks for DLLs beside the executable first. Binaries land in the profile folder and
/// tests in its `deps`, so with copies in both nothing depends on PATH.
pub fn copy_dlls_beside_binaries(occt: &Occt) -> Result<(), String> {
    let out = PathBuf::from(env::var_os("OUT_DIR").ok_or("OUT_DIR is not set")?);
    // OUT_DIR is <profile folder>/build/<package>-<hash>/out.
    let profile = out.ancestors().nth(3).ok_or("OUT_DIR has an unexpected layout")?;
    for name in LINKED.iter().chain(LOADED) {
        let file = format!("{name}.dll");
        let source = occt
            .dll_folders
            .iter()
            .map(|folder| folder.join(&file))
            .find(|path| path.is_file())
            .ok_or_else(|| format!("{file} is missing from the OCCT download"))?;
        for folder in [profile.to_path_buf(), profile.join("deps")] {
            copy_if_changed(&source, &folder.join(&file))?;
        }
    }
    Ok(())
}

/// A running worker keeps its DLLs locked, so up-to-date copies are left alone.
fn copy_if_changed(source: &Path, target: &Path) -> Result<(), String> {
    println!("cargo:rerun-if-changed={}", target.display());
    let size = |path: &Path| fs::metadata(path).map(|data| data.len()).ok();
    if size(source) == size(target) {
        return Ok(());
    }
    fs::copy(source, target).map(|_| ()).map_err(|error| format!("cannot copy to {}: {error}", target.display()))
}
