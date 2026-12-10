//! What a session belongs to, named after its start: a kickoff learns it only at confirmation.

use super::{Bridge, BridgeError};

impl Bridge {
    /// Name the feature or plan a running session belongs to and publish its view. The driver
    /// rewrites `session.json` on its next step, so a recovered session stays with it.
    pub fn set_owner(
        &self,
        id: &str,
        feature: Option<String>,
        plan: Option<String>,
    ) -> Result<(), BridgeError> {
        let set = self.with_session(id, |session, _| {
            if !session.active() {
                return Err(BridgeError::NotRunning);
            }
            session.record.feature = feature;
            session.record.plan = plan;
            session.record_dirty = true;
            Ok(())
        });
        self.flush();
        set.unwrap_or(Err(BridgeError::NoSession))
    }
}
