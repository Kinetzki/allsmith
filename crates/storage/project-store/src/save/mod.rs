//! Saves that survive being interrupted.
//!
//! New files are staged in the private folder. A marker file then commits the save, the staged files
//! take their places and the old ones move aside, and removing the marker completes it.
//! Whoever finds a marker finishes the save. A save that fails while the program lives on is undone instead.
//!
//! So is one that meets a file which another program changed: that version stays where it is, all other files
//! go back to the old state, and the unsaved work is still in the journal.

#[cfg(test)]
mod interruption_tests;
mod plan;
mod save_area;
mod steps;

pub use plan::changes_between;
pub use save_area::SaveArea;
pub use steps::Change;
