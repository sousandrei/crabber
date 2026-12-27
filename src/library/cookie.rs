use axum::http::{HeaderMap, HeaderValue, header};
use connectrpc::{RequestContext, Response};

pub(super) const LIFETIME: i64 = 30 * 86400;
const NAME: &str = "crabber_session";

// Require a non-simple request header for cookie auth, including login.
// Plain form posts and cross-origin embeds cannot opt in.
pub(super) fn mode(headers: &HeaderMap) -> Option<bool> {
    match headers.get("x-crabber-session")?.to_str().ok()? {
        "secure" => Some(true),
        "cookie" => Some(false),
        _ => None,
    }
}

pub(super) fn read(headers: &HeaderMap) -> Option<&str> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|line| line.split(';'))
        .filter_map(|pair| pair.trim().split_once('='))
        .find_map(|(name, value)| (name == NAME).then_some(value))
}

pub(super) fn value(token: &str, secure: bool) -> HeaderValue {
    let age = if token.is_empty() { 0 } else { LIFETIME };
    let tls = if secure { "; Secure" } else { "" };
    let mut header = HeaderValue::from_str(&format!(
        "{NAME}={token}; Max-Age={age}; Path=/; HttpOnly; SameSite=Lax{tls}"
    ))
    .expect("generated session is hexadecimal");
    header.set_sensitive(true);
    header
}

pub(crate) fn reply<T>(
    ctx: &RequestContext,
    token: String,
    body: impl FnOnce(String) -> T,
) -> Response<T> {
    if let Some(secure) = mode(ctx.headers()) {
        Response::new(body(String::new()))
            .with_header(header::SET_COOKIE, value(&token, secure))
            .with_header(header::CACHE_CONTROL, "no-store")
    } else {
        Response::new(body(token)).with_header(header::CACHE_CONTROL, "no-store")
    }
}
