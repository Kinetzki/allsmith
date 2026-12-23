//! Builds the Tauri application around a `Desktop`.

use std::{error::Error, sync::Arc};

use tauri::{App, AppHandle, Builder, Context, Manager, RunEvent, Runtime, WindowEvent};

use crate::{
    agent_access, changes, dialogs, drawings, events, exchange, meshes, project, queries, settings,
    state::Desktop,
    window::{self, StandIn},
};

/// `desktop` receives the app and the event sink that reaches the web view.
pub fn build<R: Runtime>(
    builder: Builder<R>,
    context: Context<R>,
    desktop: impl FnOnce(&App<R>, events::SessionEvents) -> Result<Desktop, Box<dyn Error>>,
) -> Result<App<R>, Box<dyn Error>> {
    let app = builder
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            agent_access::commands::agent_set_enabled,
            agent_access::commands::agent_status,
            changes::change_apply,
            changes::change_cancel_transaction,
            changes::change_preview,
            changes::change_redo,
            changes::change_undo,
            drawings::drawing_render,
            exchange::exchange_export,
            exchange::exchange_import_step,
            meshes::scene_changes,
            project::commands::project_close,
            project::commands::project_create,
            project::commands::project_current,
            project::commands::project_open_folder,
            project::commands::project_open_recent,
            project::commands::project_recover,
            project::commands::project_reload,
            project::commands::project_save,
            queries::query_bill_of_materials,
            queries::query_interference,
            queries::query_snapshot,
            queries::query_topology,
            settings::commands::settings_forget_project,
            settings::commands::settings_get,
            settings::commands::settings_set_theme,
            window::window_close,
            window::window_is_asking,
        ])
        .build(context)?;
    let desktop = desktop(&app, events::to_web_view(app.handle().clone()))?;
    app.manage(Arc::new(desktop));
    // Has no effect when a test brought its own, which opens no dialog.
    app.manage(StandIn::<R>::new(Box::new(dialogs::ask_about_unsaved_work)));
    Ok(app)
}

pub fn on_run_event<R: Runtime>(app: &AppHandle<R>, event: &RunEvent) {
    match event {
        RunEvent::WindowEvent { event: WindowEvent::CloseRequested { api, .. }, .. } => {
            window::on_close_requested(app, api);
        }
        // Releases the project folder.
        RunEvent::Exit => {
            if let Err(cause) = app.state::<Arc<Desktop>>().projects.close(false) {
                tracing::warn!(%cause, "the project was not closed cleanly, its journal keeps the unsaved work");
            }
        }
        _ => {}
    }
}
