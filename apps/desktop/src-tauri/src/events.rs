//! What the web view is told without asking.

use std::sync::Arc;

use allsmith_session::{Session, SessionEvent};
use tauri::{AppHandle, Emitter, Runtime};

pub const SESSION: &str = "session";
pub const CLOSE_REQUESTED: &str = "close-requested";
/// The user has answered the app's own question and stays.
pub const CLOSE_CANCELLED: &str = "close-cancelled";

/// Receives session events on the thread that made the change, so it must return quickly.
pub type SessionEvents = Arc<dyn Fn(&SessionEvent) + Send + Sync>;

pub fn to_web_view<R: Runtime>(app: AppHandle<R>) -> SessionEvents {
    Arc::new(move |event| {
        if let Err(cause) = app.emit(SESSION, event) {
            tracing::error!(%cause, "a session event did not reach the window");
        }
    })
}

pub fn forward(session: &Session, events: SessionEvents) {
    session.subscribe(Box::new(move |event| events(event)));
}
