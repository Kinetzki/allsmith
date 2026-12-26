//! A picture of the window, which the web view takes of its own content only.

// WebView2 is reached through its C interface.
#![allow(unsafe_code)]

use std::sync::mpsc::{self, Sender};

use allsmith_agent_tools::WindowError;
use serde::Deserialize;
use tauri::{AppHandle, Manager, Runtime, webview::PlatformWebview};
use webview2_com::{CallDevToolsProtocolMethodCompletedHandler, CoTaskMemPWSTR};

use super::TakePicture;
use crate::window::MAIN;

/// What `Page.captureScreenshot` gives.
#[derive(Deserialize)]
struct Screenshot {
    data: String,
}

type Reply = Result<String, String>;

pub fn of_window<R: Runtime>(app: AppHandle<R>) -> TakePicture {
    Box::new(move |patience| {
        let no_picture = |cause: String| WindowError::NoPicture(cause);
        let window = app.get_webview_window(MAIN).ok_or_else(|| no_picture("there is no window".to_owned()))?;
        // The web view draws nothing then, and would let the call wait.
        if window.is_minimized().map_err(|cause| no_picture(cause.to_string()))? {
            return Err(WindowError::Minimized);
        }
        let (sender, reply) = mpsc::channel();
        window.with_webview(move |view| request(&view, sender)).map_err(|cause| no_picture(cause.to_string()))?;
        let reply = reply.recv_timeout(patience).map_err(|_| WindowError::Silent)?.map_err(no_picture)?;
        let Screenshot { data } = serde_json::from_str(&reply).map_err(|cause| no_picture(cause.to_string()))?;
        Ok(data)
    })
}

/// Runs on the thread of the window, and so does what it is given to run when the picture is there.
fn request(view: &PlatformWebview, sender: Sender<Reply>) {
    let refused = sender.clone();
    let taken = CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |outcome, reply| {
        // Whoever asked may have given up.
        let _ = sender.send(outcome.map(|()| reply).map_err(|cause| cause.to_string()));
        Ok(())
    }));
    let (method, how) = (CoTaskMemPWSTR::from("Page.captureScreenshot"), CoTaskMemPWSTR::from("{}"));
    // SAFETY: Both texts live until the call returns, and this is the thread that the web view belongs to.
    let asked = unsafe {
        view.controller().CoreWebView2().and_then(|web_view| {
            web_view.CallDevToolsProtocolMethod(*method.as_ref().as_pcwstr(), *how.as_ref().as_pcwstr(), &taken)
        })
    };
    if let Err(cause) = asked {
        let _ = refused.send(Err(cause.to_string()));
    }
}
