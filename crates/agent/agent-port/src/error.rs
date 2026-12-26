use std::io::{self, ErrorKind};

use thiserror::Error;

#[derive(Debug, Error)]
pub enum PortError {
    #[error("another program uses port {0}")]
    Taken(u16),
    #[error("Windows does not give out port {0}")]
    Reserved(u16),
    #[error("the port could not be opened")]
    Io(#[from] io::Error),
}

impl PortError {
    pub(crate) fn on_opening(number: u16, error: io::Error) -> Self {
        match error.kind() {
            ErrorKind::AddrInUse => Self::Taken(number),
            ErrorKind::PermissionDenied => Self::Reserved(number),
            _ => Self::Io(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t_port_07_what_windows_says_is_told_apart() {
        const WSAEACCES: i32 = 10013;
        const WSAEADDRINUSE: i32 = 10048;
        let of = |code| PortError::on_opening(46464, io::Error::from_raw_os_error(code));
        assert!(matches!(of(WSAEADDRINUSE), PortError::Taken(46464)));
        assert!(matches!(of(WSAEACCES), PortError::Reserved(46464)));
        assert!(matches!(of(1), PortError::Io(_)));
    }
}
