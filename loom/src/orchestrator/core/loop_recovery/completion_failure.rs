//! Why a completion is parked, and the review reasons that say so.

use crate::context::untrusted::inline_safe;
use crate::handoff::short_fingerprint;

pub(super) enum CompletionFailure {
    /// The failure code of a verified completion blocker.
    Blocker(String),
    /// A whole review reason.
    Reason(String),
}

impl CompletionFailure {
    /// The review reason of a stage whose writer is known to be gone.
    pub(super) fn parked(self, fingerprint: &str, repeat_count: u32) -> String {
        match self {
            Self::Reason(reason) => reason,
            Self::Blocker(code) => format!(
                "completion blocked {} after {repeat_count} verified attempts: {code}; fix it, then approve, force-complete or reject the review",
                short_fingerprint(fingerprint)
            ),
        }
    }

    /// The review reason of a stage whose writer may still hold it: what
    /// blocked the completion, then why ownership is in `doubt`.
    pub(super) fn ownership_unknown(
        &self,
        fingerprint: &str,
        session_id: &str,
        doubt: &str,
    ) -> String {
        let (Self::Blocker(cause) | Self::Reason(cause)) = self;
        format!(
            "completion blocked {}: {cause}; writer ownership unknown ({}): confirm session {session_id} has exited before reassigning",
            short_fingerprint(fingerprint),
            inline_safe(doubt)
        )
    }
}
