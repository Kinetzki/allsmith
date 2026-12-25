//! Runs a case of one of the scripts in `tests/page` in Edge, which shares its engine with the web view of the app.

use std::{
    path::{Path, PathBuf},
    process::{Child, Command},
    sync::{Mutex, OnceLock, PoisonError},
    time::Duration,
};

use serde_json::Value;

use super::server::{PageServer, Scene};

const EDGE: &str = r"C:\Program Files (x86)\Microsoft\Edge\Application\msedge.exe";
const TIME_LIMIT: Duration = Duration::from_secs(120);

/// One browser at a time, so that measurements do not disturb each other.
static BROWSER: Mutex<()> = Mutex::new(());

/// Gives what `case` of `script` reports. Panics with the page's own error if it has one.
pub fn run_case(script: &str, case: &str, backend: &str, scenes: &[Scene]) -> Value {
    let _turn = BROWSER.lock().unwrap_or_else(PoisonError::into_inner);
    let server = PageServer::start(built_module().to_owned(), scenes).expect("the page server starts");
    let address = server.url().expect("the server has an address");
    let url = format!("{address}/?script={script}&case={case}&backend={backend}");
    let profile = tempfile::tempdir().expect("a temporary folder can be made");
    let browser = Browser::open(&url, profile.path());
    let result = server.wait_for_result(TIME_LIMIT).expect("the page reports a result");
    drop(browser);
    assert_eq!(result.get("error"), None, "the page failed");
    result
}

struct Browser(Child);

impl Browser {
    /// Opens no window unless ALLSMITH_BROWSER_WINDOW is set.
    fn open(url: &str, profile: &Path) -> Self {
        let mut command = Command::new(EDGE);
        if std::env::var_os("ALLSMITH_BROWSER_WINDOW").is_none() {
            command.arg("--headless=new");
        }
        command
            .arg(format!("--user-data-dir={}", profile.display()))
            .args(["--no-first-run", "--no-default-browser-check", "--disable-extensions", "--window-size=1640,1040"])
            .arg(format!("--app={url}"));
        Self(command.spawn().expect("Microsoft Edge is installed"))
    }
}

impl Drop for Browser {
    fn drop(&mut self) {
        // The process may have ended by itself, and there is nothing to do about a failure here.
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Builds the module once per test run, so the tests never judge an old one.
fn built_module() -> &'static Path {
    static MODULE: OnceLock<PathBuf> = OnceLock::new();
    MODULE.get_or_init(|| {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../..");
        let status = Command::new("powershell")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(root.join("scripts/build-renderer-web.ps1"))
            .status()
            .expect("PowerShell runs");
        assert!(status.success(), "scripts/build-renderer-web.ps1 failed");
        root.join("apps/desktop/src/generated/wasm")
    })
}
