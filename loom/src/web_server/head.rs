//! Reading a request head off a connection without consuming it.

use std::io::ErrorKind;
use std::net::TcpStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use super::connection::fail;
use super::http::{self, RequestHead};

/// Total budget for a client to deliver a complete request head.
const HEAD_TIMEOUT: Duration = Duration::from_secs(5);

/// Outcome of one peek-and-parse attempt for a request head.
enum HeadAttempt {
    /// The peeked bytes hold a complete head.
    Ready(Box<RequestHead>),
    /// The head is still partial; peek again after a short sleep.
    Retry,
    /// The head can never complete (too large, timed out, or malformed); an
    /// HTTP error response has already been written to `stream`.
    Failed,
}

/// Write a plain-text HTTP error response and report the head as failed.
fn fail_head(stream: &mut TcpStream, status: u16, body: &[u8]) -> HeadAttempt {
    fail(stream, status, body);
    HeadAttempt::Failed
}

/// Whether a failed peek says "nothing yet" rather than "the connection is
/// gone". `Interrupted` belongs here: a receive under `SO_RCVTIMEO` returns
/// EINTR when any signal is delivered to the process, whatever `SA_RESTART`
/// says, and treating it as terminal closed a silent client's socket without
/// the 408 it is owed.
fn is_transient_peek_error(kind: ErrorKind) -> bool {
    matches!(
        kind,
        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
    )
}

/// Peek up to the configured head limit without consuming them, so `/ws` can later hand
/// the socket to `tungstenite::accept` with the handshake bytes still unread,
/// and classify the result as complete, retryable, or a terminal failure.
fn peek_head(stream: &mut TcpStream, buffer: &mut [u8], started: Instant) -> HeadAttempt {
    match stream.peek(buffer) {
        Ok(0) => {
            tracing::debug!("web server client closed before sending a request head");
            HeadAttempt::Failed
        }
        Ok(read) => match http::parse_head(&buffer[..read]) {
            Ok(Some(head)) => HeadAttempt::Ready(Box::new(head)),
            Ok(None) if read == buffer.len() => fail_head(stream, 431, b"request head too large"),
            Ok(None) if started.elapsed() >= HEAD_TIMEOUT => {
                fail_head(stream, 408, b"request head timed out")
            }
            Ok(None) => HeadAttempt::Retry,
            Err(error) => {
                tracing::debug!("web server request head was invalid: {error}");
                fail_head(stream, 400, b"bad request")
            }
        },
        // A client that connects and then says nothing times out every peek;
        // once the budget is spent it gets the 408 this branch advertises.
        Err(error) if is_transient_peek_error(error.kind()) => {
            if started.elapsed() < HEAD_TIMEOUT {
                HeadAttempt::Retry
            } else {
                fail_head(stream, 408, b"request head timed out")
            }
        }
        Err(error) => {
            tracing::debug!("web server request peek failed: {error}");
            HeadAttempt::Failed
        }
    }
}

/// Peek-retry until the request head is complete, times out, overflows the
/// head budget, or fails to parse; on any terminal outcome besides success,
/// the caller has already had an HTTP error response written for it.
pub(crate) fn complete(
    stream: &mut TcpStream,
    running: &AtomicBool,
    max_head_bytes: usize,
) -> Option<RequestHead> {
    let started = Instant::now();
    let mut buffer = vec![0_u8; max_head_bytes];
    while running.load(Ordering::SeqCst) {
        match peek_head(stream, &mut buffer, started) {
            HeadAttempt::Ready(head) => return Some(*head),
            HeadAttempt::Retry => std::thread::sleep(Duration::from_millis(5)),
            HeadAttempt::Failed => return None,
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn would_block_timed_out_and_interrupted_are_transient() {
        for kind in [
            ErrorKind::WouldBlock,
            ErrorKind::TimedOut,
            ErrorKind::Interrupted,
        ] {
            assert!(is_transient_peek_error(kind), "{kind:?}");
        }
    }

    #[test]
    fn connection_reset_and_broken_pipe_are_terminal() {
        for kind in [ErrorKind::ConnectionReset, ErrorKind::BrokenPipe] {
            assert!(!is_transient_peek_error(kind), "{kind:?}");
        }
    }

    #[test]
    fn test_header_lookup_rejects_duplicate_proxy_fields() {
        let wire = b"GET / HTTP/1.1\r\nHost: localhost\r\nX-Name: Ada\r\n\
                     X-Id: a\r\nx-ID: b\r\nX-Bad: \xff\r\nX-Mixed: c\r\nx-mixed: \xff\r\n\r\n";
        let head = http::parse_head(wire).unwrap().unwrap();
        assert_eq!(head.header("X-NAME"), Some("Ada"));
        assert_eq!(head.headers[0].0, "x-name");
        assert_eq!(head.header("X-Id"), None);
        assert_eq!(head.header("X-Mixed"), None);
        assert_eq!(head.header("X-Bad"), None);
        assert!(!head.headers.iter().any(|(name, _)| name == "host"));
        assert_eq!(head.host.as_deref(), Some("localhost"));
    }
}
