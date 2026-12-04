//! Small HTTP/1.1 request parsing and response writing helpers.

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::Duration;

use anyhow::{bail, Context, Result};

mod body;
pub use body::read_body;
pub(crate) use body::read_body_within;

/// Request head limit for solo planners and the dashboard.
pub const MAX_HEAD_BYTES: usize = 16 * 1024;

/// Largest request body accepted by the server.
///
/// The only body the dashboard reads is a `/api/config` update — one key name
/// and one value — so the cap sits far below anything a browser would stream.
/// It bounds the declared `Content-Length` *and* the bytes [`read_body`]
/// actually consumes, so a length that understates what the client goes on to
/// send cannot make the server buffer more than this.
pub const MAX_BODY_BYTES: usize = 8 * 1024;

/// Header carrying the double-submit CSRF token on a mutating request.
pub const CSRF_HEADER: &str = "X-Loom-Csrf";

/// The parsed subset of an HTTP request head needed for routing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestHead {
    pub method: String,
    pub path: String,
    /// The raw request query, without the leading `?`.
    pub query: Option<String>,
    pub upgrade_websocket: bool,
    pub origin: Option<String>,
    pub host: Option<String>,
    /// The raw `Cookie` header, used only by the opt-in terminal lane.
    pub cookie: Option<String>,
    /// `Content-Type`, needed only by the config write route.
    pub content_type: Option<String>,
    /// `Content-Length`, unparsed: a malformed one is a client error the write
    /// route reports, not a parse failure for every request that carries one.
    pub content_length: Option<String>,
    /// The [`CSRF_HEADER`] value presented by a mutating request.
    pub csrf_token: Option<String>,
    /// Additional request headers with lowercase names, in wire order.
    pub headers: Vec<(String, String)>,
}

impl RequestHead {
    /// Look up an additional header only when the request supplied it once.
    pub fn header(&self, name: &str) -> Option<&str> {
        let mut matches = self
            .headers
            .iter()
            .filter(|(key, _)| key.eq_ignore_ascii_case(name));
        let (_, value) = matches.next()?;
        matches.next().is_none().then_some(value.as_str())
    }
}

