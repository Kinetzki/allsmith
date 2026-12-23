use std::{env, path::PathBuf};

/// Where the prebuilt OCCT and the libraries it loads were unpacked.
pub struct Occt {
    pub include: PathBuf,
    pub lib: PathBuf,
    pub dll_folders: Vec<PathBuf>,
}

impl Occt {
    pub fn from_env() -> Result<Self, String> {
        let occt = folder("ALLSMITH_OCCT_DIR", "inc/Standard_Version.hxx")?;
        let third_party = folder("ALLSMITH_OCCT_3RDPARTY_DIR", "tbb-2021.13.0-x64/bin/tbb12.dll")?;
        let binaries = occt.join("win64/vc14");
        let mut dll_folders = vec![binaries.join("bin")];
        dll_folders.extend(crate::libraries::THIRD_PARTY_FOLDERS.iter().map(|name| third_party.join(name)));
        Ok(Self { include: occt.join("inc"), lib: binaries.join("lib"), dll_folders })
    }
}

/// Reads a folder from `variable` and checks that `probe` exists inside it.
fn folder(variable: &str, probe: &str) -> Result<PathBuf, String> {
    println!("cargo:rerun-if-env-changed={variable}");
    let hint = "Run scripts/fetch-occt.ps1 from the repository root to install OCCT into .deps/";
    let path = PathBuf::from(env::var_os(variable).ok_or_else(|| {
        format!("{variable} is not set. It comes from .cargo/config.toml, so build inside the repository. {hint}")
    })?);
    if path.join(probe).is_file() {
        return Ok(path);
    }
    Err(format!("OCCT was not found: {} is missing. {hint}", path.join(probe).display()))
}
