//! Suggests places for the components of a board: connected ones near each other, inside the outline, none
//! overlapping (D52).
//!
//! The components first swim freely until their connections are short and little overlaps. Then each takes an exact
//! place near the one it has reached. At last they are moved, turned and swapped as long as that shortens connections
//! or lines them up. All of it is counted in steps and led by one fixed sequence of numbers, so that the same board
//! always gives the same suggestion (A136).

mod arrange;
mod connectors;
mod copper;
mod cover;
mod dice;
mod free;
mod ground;
mod improve;
mod layout;
mod map;
mod parts;
mod pulls;
mod rooms;
mod rough;
mod seats;
mod serving;
mod settle;
mod spacing;
mod strips;
mod suggestion;

pub use suggestion::{Suggestion, suggest};

/// Components stand on this grid (A170).
const GRID: i64 = 100_000;
