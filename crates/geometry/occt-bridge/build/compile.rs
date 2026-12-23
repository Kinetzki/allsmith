use std::{fs, path::PathBuf};

use crate::{libraries::LINKED, locate::Occt};

pub fn compile_and_link(occt: &Occt) -> Result<(), String> {
    println!("cargo:rerun-if-changed=src/ffi.rs");
    println!("cargo:rerun-if-changed=cpp");
    cxx_build::bridge("src/ffi.rs")
        .files(sources()?)
        .include("cpp")
        .flag("/external:W0")
        .flag("/external:anglebrackets")
        // Without it an exception leaves C++ objects behind, and `catch (...)` hides memory faults.
        .flag("/EHsc")
        .include(&occt.include)
        .std("c++17")
        // OCCT's containers are templates, so without this debug builds are many times slower.
        .opt_level(2)
        .define("NOMINMAX", None)
        .define("_USE_MATH_DEFINES", None)
        .try_compile("allsmith-occt")
        .map_err(|error| format!("the OCCT bridge did not compile: {error}"))?;

    println!("cargo:rustc-link-search=native={}", occt.lib.display());
    for library in LINKED {
        println!("cargo:rustc-link-lib=dylib={library}");
    }
    Ok(())
}

fn sources() -> Result<Vec<PathBuf>, String> {
    let entries = fs::read_dir("cpp").map_err(|error| format!("cannot list cpp/: {error}"))?;
    let mut files: Vec<PathBuf> = entries
        .filter_map(|entry| Some(entry.ok()?.path()))
        .filter(|path| path.extension().is_some_and(|e| e == "cxx"))
        .collect();
    files.sort();
    Ok(files)
}
