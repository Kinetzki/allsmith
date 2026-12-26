//! Where a helper lies: in a folder beside our programs.

use std::{
    env, fs, io,
    path::{Path, PathBuf},
};

/// The folder of a helper beside this program. Without `\\?\` in front, as paths from `canonicalize` have it, because
/// some programs do not find their own files then.
pub fn installed_beside(program: &Path, helper: &str) -> PathBuf {
    let folder = program.with_file_name(helper);
    let rest = folder.to_str().and_then(|folder| folder.strip_prefix(r"\\?\"));
    let on_drive = rest.filter(|rest| rest.as_bytes().get(1) == Some(&b':'));
    on_drive.map(PathBuf::from).unwrap_or(folder)
}

/// For the build script of the crate that uses the helper: puts what `scripts/fetch-<helper>.ps1` left in `.deps` where
/// `installed_beside` looks for it. Without it the build goes on, but says so.
pub fn install_beside_built_programs(helper: &str) -> io::Result<()> {
    let variable = |name| env::var_os(name).map(PathBuf::from).ok_or_else(|| io::Error::other(format!("no {name}")));
    let fetched = variable("CARGO_MANIFEST_DIR")?.join("../../../.deps").join(helper);
    // The folder has to exist so that cargo can see the helper arrive in it.
    fs::create_dir_all(&fetched)?;
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed={}", fetched.display());
    if fs::read_dir(&fetched)?.next().is_none() {
        println!("cargo:warning=there is no {helper} yet, scripts/fetch-{helper}.ps1 gets it");
        return Ok(());
    }
    let out = variable("OUT_DIR")?;
    // OUT_DIR is <profile folder>/build/<package>-<hash>/out. Tests run in the folder `deps`.
    let profile = out.ancestors().nth(3).ok_or_else(|| io::Error::other("OUT_DIR has an unexpected layout"))?;
    for folder in [profile.to_path_buf(), profile.join("deps")] {
        let installed = folder.join(helper);
        if installed.exists() {
            fs::remove_dir_all(&installed)?;
        }
        link(&fetched, &installed)?;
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
