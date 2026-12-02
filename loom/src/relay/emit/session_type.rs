//! Parses the raw `LOOM_SESSION_TYPE` string into a [`SessionType`].
//!
//! The wrapper exports the `Display` spelling, such as `merge` or
//! `knowledge`. This parser mirrors that spelling.

use crate::models::session::SessionType;
use anyhow::{bail, Result};

pub(super) fn parse(raw: &str) -> Result<SessionType> {
    match raw {
        "stage" => Ok(SessionType::Stage),
        "merge" => Ok(SessionType::Merge),
        "knowledge" => Ok(SessionType::Knowledge),
        "adjudication" => Ok(SessionType::Adjudication),
        "contract" => Ok(SessionType::Contract),
        other => bail!("LOOM_SESSION_TYPE '{other}' is not a known session type"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_every_display_spelling_back_to_its_session_type() {
        for session_type in [
            SessionType::Stage,
            SessionType::Merge,
            SessionType::Knowledge,
            SessionType::Adjudication,
            SessionType::Contract,
        ] {
            assert_eq!(parse(&session_type.to_string()).unwrap(), session_type);
        }
    }

    #[test]
    fn rejects_an_unknown_session_type() {
        assert!(parse("bogus").is_err());
    }

    #[test]
    fn rejects_an_empty_session_type() {
        assert!(parse("").is_err());
    }
}
