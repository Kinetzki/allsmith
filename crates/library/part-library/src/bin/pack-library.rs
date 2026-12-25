//! Packs KiCad's libraries into the file that ships with allsmith. `scripts/fetch-libraries.ps1` runs this.

use std::{
    env,
    error::Error,
    fs,
    path::{Path, PathBuf},
    process::ExitCode,
};

use allsmith_part_library::packing::pack;

fn main() -> ExitCode {
    let paths: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    let [symbols, footprints, file] = paths.as_slice() else {
        eprintln!("usage: pack-library <folder with symbols> <folder with footprints> <file to write>");
        return ExitCode::from(2);
    };
    match run(symbols, footprints, file) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("the library cannot be packed:\n{error}");
            ExitCode::FAILURE
        }
    }
}

fn run(symbols: &Path, footprints: &Path, file: &Path) -> Result<(), Box<dyn Error>> {
    let packing = pack(symbols, footprints)?;
    fs::write(file, &packing.file).map_err(|error| format!("{}: {error}", file.display()))?;
    println!(
        "{} symbols and {} footprints from {} libraries in {:.1} MB",
        packing.symbols,
        packing.footprints,
        packing.libraries,
        packing.file.len() as f64 / 1e6
    );
    Ok(())
}
