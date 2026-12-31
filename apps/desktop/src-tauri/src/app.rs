//! Builds the Tauri application around a `Desktop`.

use std::{error::Error, sync::Arc};

use tauri::{App, AppHandle, Builder, Context, Manager, RunEvent, Runtime, WindowEvent};

use crate::{
    agent_access, changes, dialogs, drawings, dxf, events, exchange, flat_scenes, library, meshes, project, queries,
    routing, settings, simulation, snapshots,
    state::Desktop,
    tools,
    window::{self, StandIn},
};

/// `desktop` receives the app and the event sink that reaches the web view.
pub fn build<R: Runtime>(
    builder: Builder<R>,
    context: Context<R>,
    desktop: impl FnOnce(&App<R>, events::Events) -> Result<Arc<Desktop>, Box<dyn Error>>,
) -> Result<App<R>, Box<dyn Error>> {
    let app = builder
        .plugin(tauri_plugin_dialog::init())
        .invoke_handler(tauri::generate_handler![
            agent_access::commands::agent_answer,
            agent_access::commands::agent_renew_key,
            agent_access::commands::agent_set_enabled,
            agent_access::commands::agent_set_port_enabled,
            agent_access::commands::agent_set_port_number,
            agent_access::commands::agent_status,
            changes::change_accept_problem,
            changes::change_apply,
            changes::change_arrange,
            changes::change_cancel_transaction,
            changes::change_draft,
            changes::change_move,
            changes::change_preview,
            changes::change_redo,
            changes::change_take_back_accepted,
            changes::change_undo,
            drawings::drawing_render,
            dxf::dxf_insert,
            dxf::dxf_pick,
            dxf::dxf_read,
            exchange::exchange_add_shape,
            exchange::exchange_turn_shape,
            exchange::exchange_use_similar,
            exchange::exchange_export,
            exchange::exchange_export_all,
            exchange::exchange_export_cutting,
            exchange::exchange_export_printing,
            exchange::exchange_import_step,
            exchange::exchange_open_kicad,
            exchange::exchange_import_parts,
            flat_scenes::flat_scene_changes,
            library::library_add,
            library::library_item,
            library::library_own,
            library::library_part_scene,
            library::library_scene,
            library::library_search,
            library::library_shape,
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
            queries::query_board_figures,
            queries::query_cable,
            queries::query_case,
            queries::query_channels,
            queries::query_boxed_components,
            queries::query_similar_height,
            queries::query_similar_shapes,
            queries::query_interference,
            queries::query_jlcpcb_kinds,
            queries::query_lifted,
            queries::query_measure,
            queries::query_weight,
            queries::query_nets,
            queries::query_plugs,
            queries::query_problem_counts,
            queries::query_problems,
            queries::query_renumbered,
            queries::query_topology,
            queries::query_track,
            routing::routing_report,
            routing::routing_start,
            routing::routing_stop,
            settings::commands::settings_choose_folder,
            settings::commands::settings_forget_project,
            settings::commands::settings_get,
            settings::commands::settings_set_theme,
            settings::commands::settings_usual_folder,
            simulation::simulation_curves,
            simulation::simulation_data_sheets,
            simulation::simulation_export,
            simulation::simulation_give_model,
            simulation::simulation_open_models,
            simulation::simulation_parts,
            simulation::simulation_results,
            simulation::simulation_start,
            simulation::simulation_stop,
            snapshots::query_snapshot,
            tools::tool_add_standard_part,
            tools::tool_exchange_part,
            tools::tool_make_case,
            tools::tool_preview_in_sketch,
            tools::tool_repeat_instance,
            tools::tool_take_edges,
            tools::tool_use_in_sketch,
            tools::tool_use_on_board,
            window::window_close,
            window::window_is_asking,
        ])
        .build(context)?;
    let desktop = desktop(&app, events::to_web_view(app.handle().clone()))?;
    // Programs may come in over the port before a project is open.
    desktop.apply_agent_setting();
    app.manage(desktop);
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
