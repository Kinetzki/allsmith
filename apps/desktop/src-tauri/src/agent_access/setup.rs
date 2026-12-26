//! What the user has to tell an agent program, ready to be copied.

use std::path::{Path, PathBuf};

use allsmith_agent_port::Key;
use serde::Serialize;
use ts_rs::TS;

/// What cmd, PowerShell or a POSIX shell still acts on between double quotes. PowerShell also
/// takes typographic quotes for the end of the string.
const ACTIVE_IN_QUOTES: [char; 8] = ['"', '$', '`', '%', '!', '\u{201c}', '\u{201d}', '\u{201e}'];

/// How a program reaches the port. Cannot be printed for a log, because it holds the key.
#[derive(Clone, PartialEq, Eq, Serialize, TS)]
#[ts(export, export_to = "desktop/")]
pub struct Connection {
    pub url: String,
    /// The value of the header `Authorization`.
    pub authorization: String,
    /// For the file `.mcp.json`, where Claude Code looks for servers.
    pub claude_code: String,
    /// For the file `config.toml` of Codex.
    pub codex: String,
}

impl Connection {
    /// Address and key hold nothing that would need escaping in JSON or TOML.
    pub fn new(url: &str, key: &Key) -> Self {
        let authorization = format!("Bearer {}", key.as_str());
        let claude_code = format!(
            r#"{{
  "mcpServers": {{
    "allsmith": {{
      "type": "http",
      "url": "{url}",
      "headers": {{ "Authorization": "{authorization}" }}
    }}
  }}
}}"#
        );
        let codex = format!(
            r#"[mcp_servers.allsmith]
url = "{url}"
http_headers = {{ Authorization = "{authorization}" }}"#
        );
        Self { url: url.to_owned(), authorization, claude_code, codex }
    }
}

pub fn command_for(folder: &Path) -> Option<String> {
    server_program().and_then(|server| setup_command(&server, folder))
}

fn server_program() -> Option<PathBuf> {
    match std::env::current_exe() {
        Ok(exe) => Some(exe.with_file_name(format!("cad-mcp{}", std::env::consts::EXE_SUFFIX))),
        Err(cause) => {
            tracing::error!(%cause, "the app cannot find its own folder");
            None
        }
    }
}

/// The user pastes this into a terminal, so nothing in it may mean more than a name there.
pub fn setup_command(server: &Path, folder: &Path) -> Option<String> {
    let [server, folder] = [server.to_str()?, folder.to_str()?];
    let is_plain = |path: &str| !path.contains(ACTIVE_IN_QUOTES) && !path.ends_with('\\');
    (is_plain(server) && is_plain(folder))
        .then(|| format!(r#"claude mcp add allsmith -- "{server}" --project "{folder}""#))
}
