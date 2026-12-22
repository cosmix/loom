//! The waiting figure of a configuration key. Body from stage `check-settings`.

use std::path::Path;

#[allow(dead_code)] // called by the three setting surfaces of stage check-settings, which removes this allow
pub(crate) fn figure_line(_key: &str, _home: &Path, _project: Option<&str>) -> Option<String> {
    todo!("replaced by stage check-settings")
}

#[allow(dead_code)] // called by the three setting surfaces of stage check-settings, which removes this allow
pub(crate) fn figure_for(
    _key: &str,
    _workspace: Option<&crate::user_config::workspace::Workspace>,
) -> Option<String> {
    todo!("replaced by stage check-settings")
}
