//! The port to the window of the app, and what goes through it.

use allsmith_doc_model::{FeatureId, InstanceId, PageId, ShapeRef};
use allsmith_electronics_model::Layer;
use allsmith_session::ChangedItem;
use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use ts_rs::TS;

pub trait Window: Send + Sync {
    fn state(&self) -> Result<WindowState, WindowError>;
    /// Leaves everything as it is while the user is busy.
    fn show(&self, wanted: ToShow) -> Result<(), WindowError>;
    /// A PNG of what the window shows, in base64.
    fn picture(&self) -> Result<String, WindowError>;
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum WindowError {
    /// With what the user is in the middle of.
    #[error("the user is busy with {0}")]
    Busy(String),
    #[error("the window did not answer in time")]
    Silent,
    #[error("the window no longer has this document")]
    Gone,
    #[error("the settings are open")]
    SettingsOpen,
    #[error("the window is minimized")]
    Minimized,
    #[error("the window gave no picture: {0}")]
    NoPicture(String),
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct WindowState {
    /// The active one comes first.
    pub panes: Vec<ShownPane>,
    /// In the active pane.
    pub selected: Selected,
    pub busy_with: Option<String>,
    /// They show the key of the agents' port.
    pub settings_open: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct ShownPane {
    pub document: Option<ChangedItem>,
    /// Of a circuit in the active pane.
    pub page: Option<PageId>,
    /// Of a board.
    pub view: Option<BoardLook>,
}

/// How the window shows a board.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize, JsonSchema, TS)]
#[ts(export)]
pub enum BoardLook {
    #[default]
    #[serde(rename = "2d")]
    Flat,
    #[serde(rename = "3d")]
    InSpace,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct Selected {
    /// On a page, board or drawing, by the names that pictures use.
    pub items: Vec<String>,
    pub feature: Option<FeatureId>,
    pub shapes: Vec<SelectedShape>,
    pub component: Option<SelectedComponent>,
}

/// A face or edge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SelectedShape {
    /// In an assembly.
    pub instance: Option<InstanceId>,
    pub reference: ShapeRef,
}

/// Something on a board that stands in an assembly.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, TS)]
#[serde(deny_unknown_fields)]
#[ts(export)]
pub struct SelectedComponent {
    pub instance: InstanceId,
    pub item: String,
}

/// Whatever is missing stays as the user has it.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ToShow {
    /// The window may still have to hear of it.
    #[ts(type = "number")]
    pub revision: u64,
    pub document: ChangedItem,
    pub page: Option<PageId>,
    /// Of a board.
    pub view: Option<BoardLook>,
    pub feature: Option<FeatureId>,
    /// To be selected.
    pub items: Vec<String>,
    /// Comes to lie on top of all others.
    pub layer: Option<Layer>,
    pub place: Option<ShownPlace>,
}

/// In millimetres.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct ShownPlace {
    pub at: [f64; 2],
    pub radius: f64,
    /// Whether to come as near as the radius. Otherwise it is enough that all of the place can be seen.
    pub is_close: bool,
}
