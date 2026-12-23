//! What a page may ask for, checked against the app's real configuration.

use serde_json::json;

use crate::support::{Rig, refused};

#[test]
fn t_shell_01_pages_from_elsewhere_cannot_use_the_app() {
    let rig = Rig::new();
    for page in
        ["https://example.com", "http://tauri.localhost.example.com", "https://tauri.localhost", "file:///C:/a.html"]
    {
        for command in ["query_snapshot", "project_save", "agent_status"] {
            refused(command, rig.window.answer_from(page, command, json!({})));
        }
    }
}

#[test]
fn t_shell_01_the_page_gets_no_dialogs_files_or_windows_of_its_own() {
    let rig = Rig::new();
    let commands = [
        "plugin:dialog|open",
        "plugin:dialog|save",
        "plugin:fs|read_file",
        "plugin:shell|execute",
        "plugin:webview|create_webview_window",
        "plugin:window|close",
        "plugin:event|emit",
        "plugin:path|resolve_directory",
    ];
    for command in commands {
        let error = rig.window.refusal(command, json!({})).to_string();
        assert!(error.contains("not allowed") || error.contains("not found"), "{command}: {error}");
    }
}

#[test]
fn t_shell_01_the_page_runs_only_the_scripts_it_came_with() {
    let rig = Rig::closed(false);
    let policy = rig.window.app.config().app.security.csp.clone().unwrap().to_string();
    let rules: Vec<_> = policy.split(';').map(str::trim).filter(|rule| !rule.is_empty()).collect();
    assert!(rules.contains(&"default-src 'self'"), "{policy}");
    assert!(rules.contains(&"script-src 'self' 'wasm-unsafe-eval'"), "{policy}");
    assert!(!policy.contains("unsafe-inline") && !policy.contains("'unsafe-eval'"), "{policy}");
    assert!(!policy.contains("https:") && !policy.contains('*'), "{policy}");
}
