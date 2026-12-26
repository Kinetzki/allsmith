use std::{fs, io, path::PathBuf};

use allsmith_agent_port::Key;

use crate::config_file;

/// Keeps the key of the port. It has a file of its own, so that nobody gives it away together with the settings.
pub struct KeyFile(PathBuf);

impl KeyFile {
    pub fn new(path: PathBuf) -> Self {
        Self(path)
    }

    /// The key that was made before. A new one where there is none yet, or only something that is no key.
    pub fn read_or_make(&self) -> io::Result<Key> {
        match fs::read(&self.0) {
            Ok(bytes) => {
                if let Some(key) = str::from_utf8(&bytes).ok().and_then(|text| Key::parse(text.trim_ascii())) {
                    return Ok(key);
                }
                tracing::warn!("the key for agents is damaged, so there is a new one");
            }
            Err(cause) if cause.kind() == io::ErrorKind::NotFound => {}
            Err(cause) => return Err(cause),
        }
        self.replace()
    }

    /// The old key still counts when the new one cannot be written down.
    pub fn replace(&self) -> io::Result<Key> {
        let key = Key::random()?;
        config_file::replace(&self.0, key.as_str().as_bytes())?;
        Ok(key)
    }
}
