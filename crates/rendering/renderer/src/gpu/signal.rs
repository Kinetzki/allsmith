use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    task::{Context, Poll, Waker},
};

/// Brings a message from a callback of the graphics device to whoever asks or waits for it.
#[derive(Default)]
pub(crate) struct Signal {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    message: Option<String>,
    waiting: Option<Waker>,
}

impl Signal {
    /// Keeps the message that is already there, because later ones are mostly its consequences.
    pub fn raise(&self, message: String) {
        let mut state = self.state();
        state.message.get_or_insert(message);
        if let Some(waker) = state.waiting.take() {
            drop(state);
            waker.wake();
        }
    }

    pub fn is_raised(&self) -> bool {
        self.state().message.is_some()
    }

    pub fn take(&self) -> Option<String> {
        self.state().message.take()
    }

    /// Ready with the message once there is one, and leaves it there.
    #[cfg_attr(not(target_arch = "wasm32"), expect(dead_code, reason = "only a canvas waits"))]
    pub fn poll_raised(&self, context: &Context) -> Poll<String> {
        let mut state = self.state();
        if let Some(message) = &state.message {
            return Poll::Ready(message.clone());
        }
        state.waiting = Some(context.waker().clone());
        Poll::Pending
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}