/// Drop non-UTF-8 values. For repeated fields keep the name of each occurrence
/// so a router can reject duplicate identity headers even if one value is malformed.
fn additional_headers(headers: &[httparse::Header<'_>]) -> Vec<(String, String)> {
    let mut extra = Vec::new();
    for header in headers {
        let name = header.name.to_ascii_lowercase();
        if matches!(
            name.as_str(),
            "upgrade" | "origin" | "host" | "cookie" | "content-type" | "content-length"
        ) || name.eq_ignore_ascii_case(CSRF_HEADER)
        {
            continue;
        }
        match std::str::from_utf8(header.value) {
            Ok(value) => extra.push((name, value.to_owned())),
            Err(_)
                if headers
                    .iter()
                    .filter(|h| h.name.eq_ignore_ascii_case(&name))
                    .count()
                    > 1 =>
            {
                extra.push((name, String::new()));
            }
            Err(_) => {}
        }
    }
    extra
}

/// Read one header's value as UTF-8, if the request carries it.
///
/// A second copy of the header is an error rather than a first-one-wins pick.
/// Every header read through here gates access or frames the body, and RFC 9112
/// section 3.2 forbids a duplicate `Host` outright; taking the first value
/// would let a request that pairs a loopback `Host` with an attacker's own pass
/// the rebinding gate on the strength of a header the far end may never have
/// intended to send, and a request carrying two `Content-Length` values would
/// get its body framed by whichever this server picked rather than by
/// agreement.
fn header_value(request: &httparse::Request<'_, '_>, name: &str) -> Result<Option<String>> {
    let mut matching = request
        .headers
        .iter()
        .filter(|header| header.name.eq_ignore_ascii_case(name));
    let Some(header) = matching.next() else {
        return Ok(None);
    };
    if matching.next().is_some() {
        bail!("request carries more than one {name} header");
    }
    std::str::from_utf8(header.value)
        .with_context(|| format!("{name} header is not UTF-8"))
        .map(|value| Some(value.to_owned()))
}

/// Parse a complete request head, or return `None` while it remains partial.
pub fn parse_head(buf: &[u8]) -> Result<Option<RequestHead>> {
    Ok(parse_head_with_len(buf)?.map(|(head, _)| head))
}

/// [`parse_head`], also reporting how many bytes of `buf` the head occupied.
///
/// The count is what separates the head from a body that arrived in the same
/// read: httparse reports it exactly, including for the bare-LF line endings a
/// scan for `\r\n\r\n` would misjudge.
pub fn parse_head_with_len(buf: &[u8]) -> Result<Option<(RequestHead, usize)>> {
    // Both the 16 KiB solo/dashboard heads and 64 KiB hosted heads allow 128 headers.
    let mut headers = [httparse::EMPTY_HEADER; 128];
    let mut request = httparse::Request::new(&mut headers);
    let head_len = match request.parse(buf)? {
        httparse::Status::Complete(len) => len,
        httparse::Status::Partial => return Ok(None),
    };
    let method = request
        .method
        .context("request method is missing")?
        .to_owned();
    let raw_path = request.path.context("request path is missing")?;
    let (path, query) = raw_path
        .split_once('?')
        .map_or((raw_path, None), |(path, query)| (path, Some(query)));
    if !path.starts_with('/') {
        bail!("request path must start with '/'");
    }
    let upgrade_websocket = request.headers.iter().any(|header| {
        header.name.eq_ignore_ascii_case("upgrade")
            && std::str::from_utf8(header.value)
                .is_ok_and(|value| value.eq_ignore_ascii_case("websocket"))
    });
    Ok(Some((
        RequestHead {
            method,
            path: path.to_owned(),
            query: query.map(str::to_owned),
            upgrade_websocket,
            origin: header_value(&request, "Origin")?,
            host: header_value(&request, "Host")?,
            cookie: header_value(&request, "Cookie")?,
            content_type: header_value(&request, "Content-Type")?,
            content_length: header_value(&request, "Content-Length")?,
            csrf_token: header_value(&request, CSRF_HEADER)?,
            headers: additional_headers(request.headers),
        },
        head_len,
    )))
}

/// Consume an HTTP request head from `stream`, with whatever body bytes
/// arrived alongside it.
///
/// Reads land in chunks, so the last one routinely carries the head's final
/// bytes and the start of a body. Returning that remainder is what lets
/// [`read_body`] account for bytes already off the socket instead of waiting
/// for them a second time.
pub fn read_head(stream: &mut TcpStream, max_head_bytes: usize) -> Result<(RequestHead, Vec<u8>)> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let mut buffer = Vec::with_capacity(1024);
    let mut chunk = [0_u8; 1024];
    loop {
        let read = stream
            .read(&mut chunk)
            .context("failed to read request head")?;
        if read == 0 {
            bail!("client closed connection before completing request head");
        }
        buffer.extend_from_slice(&chunk[..read]);
        let candidate = &buffer[..buffer.len().min(max_head_bytes)];
        if let Some((head, head_len)) = parse_head_with_len(candidate)? {
            let body = buffer.split_off(head_len);
            return Ok((head, body));
        }
        if buffer.len() >= max_head_bytes {
            bail!("request head exceeds {max_head_bytes} bytes");
        }
    }
}

/// A declared `Content-Length` as a byte count, or `None` when it is not one.
///
/// Digits only, per RFC 9110 section 8.6: `str::parse` alone would accept `+8`, and a length
/// this server reads differently from whatever wrote it is the shape request smuggling takes.
/// Surrounding whitespace is tolerated (the head parser already strips it); an empty value and
/// a value too large for `usize` are not counts.
pub fn parse_content_length(raw: &str) -> Option<usize> {
    let raw = raw.trim();
    if raw.is_empty() || !raw.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    raw.parse().ok()
}

/// The standard reason phrase for statuses served by loom.
pub fn reason_phrase(status: u16) -> &'static str {
    match status {
        200 => "OK",
        201 => "Created",
        204 => "No Content",
        302 => "Found",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        405 => "Method Not Allowed",
        408 => "Request Timeout",
        409 => "Conflict",
        411 => "Length Required",
        413 => "Content Too Large",
        415 => "Unsupported Media Type",
        422 => "Unprocessable Content",
        429 => "Too Many Requests",
        431 => "Request Header Fields Too Large",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        507 => "Insufficient Storage",
        _ if status >= 500 => "Internal Server Error",
        _ => "Unknown",
    }
}

/// The dashboard's Content-Security-Policy.
///
/// `base-uri`, `form-action` and `frame-ancestors` have no `default-src`
/// fallback, so each is stated. `connect-src 'self'` covers the page's
/// WebSocket: CSP3 matches a same-origin `ws://` URL against `'self'`, and
/// `web/src/api/ws.ts` builds its URL from `location`. `style-src` keeps
/// `'unsafe-inline'` for React's inline styles.
pub const CONTENT_SECURITY_POLICY: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// Hosted planner pages can load HTTPS avatars from an identity provider.
pub const HOSTED_CONTENT_SECURITY_POLICY: &str = "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data: blob: https:; font-src 'self'; connect-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'";

