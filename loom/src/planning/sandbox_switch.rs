//! Whether planning sessions run under Claude Code's OS sandbox: `plan.sandbox`, resolved from
//! the project tier (`[planning]`), then the user tier (`[plan]`), then its default of `true`.

use std::path::Path;

use crate::fs::work_dir::{read_plan_config, PlanConfig, WorkDir};
use crate::user_config::UserConfig;

/// The project's value when it sets one, otherwise the user tier's.
pub fn resolve(project: &PlanConfig, user: &UserConfig) -> bool {
    project.sandbox().unwrap_or_else(|| user.plan_sandbox())
}

/// Load both tiers, using no project override without a workspace. The plan server calls this
/// once at startup; a change takes effect on the next start.
pub fn load(root: &Path) -> bool {
    let project = WorkDir::new(root)
        .ok()
        .map(|work_dir| read_plan_config(work_dir.root()))
        .unwrap_or_default();
    resolve(&project, &UserConfig::load())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::user_config::parse_document;

    fn project(body: &str) -> PlanConfig {
        PlanConfig::from_section_toml(body).unwrap()
    }

    fn user(body: &str) -> UserConfig {
        parse_document(body).unwrap()
    }

    #[test]
    fn the_sandbox_is_on_when_no_tier_sets_it() {
        assert!(resolve(&project(""), &user("")));
    }

    #[test]
    fn the_user_tier_turns_it_off() {
        assert!(!resolve(&project(""), &user("[plan]\nsandbox = false\n")));
    }

    #[test]
    fn the_project_tier_overrides_the_user_tier_both_ways() {
        let off = user("[plan]\nsandbox = false\n");
        let on = user("[plan]\nsandbox = true\n");
        assert!(resolve(&project("sandbox = true"), &off));
        assert!(!resolve(&project("sandbox = false"), &on));
        assert!(!resolve(&project("sandbox = false"), &user("")));
    }
}
