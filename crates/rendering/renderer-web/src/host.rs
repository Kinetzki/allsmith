//! Keeps a canvas drawable: owns the screen and replaces it when the graphics device is lost.

use std::{
    cell::RefCell,
    future::poll_fn,
    pin::pin,
    rc::{Rc, Weak},
    task::Poll,
};

use allsmith_renderer::{Backend, Drawable, RenderError, Screen, Trouble};
use js_sys::{Function, Promise};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{AddEventListenerOptions, Event, HtmlCanvasElement, WebGl2RenderingContext, WebglLoseContext, console};

/// The time one frame may take at 60 frames per second.
const FRAME_BUDGET_MS: f64 = 1000.0 / 60.0;

/// How long the last picture may stand still before the user is told that the graphics device is gone.
const REPLACEMENT_LIMIT_MS: i32 = 5000;

pub struct Host<V: Drawable> {
    pub viewport: V,
    pub backend: Backend,
    canvas: HtmlCanvasElement,
    /// Absent while a lost device is being replaced.
    screen: Option<Screen<V>>,
    /// Why nothing more is drawn. Only a new host helps.
    failure: Option<RenderError>,
}

impl<V: Drawable + Default> Host<V> {
    /// Calls `redraw` when a frame is due that nobody asked for.
    pub async fn open(canvas: HtmlCanvasElement, redraw: Function) -> Result<Rc<RefCell<Self>>, RenderError> {
        let screen = Screen::open(&canvas).await?;
        console::info_1(&format!("allsmith: drawing with {}", screen.adapter()).into());
        let host = Rc::new(RefCell::new(Self {
            viewport: V::default(),
            backend: screen.backend(),
            canvas,
            screen: Some(screen),
            failure: None,
        }));
        spawn_local(keep_drawable(Rc::downgrade(&host), redraw));
        Ok(host)
    }

    /// Logs frames that miss the budget. Only the time until the graphics device has its orders
    /// is known here, not how long it works on them.
    pub fn draw(&mut self) -> Result<(), RenderError> {
        if self.failure.is_none()
            && let Some(screen) = &mut self.screen
        {
            let start = now();
            self.failure = screen.draw(&self.viewport).err();
            let spent = now() - start;
            if spent > FRAME_BUDGET_MS {
                console::debug_1(&format!("allsmith: preparing a frame took {spent:.1} ms").into());
            }
        }
        self.failure.clone().map_or(Ok(()), Err)
    }
}

impl<V: Drawable> Drop for Host<V> {
    fn drop(&mut self) {
        self.screen = None;
        // A canvas that is still in the page can have another view already: React opens each twice during development.
        if self.backend == Backend::WebGl2 && !self.canvas.is_connected() {
            give_context_back(&self.canvas);
        }
    }
}

/// By itself the browser does that only when it collects garbage. Until then the context counts among the 16 that a
/// page may have, and for one more the browser takes the oldest away, although somebody may be looking at it.
fn give_context_back(canvas: &HtmlCanvasElement) {
    let context = canvas.get_context("webgl2").ok().flatten().map(JsCast::unchecked_into::<WebGl2RenderingContext>);
    if let Some(Ok(Some(extension))) = context.map(|context| context.get_extension("WEBGL_lose_context")) {
        extension.unchecked_into::<WebglLoseContext>().lose_context();
    }
}

/// Replaces the screen after every loss, until the host is gone or nothing more can be drawn. Either way a
/// frame is due, which shows the picture again or reports the failure.
async fn keep_drawable<V: Drawable>(host: Weak<RefCell<Host<V>>>, redraw: Function) {
    while let Some(trouble) = watch(&host) {
        let outcome = match trouble.await {
            Trouble::Lost(reason) => replace_screen(&host, &reason).await,
            Trouble::Failed(error) => Err(error),
        };
        let Some(live) = host.upgrade() else { return };
        if let Err(error) = outcome {
            live.borrow_mut().failure.get_or_insert(error);
        }
        if let Err(error) = redraw.call0(&JsValue::UNDEFINED) {
            console::error_2(&"allsmith: no frame could be requested".into(), &error);
        }
    }
}

