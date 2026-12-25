//! The WASM build in a real browser.
#![cfg(windows)]

#[path = "../../../renderer/tests/renderer/support/boards.rs"]
#[allow(dead_code, reason = "shared with the native tests")]
mod boards;
mod canvas;
#[path = "../../../renderer/tests/renderer/support/components.rs"]
#[allow(dead_code, reason = "shared with the native tests")]
mod components;
mod flat_canvas;
mod flat_preview;
#[path = "../../../renderer/tests/renderer/support/shapes.rs"]
#[allow(dead_code, reason = "shared with the native tests")]
mod shapes;
mod support;
