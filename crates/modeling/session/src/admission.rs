//! Who may still change the project while it is being closed or agents are being locked out.

use crate::{Actor, ErrorCode, SessionError, reservation::Reserved};

/// Locked while a change becomes durable and current. A change that is still being built when
/// its admission ends is therefore either completely in or refused.
#[derive(Debug, Default)]
pub(crate) struct Admission {
    pub is_closed: bool,
    pub keeps_agents_out: bool,
    /// For the router. There is one job at a time (A145).
    pub reserved: Option<Reserved>,
}

impl Admission {
    pub fn check(&self, actor: Actor) -> Result<(), SessionError> {
        self.check_open()?;
        if self.keeps_agents_out && actor == Actor::Agent {
            return Err(SessionError::new(ErrorCode::Cancelled, "agent access was switched off"));
        }
        Ok(())
    }

    pub fn check_open(&self) -> Result<(), SessionError> {
        if self.is_closed {
            return Err(SessionError::new(ErrorCode::Cancelled, "the project was closed"));
        }
        Ok(())
    }

    pub fn reserve(&mut self, wanted: Reserved) -> Result<(), SessionError> {
        if self.reserved.is_some() {
            return Err(SessionError::new(ErrorCode::RouterBusy, "the router is already working in this project"));
        }
        self.reserved = Some(wanted);
        Ok(())
    }
}
