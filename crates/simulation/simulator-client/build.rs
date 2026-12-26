//! Puts the simulator beside the programs, where `SimulatorProgram::beside_current_exe` looks for it.

fn main() -> std::io::Result<()> {
    allsmith_helper_process::install_beside_built_programs("simulator")
}