async fn replace_screen<V: Drawable>(host: &Weak<RefCell<Host<V>>>, reason: &str) -> Result<(), RenderError> {
    let Some((canvas, backend)) = host.upgrade().map(|host| {
        let mut host = host.borrow_mut();
        host.screen = None;
        (host.canvas.clone(), host.backend)
    }) else {
        return Ok(());
    };
    console::warn_1(&format!("allsmith: graphics device lost ({reason}), recreating it").into());
    let Some(screen) = reopen(&canvas, backend).await else {
        return Err(RenderError::Failed("the graphics device was lost and did not come back".to_owned()));
    };
    if let Some(host) = host.upgrade() {
        let mut host = host.borrow_mut();
        host.backend = screen.backend();
        host.screen = Some(screen);
    }
    Ok(())
}

/// Nothing when there is no device in time.
async fn reopen<V: Drawable>(canvas: &HtmlCanvasElement, backend: Backend) -> Option<Screen<V>> {
    let screen = within(REPLACEMENT_LIMIT_MS, async {
        if backend == Backend::WebGl2 {
            context_restored(canvas).await;
        }
        Screen::open(canvas).await
    });
    let log = |error: &RenderError| console::warn_1(&format!("allsmith: {error}").into());
    screen.await?.inspect_err(log).ok()
}

/// Nothing when the time is up first.
async fn within<T>(limit_ms: i32, work: impl Future<Output = T>) -> Option<T> {
    let mut work = pin!(work);
    let mut timer = pin!(JsFuture::from(Promise::new(&mut |resolve, _| call_after(limit_ms, &resolve))));
    poll_fn(|context| match work.as_mut().poll(context) {
        Poll::Ready(result) => Poll::Ready(Some(result)),
        Poll::Pending => timer.as_mut().poll(context).map(|_| None),
    })
    .await
}

fn call_after(delay_ms: i32, callback: &Function) {
    let timer = web_sys::window()
        .map(|window| window.set_timeout_with_callback_and_timeout_and_arguments_0(callback, delay_ms));
    if !matches!(timer, Some(Ok(_))) {
        console::error_1(&"allsmith: cannot start a timer".into());
    }
}

fn now() -> f64 {
    web_sys::window().and_then(|window| window.performance()).map_or(0.0, |clock| clock.now())
}

/// Nothing when the host is gone or has given up.
fn watch<V: Drawable>(host: &Weak<RefCell<Host<V>>>) -> Option<impl Future<Output = Trouble> + use<V>> {
    let host = host.upgrade()?;
    let host = host.borrow();
    let screen = host.screen.as_ref().filter(|_| host.failure.is_none())?;
    if screen.backend() == Backend::WebGl2 {
        report_context_loss(&host.canvas, screen.loss_reporter());
    }
    Some(screen.trouble())
}

/// A lost WebGL2 context comes back only if the loss event is cancelled while it is being handled.
fn report_context_loss(canvas: &HtmlCanvasElement, report: impl Fn(String) + 'static) {
    let on_lost = Closure::once_into_js(move |event: Event| {
        event.prevent_default();
        report("the WebGL2 context was lost".to_owned());
    });
    listen_once(canvas, "webglcontextlost", on_lost.unchecked_ref());
}

async fn context_restored(canvas: &HtmlCanvasElement) {
    let restored = Promise::new(&mut |resolve, _| listen_once(canvas, "webglcontextrestored", &resolve));
    // This promise is never rejected.
    let _ = JsFuture::from(restored).await;
}

fn listen_once(canvas: &HtmlCanvasElement, event: &str, listener: &Function) {
    let options = AddEventListenerOptions::new();
    options.set_once(true);
    if let Err(error) =
        canvas.add_event_listener_with_callback_and_add_event_listener_options(event, listener, &options)
    {
        console::error_2(&format!("allsmith: cannot listen for {event}").into(), &error);
    }
}
