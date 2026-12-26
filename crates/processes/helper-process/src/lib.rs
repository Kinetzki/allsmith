//! Runs a helper program within limits, in a folder of its own that nothing remains of.
//!
//! A helper ends together with the program that started it, for whatever reason that ends, and it never opens a window.

mod error_windows;
mod folder;
mod installation;
mod job_object;
mod output;
mod paused;
mod process;
mod stop;
#[cfg(test)]
mod tests;
mod turn;

pub use folder::{Folder, remove_abandoned};
pub use installation::{install_beside_built_programs, installed_beside};
pub use output::{last_lines, private_folders, read_limited, without_folders};
pub use process::{Ending, Limits, Process};
pub use stop::Stop;
pub use turn::{Turn, Turns};
