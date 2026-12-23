#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use allsmith_desktop_lib::{app, production};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let app = app::build(tauri::Builder::default(), tauri::generate_context!(), production::desktop)?;
    app.run(|app, event| app::on_run_event(app, &event));
    Ok(())
}
