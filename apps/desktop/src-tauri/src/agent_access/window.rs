//! Carries what agents ask of the window there, and its answers back.

use std::{
    collections::BTreeMap,
    sync::{
        Mutex, MutexGuard, PoisonError,
        mpsc::{self, Sender},
    },
    time::Duration,
};

use allsmith_agent_tools::{ToShow, Window, WindowError, WindowState};
use serde::{Deserialize, Serialize};
use ts_rs::TS;

use crate::events::{Event, Events};

/// Gives a PNG in base64, or gives up after this time.
pub type TakePicture = Box<dyn Fn(Duration) -> Result<String, WindowError> + Send + Sync>;

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct AgentQuestion {
    /// Of the answer, too.
    #[ts(type = "number")]
    pub number: u64,
    pub question: WindowQuestion,
}

#[derive(Debug, Clone, PartialEq, Serialize, TS)]
#[serde(tag = "type", rename_all = "snake_case")]
#[ts(export, export_to = "desktop/")]
pub enum WindowQuestion {
    State,
    Show { wanted: ToShow },
}

#[derive(Debug, Clone, PartialEq, Deserialize, TS)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
#[ts(export, export_to = "desktop/")]
pub enum WindowAnswer {
    State {
        state: WindowState,
    },
    Shown,
    /// Nothing was shown, because the user is in the middle of something.
    Busy {
        with: String,
    },
    /// There is no such document any more.
    Gone,
}

pub struct AppWindow {
    events: Events,
    take_picture: TakePicture,
    patience: Duration,
    asked: Mutex<Asked>,
}

#[derive(Default)]
struct Asked {
    latest: u64,
    waiting: BTreeMap<u64, Sender<WindowAnswer>>,
}

impl AppWindow {
    /// A window that says nothing for as long as `patience` is given up.
    pub fn new(events: Events, take_picture: TakePicture, patience: Duration) -> Self {
        Self { events, take_picture, patience, asked: Mutex::default() }
    }

    /// Changes nothing when nobody waits for it, such as one that comes too late.
    pub fn answer(&self, number: u64, answer: WindowAnswer) {
        let waiting = self.asked().waiting.remove(&number);
        if waiting.is_none_or(|waiting| waiting.send(answer).is_err()) {
            tracing::warn!(number, "nobody waits for this answer of the window");
        }
    }

    fn ask(&self, question: WindowQuestion) -> Result<WindowAnswer, WindowError> {
        let (sender, answer) = mpsc::channel();
        let number = {
            let mut asked = self.asked();
            asked.latest += 1;
            let number = asked.latest;
            asked.waiting.insert(number, sender);
            number
        };
        (self.events)(Event::AgentAsks(&AgentQuestion { number, question }));
        answer.recv_timeout(self.patience).map_err(|_| {
            self.asked().waiting.remove(&number);
            tracing::warn!(number, "the window did not answer an agent");
            WindowError::Silent
        })
    }

    fn refuse_open_settings(&self) -> Result<(), WindowError> {
        if self.state()?.settings_open { Err(WindowError::SettingsOpen) } else { Ok(()) }
    }

    fn asked(&self) -> MutexGuard<'_, Asked> {
        self.asked.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

impl Window for AppWindow {
    fn state(&self) -> Result<WindowState, WindowError> {
        match self.ask(WindowQuestion::State)? {
            WindowAnswer::State { state } => Ok(state),
            other => Err(beside_the_point(&other)),
        }
    }

    fn show(&self, wanted: ToShow) -> Result<(), WindowError> {
        match self.ask(WindowQuestion::Show { wanted })? {
            WindowAnswer::Shown => Ok(()),
            WindowAnswer::Busy { with } => Err(WindowError::Busy(with)),
            WindowAnswer::Gone => Err(WindowError::Gone),
            other @ WindowAnswer::State { .. } => Err(beside_the_point(&other)),
        }
    }

    fn picture(&self) -> Result<String, WindowError> {
        self.refuse_open_settings()?;
        let picture = (self.take_picture)(self.patience)?;
        // The user can have opened them meanwhile, and they show the key.
        self.refuse_open_settings()?;
        Ok(picture)
    }
}

fn beside_the_point(answer: &WindowAnswer) -> WindowError {
    tracing::error!(?answer, "the window answered another question");
    WindowError::Silent
}
