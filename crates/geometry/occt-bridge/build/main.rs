//! Compiles the C++ side of the bridge and links it with the OCCT binaries in `.deps/`.

mod compile;
mod install;
mod libraries;
mod locate;

fn main() {
    println!("cargo:rerun-if-changed=build");
    let result = locate::Occt::from_env().and_then(|occt| {
        compile::compile_and_link(&occt)?;
        install::copy_dlls_beside_binaries(&occt)
    });
    if let Err(reason) = result {
        eprintln!("error: {reason}");
        std::process::exit(1);
    }
}
