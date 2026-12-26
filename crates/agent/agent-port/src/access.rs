//! Who may come in. This is decided from the head of a request alone, before its body is read.

use hyper::{
    HeaderMap, StatusCode,
    header::{AUTHORIZATION, HOST, HeaderName, HeaderValue, ORIGIN},
    http::request::Parts,
};

use crate::Key;

pub const PATH: &str = "/mcp";

pub struct Access {
    hosts: [String; 2],
    key: Key,
}

/// Why a request does not reach the server behind the port.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Refusal {
    WebPage,
    OtherHost,
    OtherPath,
    WrongKey,
    TooLarge,
    TooSlow,
    CutOff,
}

impl Refusal {
    pub fn status(self) -> StatusCode {
        match self {
            Self::WebPage | Self::OtherHost => StatusCode::FORBIDDEN,
            Self::OtherPath => StatusCode::NOT_FOUND,
            Self::WrongKey => StatusCode::UNAUTHORIZED,
            Self::TooLarge => StatusCode::PAYLOAD_TOO_LARGE,
            Self::TooSlow => StatusCode::REQUEST_TIMEOUT,
            Self::CutOff => StatusCode::BAD_REQUEST,
        }
    }

    /// For whoever reads what their program was told.
    pub fn message(self) -> &'static str {
        match self {
            Self::WebPage => "Web pages are not let in.",
            Self::OtherHost => "Use the address exactly as allsmith shows it in its settings.",
            Self::OtherPath => "There is nothing here. The address ends in /mcp.",
            Self::WrongKey => "The key is missing or wrong. allsmith shows the right one in its settings.",
            Self::TooLarge => "The request is too large.",
            Self::TooSlow => "The request did not arrive in time.",
            Self::CutOff => "The request ended too early.",
        }
    }
}

impl Access {
    pub fn new(number: u16, key: Key) -> Self {
        Self { hosts: ["127.0.0.1", "localhost"].map(|host| format!("{host}:{number}")), key }
    }

    pub fn check(&self, head: &Parts) -> Result<(), Refusal> {
        // A browser names the page that asks, and none is meant to. That also stops a page that has found out the key.
        if head.headers.contains_key(ORIGIN) {
            return Err(Refusal::WebPage);
        }
        // A page can give its own name the address of this computer. The name it was asked for gives that away.
        let host = only(&head.headers, HOST).and_then(|host| host.to_str().ok());
        if !host.is_some_and(|host| self.hosts.iter().any(|own| own.eq_ignore_ascii_case(host))) {
            return Err(Refusal::OtherHost);
        }
        if head.uri.path() != PATH {
            return Err(Refusal::OtherPath);
        }
        let given = only(&head.headers, AUTHORIZATION).and_then(bearer);
        if !given.is_some_and(|given| self.key.is(given)) {
            return Err(Refusal::WrongKey);
        }
        Ok(())
    }
}

/// The value of a header that stands there once. Of two, each reader could take another one.
fn only(headers: &HeaderMap, name: HeaderName) -> Option<&HeaderValue> {
    let mut values = headers.get_all(name).iter();
    match (values.next(), values.next()) {
        (Some(only), None) => Some(only),
        _ => None,
    }
}

fn bearer(value: &HeaderValue) -> Option<&[u8]> {
    let (scheme, rest) = value.as_bytes().split_at_checked("Bearer".len())?;
    let is_bearer = scheme.eq_ignore_ascii_case(b"Bearer") && rest.starts_with(b" ");
    is_bearer.then(|| rest.trim_ascii_start())
}
