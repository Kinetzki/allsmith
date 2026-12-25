//! What the web view is told without asking.

use std::sync::Arc;

use allsmith_routing_jobs::RoutingReport;
use allsmith_session::SessionEvent;
use tauri::{AppHandle, Emitter, Runtime};

pub const SESSION: &str = "session";
pub const ROUTING: &str = "routing";
pub const CLOSE_REQUESTED: &str = "close-requested";
/// The user has answered the app's own question and stays.
pub const CLOSE_CANCELLED: &str = "close-cancelled";

pub enum Event<'a> {
    Session(&'a SessionEvent),
    /// After each round of the router, and at the end of its job.
    Routing(&'a RoutingReport),
}

/// Receives events on the thread that caused them, so it must return quickly.
pub type Events = Arc<dyn Fn(Event<'_>) + Send + Sync>;

pub fn to_web_view<R: Runtime>(app: AppHandle<R>) -> Events {
    Arc::new(move |event| {
        let told = match event {
            Event::Session(event) => app.emit(SESSION, event),
            Event::Routing(report) => app.emit(ROUTING, report),
        };
        if let Err(cause) = told {
            tracing::error!(%cause, "an event did not reach the window");
        }
    })
}
