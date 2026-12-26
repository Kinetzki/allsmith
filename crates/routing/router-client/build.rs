//! Puts the router beside the programs, where `RouterProgram::beside_current_exe` looks for it.

fn main() -> std::io::Result<()> {
    allsmith_helper_process::install_beside_built_programs("router")
}
