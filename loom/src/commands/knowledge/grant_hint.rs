//! Explain a knowledge write that the session's sandbox refused.

use anyhow::Result;

const EROFS: i32 = 30;

const DENIED_HINT: &str = "the sandbox of this session does not allow writing the knowledge \
     directory: only knowledge and knowledge-distill stages and merge sessions may write \
     knowledge. Record the correction as a memory instead: loom memory note \"stale-knowledge: \
     <file>#<heading> claims X; the tree does Y (file:line). Correction: <text>\"";

/// [`explain_denied`] applied to the error of `result`.
pub(super) fn explaining<T>(result: Result<T>) -> Result<T> {
    match result {
        Ok(value) => Ok(value),
        Err(error) => Err(explain_denied(error)),
    }
}

/// Adds the memory alternative to an `error` caused by a denied or read-only
/// filesystem write; any other error is returned untouched.
fn explain_denied(error: anyhow::Error) -> anyhow::Error {
    let denied = error.chain().any(|cause| {
        cause.downcast_ref::<std::io::Error>().is_some_and(|io| {
            io.kind() == std::io::ErrorKind::PermissionDenied || io.raw_os_error() == Some(EROFS)
        })
    });
    if denied {
        error.context(DENIED_HINT)
    } else {
        error
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use anyhow::Context;
    use std::io::{Error, ErrorKind};

    fn explained(cause: Error) -> String {
        let error = Err::<(), _>(cause).context("writing knowledge");
        format!("{:#}", explain_denied(error.unwrap_err()))
    }

    #[test]
    fn permission_denied_under_context_gets_the_hint() {
        let message = explained(Error::from(ErrorKind::PermissionDenied));
        assert!(message.starts_with(DENIED_HINT), "{message}");
        assert!(message.contains("writing knowledge"), "{message}");
    }

    #[test]
    fn read_only_filesystem_gets_the_hint() {
        let message = explained(Error::from_raw_os_error(EROFS));
        assert!(message.starts_with(DENIED_HINT), "{message}");
    }

    #[test]
    fn unrelated_error_is_returned_untouched() {
        let message = explained(Error::from(ErrorKind::NotFound));
        let original = Err::<(), _>(Error::from(ErrorKind::NotFound)).context("writing knowledge");
        assert_eq!(message, format!("{:#}", original.unwrap_err()));
    }
}