/// One response to encode: the fixed security headers come from the encoder, `extra_headers`
/// follow them, and `policy` is the page's Content-Security-Policy.
pub struct Response<'a> {
    pub status: u16,
    pub reason: &'a str,
    pub content_type: &'a str,
    pub body: &'a [u8],
    pub extra_headers: &'a [(&'a str, &'a str)],
    pub policy: &'a str,
}

/// Encode the status line, the fixed security headers, `location`, `set_cookies` and the
/// response's extra headers for its body's length.
fn response_head(response: &Response<'_>, location: Option<&str>, set_cookies: &[&str]) -> String {
    let Response {
        status,
        reason,
        content_type,
        body,
        extra_headers,
        policy,
    } = response;
    let content_length = body.len();
    let cookies: String = set_cookies
        .iter()
        .map(|value| format!("Set-Cookie: {value}\r\n"))
        .collect();
    let extra: String = extra_headers
        .iter()
        .map(|(name, value)| format!("{name}: {value}\r\n"))
        .collect();
    format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Length: {content_length}\r\nContent-Type: {content_type}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nX-Frame-Options: DENY\r\nContent-Security-Policy: {policy}\r\n{}{cookies}{extra}Connection: close\r\n\r\n",
        location.map(|value| format!("Location: {value}\r\n")).unwrap_or_default(),
    )
}

/// Encode an HTTP response with the fixed security headers, through `response_head`.
///
/// Test-only: `commands/status/web/tests/pure.rs` is its sole caller; the servers write through
/// `write_response_with_headers`.
#[cfg(test)]
pub fn response_bytes(status: u16, reason: &str, content_type: &str, body: &[u8]) -> Vec<u8> {
    let response = Response {
        status,
        reason,
        content_type,
        body,
        extra_headers: &[],
        policy: CONTENT_SECURITY_POLICY,
    };
    let mut bytes = response_head(&response, None, &[]).into_bytes();
    bytes.extend_from_slice(body);
    bytes
}

/// Write a complete response and flush it to the client. `send_body` is false
/// for a HEAD request, whose response keeps the `Content-Length` a GET would
/// have reported but must carry no body (RFC 9110 section 9.3.2).
pub fn write_response(
    stream: &mut TcpStream,
    status: u16,
    reason: &str,
    content_type: &str,
    body: &[u8],
    send_body: bool,
) -> std::io::Result<()> {
    let response = Response {
        status,
        reason,
        content_type,
        body,
        extra_headers: &[],
        policy: CONTENT_SECURITY_POLICY,
    };
    write_response_with_headers(stream, &response, send_body)
}

/// [`write_response`] for a response with its own extra headers and content security policy.
pub fn write_response_with_headers(
    stream: &mut TcpStream,
    response: &Response<'_>,
    send_body: bool,
) -> std::io::Result<()> {
    let mut bytes = response_head(response, None, &[]).into_bytes();
    if send_body {
        bytes.extend_from_slice(response.body);
    }
    stream.write_all(&bytes)?;
    stream.flush()
}

/// Drain a peeked request, then redirect while setting the supplied cookies and
/// any `extra_headers`.
pub(crate) fn write_redirect(
    stream: &mut TcpStream,
    location: &str,
    set_cookies: &[&str],
    extra_headers: &[(&str, &str)],
) -> std::io::Result<()> {
    super::connection::drain_pending(stream);
    let response = Response {
        status: 302,
        reason: reason_phrase(302),
        content_type: "text/plain; charset=utf-8",
        body: &[],
        extra_headers,
        policy: CONTENT_SECURITY_POLICY,
    };
    let bytes = response_head(&response, Some(location), set_cookies);
    stream.write_all(bytes.as_bytes())?;
    stream.flush()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fmt::Write as _;

    #[test]
    fn test_parse_head_with_one_hundred_short_headers() {
        let mut wire = String::from("GET / HTTP/1.1\r\n");
        for i in 0..100 {
            write!(wire, "X-Test-{i}: ok\r\n").unwrap();
        }
        wire.push_str("\r\n");
        let head = parse_head(wire.as_bytes()).unwrap().unwrap();
        assert_eq!(head.headers.len(), 100);
        assert_eq!(head.header("X-Test-99"), Some("ok"));
    }
}
