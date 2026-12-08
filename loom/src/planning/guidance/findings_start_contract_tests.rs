//! Contract: a findings start renders the findings skill with the chosen entries; a message start
//! still renders the refine skill.

use std::ffi::OsString;
use std::fs;
use std::os::unix::fs::DirBuilderExt;
use std::path::Path;

use crate::plan_session::kind::SessionDir;
use crate::planning::guidance::{
    render_session_guidance, AuthoringStart, GuidanceModels, SessionGuidanceKind,
};
use crate::planning::project::Project;
use crate::planning::runtime::runtime_paths_under;

const F1_TEXT: &str = "The cache key omits the feature flags.";
const F2_TEXT: &str = "The weekly report omits the totals row.";

const FILES: &[(&str, &str)] = &[
    ("doc/product/alpha/index.md", "# Vision\n\nAlpha vision.\n"),
    (
        "doc/plans/alpha/index.md",
        "# Metaplan\n\n## 1. Delivery (`PLAN-delivery.md`)\n",
    ),
    (
        "doc/plans/alpha/findings.md",
        "# Findings\n\n\
         ## F-1 Cache key ignores flags\n\nImportance: high\nStatus: open\n\n\
         The cache key omits the feature flags.\n\n\
         ## F-2 Report lacks totals\n\nStatus: open\n\n\
         The weekly report omits the totals row.\n",
    ),
];

struct HomeGuard(Option<OsString>);

impl HomeGuard {
    fn set(home: &Path) -> Self {
        let previous = std::env::var_os("LOOM_HOME");
        std::env::set_var("LOOM_HOME", home);
        Self(previous)
    }
}

impl Drop for HomeGuard {
    fn drop(&mut self) {
        match &self.0 {
            Some(value) => std::env::set_var("LOOM_HOME", value),
            None => std::env::remove_var("LOOM_HOME"),
        }
    }
}

/// Renders `start` in feature `alpha` and returns the opening followed by the brief.
fn render(base: &Path, name: &str, start: AuthoringStart) -> String {
    let root = base.join("repo");
    for (relative, text) in FILES {
        let path = root.join(relative);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }
    let project = Project::load(&root).unwrap();
    let runtime = runtime_paths_under(base, &root).unwrap();
    let models = GuidanceModels::resolve(&Default::default(), &Default::default());
    let sessions = base.join("sessions");
    fs::create_dir_all(&sessions).unwrap();
    let path = sessions.join(name);
    fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
    let session = SessionDir::new(path);
    let guidance = render_session_guidance(
        &SessionGuidanceKind::Authoring(start),
        &project,
        &runtime,
        &session,
        &models,
        Some("alpha"),
    )
    .unwrap();
    let brief = fs::read_to_string(&guidance.brief_path).unwrap();
    format!("{}\n{brief}", guidance.opening_message)
}

#[test]
#[serial_test::serial]
fn findings_start_names_the_findings_skill_and_keeps_the_chosen_entries() {
    let temp = tempfile::tempdir().unwrap();
    let _home = HomeGuard::set(&temp.path().join("home"));

    let findings = render(
        temp.path(),
        "findings",
        AuthoringStart::Findings {
            ids: vec!["F-1".into(), "F-2".into()],
            group: None,
        },
    );
    assert!(findings.contains("loom-plan:findings"), "{findings}");
    assert!(!findings.contains("Skill: loom-plan:refine."), "{findings}");
    assert!(
        findings.contains(F1_TEXT),
        "F-1's text is missing: {findings}"
    );
    assert!(
        findings.contains(F2_TEXT),
        "F-2's text is missing: {findings}"
    );
    assert!(
        findings.contains("loom plan findings set"),
        "statuses change only through loom plan findings set: {findings}"
    );

    let message = render(
        temp.path(),
        "message",
        AuthoringStart::Message { paths: Vec::new() },
    );
    assert!(message.contains("Skill: loom-plan:refine."), "{message}");
    assert!(!message.contains("Skill: loom-plan:findings."), "{message}");
}
