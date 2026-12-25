//! Closing the window without losing work.

use std::{
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering::SeqCst},
    },
    thread,
    time::Duration,
};

use allsmith_session::SessionError;
use tauri::{AppHandle, CloseRequestApi, Emitter, Manager, Runtime, State};

use crate::{background, events, state::Desktop};

pub const MAIN: &str = "main";

/// A web view that has not shown its question by then has crashed or hangs.
const PATIENCE: Duration = Duration::from_secs(3);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Save,
    Discard,
    Cancel,
}

/// Asks the user about unsaved work. Receives why the previous answer could not be carried out.
pub type Ask<R> = Box<dyn Fn(&AppHandle<R>, Option<&str>) -> Answer + Send + Sync>;

/// Asks about unsaved work in place of a web view that does not.
pub struct StandIn<R: Runtime> {
    ask: Ask<R>,
    /// How often the web view has shown its question.
    shown: AtomicU64,
    is_waiting: AtomicBool,
}

impl<R: Runtime> StandIn<R> {
    pub fn new(ask: Ask<R>) -> Self {
        Self { ask, shown: AtomicU64::new(0), is_waiting: AtomicBool::new(false) }
    }

    fn stand_by(app: &AppHandle<R>) {
        let stand_in = app.state::<Self>();
        let shown = stand_in.shown.load(SeqCst);
        if stand_in.is_waiting.swap(true, SeqCst) {
            return;
        }
        let app = app.clone();
        thread::spawn(move || {
            let stand_in = app.state::<Self>();
            thread::sleep(PATIENCE);
            if stand_in.shown.load(SeqCst) == shown {
                tracing::warn!("the web view did not ask about unsaved work, so the app does");
                stand_in.settle(&app);
            }
            stand_in.is_waiting.store(false, SeqCst);
        });
    }

    /// Closes the window once nothing is left to lose, unless the user wants to stay.
    fn settle(&self, app: &AppHandle<R>) {
        let desktop = app.state::<Arc<Desktop>>();
        let mut refusal: Option<String> = None;
        while desktop.projects.is_dirty() {
            let outcome = match (self.ask)(app, refusal.as_deref()) {
                Answer::Save => desktop.projects.opened().and_then(|project| project.save_all()),
                Answer::Discard => desktop.projects.close(true),
                Answer::Cancel => {
                    // A web view that responds again would otherwise still ask the same.
                    if let Err(cause) = app.emit(events::CLOSE_CANCELLED, ()) {
                        tracing::error!(%cause, "the window was not told that the user stays");
                    }
                    return;
                }
            };
            refusal = outcome.err().map(|cause| cause.message);
        }
        if let Some(Err(cause)) = app.get_webview_window(MAIN).map(|window| window.close()) {
            tracing::error!(%cause, "the window could not be closed");
        }
    }
}

/// With unsaved work the window stays open and the web view asks what to do.
pub fn on_close_requested<R: Runtime>(app: &AppHandle<R>, api: &CloseRequestApi) {
    if app.state::<Arc<Desktop>>().projects.is_dirty() {
        api.prevent_close();
        StandIn::stand_by(app);
        if let Err(cause) = app.emit(events::CLOSE_REQUESTED, ()) {
            tracing::error!(%cause, "the window could not ask about unsaved work");
        }
    }
}

/// Tells the app that the question about unsaved work is on the screen.
#[tauri::command]
pub fn window_is_asking<R: Runtime>(app: AppHandle<R>) {
    app.state::<StandIn<R>>().shown.fetch_add(1, SeqCst);
}

/// Closes the project and then the window. The user has already answered for unsaved work.
#[tauri::command]
pub async fn window_close<R: Runtime>(
    app: AppHandle<R>,
    desktop: State<'_, Arc<Desktop>>,
    discard: bool,
) -> Result<(), SessionError> {
    let desktop = Arc::clone(&desktop);
    background::run(move || desktop.projects.close(discard)).await?;
    app.exit(0);
    Ok(())
}
