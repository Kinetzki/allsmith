//! What the window shows while a track is drawn.

use std::sync::Arc;

use allsmith_doc_model::BoardId;
use allsmith_electronics_model::{CopperLayer, NetName, Point, Track, Via};
use allsmith_track_tool::{End, LaidTrack, TrackRequest, lay};
use serde::Serialize;
use serde_json::json;
use ts_rs::TS;

use crate::{ErrorCode, Problem, Session, SessionError};

/// What a click would lay.
#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TrackPreview {
    /// To be sent back as it is with every request that goes on with this track.
    pub start: TrackEnd,
    pub end: TrackEnd,
    /// Another one than asked for when the track begins at something on that layer.
    pub layer: CopperLayer,
    pub net: Option<NetName>,
    /// None as long as the track has no start.
    pub tracks: Vec<Arc<Track>>,
    pub via: Option<Arc<Via>>,
    /// With any of them, laying these pieces is refused (D43). The first item of each is one of the pieces.
    pub problems: Vec<Problem>,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export)]
pub struct TrackEnd {
    pub at: Point,
    /// The pad, via or track that lies there, by the name that scenes give it.
    pub item: Option<String>,
}

impl From<End> for TrackEnd {
    fn from(End { at, item }: End) -> Self {
        Self { at, item: item.map(|item| item.to_string()) }
    }
}

impl From<LaidTrack> for TrackPreview {
    fn from(LaidTrack { start, end, layer, net, tracks, via, problems }: LaidTrack) -> Self {
        let problems = problems.iter().map(Problem::from).collect();
        Self { start: start.into(), end: end.into(), layer, net, tracks, via, problems }
    }
}

impl Session {
    /// Changes nothing. To lay it, the pieces are added to the board as they are.
    pub fn preview_track(&self, board: BoardId, request: &TrackRequest) -> Result<TrackPreview, SessionError> {
        let current = self.current.read();
        let version = current.model.board_version(board)?;
        let state = version.state();
        let mut layers = [Some(request.layer), request.next_layer].into_iter().flatten();
        if let Some(missing) = layers.find(|layer| !layer.is_on(state.board.copper_layers)) {
            let message = format!("this board has no layer {missing}");
            return Err(SessionError::new(ErrorCode::InvalidArgs, message).with_details(json!({ "field": "layer" })));
        }
        Ok(lay(state, &version.copper(), request).into())
    }
}
