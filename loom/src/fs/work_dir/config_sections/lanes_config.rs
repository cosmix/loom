//! The `[lanes]` and `[ask]` effort keys: project value, else user value.

use std::path::Path;

use crate::models::stage::units::Lane;
use crate::units::efforts::LaneEfforts;
use crate::user_config::efforts::EFFORT_KEYS;
use crate::user_config::keys::ValueKind;
use crate::user_config::UserConfig;

use super::allowed::allowed_value;

/// The effort either config file sets for `name`, the project's first. An
/// unreadable project section falls through to the user tier.
pub fn configured_effort(work_dir: Option<&Path>, name: &str) -> Option<String> {
    let user = UserConfig::load();
    project_effort(work_dir, name).or_else(|| user.configured_effort(name).map(str::to_owned))
}

fn project_effort(work_dir: Option<&Path>, name: &str) -> Option<String> {
    let key = EFFORT_KEYS.iter().find(|key| key.name == name)?;
    let ValueKind::Enum(allowed) = key.kind else {
        return None;
    };
    let section = super::read_section::<toml::Value>(work_dir?, key.section)
        .ok()
        .flatten()?;
    let value = section.get(key.field)?.as_str()?.to_owned();
    allowed_value(Some(&value), allowed, name).map(str::to_owned)
}

/// The key that sets `lane`'s effort.
pub fn lane_effort_key(lane: Lane) -> String {
    format!("lanes.{}_effort", lane.as_str().replace(' ', "_"))
}

/// Every configured unit lane effort, resolved for the unit scheduler.
pub fn load_lane_efforts(work_dir: &Path) -> LaneEfforts {
    let lanes = Lane::ALL.iter().filter_map(|&lane| {
        let effort = configured_effort(Some(work_dir), &lane_effort_key(lane))?;
        Some((lane, effort))
    });
    LaneEfforts::new(
        lanes.collect(),
        configured_effort(Some(work_dir), "lanes.exception_effort"),
    )
}

#[cfg(test)]
mod tests;
