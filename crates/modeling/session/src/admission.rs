//! Who may still change the project while it is being closed or agents are being locked out.

use crate::{Actor, ErrorCode, SessionError};

/// Locked while a change becomes durable and current. A change that is still being built when
/// its admission ends is therefore either completely in or refused.
#[derive(Debug, Default)]
pub(crate) struct Admission {
    pub is_closed: bool,
    pub keeps_agents_out: bool,
}

impl Admission {
    pub fn check(&self, actor: Actor) -> Result<(), SessionError> {
        if self.is_closed {
            return Err(SessionError::new(ErrorCode::Cancelled, "the project was closed"));
        }
        if self.keeps_agents_out && actor == Actor::Agent {
            return Err(SessionError::new(ErrorCode::Cancelled, "agent access was switched off"));
        }
        Ok(())
    }
}
