//! Laid-out sheets for the drawing editor.

use std::sync::Arc;

use allsmith_doc_model::DrawingId;
use allsmith_session::SessionError;
use allsmith_sheet_model::RenderedSheet;
use serde::Serialize;
use tauri::State;
use ts_rs::TS;

use crate::{background, state::Desktop};

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct DrawingSheet {
    #[ts(type = "number")]
    pub revision: u64,
    pub sheet: RenderedSheet,
}

#[tauri::command]
pub async fn drawing_render(
    desktop: State<'_, Arc<Desktop>>,
    drawing: DrawingId,
) -> Result<DrawingSheet, SessionError> {
    let session = desktop.projects.session()?;
    background::run(move || {
        let view = session.view();
        Ok(DrawingSheet { revision: view.revision(), sheet: view.render_drawing(drawing)? })
    })
    .await
}
