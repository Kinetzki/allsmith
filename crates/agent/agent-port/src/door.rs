//! What happens to one request: it is checked, read in full and handed to the server behind the port.

use std::{convert::Infallible, sync::Arc};

use http_body_util::{BodyExt, Full, LengthLimitError, Limited, combinators::BoxBody};
use hyper::{
    Request, Response, StatusCode,
    body::{Body, Bytes, Incoming},
    header::{AUTHORIZATION, CONTENT_TYPE, HeaderValue, WWW_AUTHENTICATE},
};
use rmcp::{
    ServerHandler,
    transport::streamable_http_server::{
        StreamableHttpServerConfig, StreamableHttpService, session::never::NeverSessionManager,
    },
};
use tokio::time::timeout;

use crate::{
    Key, Limits,
    access::{Access, Refusal},
};

pub struct Door<S> {
    access: Access,
    limits: Limits,
    server: StreamableHttpService<S, NeverSessionManager>,
}

impl<S: ServerHandler + Clone> Door<S> {
    pub fn new(number: u16, key: Key, limits: Limits, server: S) -> Self {
        let config = StreamableHttpServerConfig::default()
            .with_legacy_session_mode(false)
            .with_json_response(true)
            .with_max_request_body_bytes(limits.request_bytes);
        let sessions = Arc::new(NeverSessionManager::default());
        let server = StreamableHttpService::new(move || Ok(server.clone()), sessions, config);
        Self { access: Access::new(number, key), limits, server }
    }

    pub async fn answer(&self, request: Request<Incoming>) -> Response<BoxBody<Bytes, Infallible>> {
        let (mut head, body) = request.into_parts();
        if let Err(refusal) = self.access.check(&head) {
            return refused(refusal);
        }
        // The server behind the port has no use for the key, so it does not get to see it.
        head.headers.remove(AUTHORIZATION);
        match self.read(body).await {
            Ok(body) => self.server.handle(Request::from_parts(head, Full::new(body))).await,
            Err(refusal) => refused(refusal),
        }
    }

    async fn read(&self, body: Incoming) -> Result<Bytes, Refusal> {
        let Limits { silence, request_bytes, .. } = self.limits;
        // Said in advance, a client can still be told. One that is in the middle of sending may not listen any more.
        if body.size_hint().lower() > request_bytes as u64 {
            return Err(Refusal::TooLarge);
        }
        match timeout(silence, Limited::new(body, request_bytes).collect()).await {
            Ok(Ok(whole)) => Ok(whole.to_bytes()),
            Ok(Err(error)) if error.is::<LengthLimitError>() => Err(Refusal::TooLarge),
            Ok(Err(error)) => {
                tracing::debug!(%error, "a request could not be read");
                Err(Refusal::CutOff)
            }
            Err(_) => Err(Refusal::TooSlow),
        }
    }
}

fn refused(refusal: Refusal) -> Response<BoxBody<Bytes, Infallible>> {
    tracing::debug!(?refusal, "a request was refused");
    let mut response = Response::new(Full::from(refusal.message()).boxed());
    *response.status_mut() = refusal.status();
    let headers = response.headers_mut();
    headers.insert(CONTENT_TYPE, HeaderValue::from_static("text/plain; charset=utf-8"));
    if refusal.status() == StatusCode::UNAUTHORIZED {
        headers.insert(WWW_AUTHENTICATE, HeaderValue::from_static("Bearer"));
    }
    response
}
