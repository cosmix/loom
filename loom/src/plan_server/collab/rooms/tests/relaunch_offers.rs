use super::*;

fn store_interrupted_offer(root: &Path, offer: &str) {
    interrupted_session(root);
    context(root, true)
        .hosted()
        .unwrap()
        .records
        .write(|tx| tx.execute("UPDATE chats SET offer=?1 WHERE id='room'", [offer]))
        .unwrap();
}

fn interrupted_offer(tmp: tempfile::TempDir, offer: &str) -> Fixture {
    store_interrupted_offer(tmp.path(), offer);
    offer_fixture(tmp)
}

#[test]
#[serial_test::serial]
fn test_relaunch_after_vision_is_written() {
    let f = interrupted_offer(project_with_alpha(), "start-vision");
    let opening = resume(&f);
    assert!(opening.starts_with("This conversation continues after a planner restart."));
    assert!(opening.contains("keep me"));
}

#[test]
#[serial_test::serial]
fn test_relaunch_when_vision_table_is_fixed_during_launch() {
    use crate::plan_server::{chat::guidance::GuidanceProvider, context::PlanContext};
    use crate::plan_session::{bridge::LaunchGuidance, kind::SessionDir};
    use crate::planning::project::Project;

    struct CompleteVisionTable(std::sync::Arc<crate::plan_server::guidance::PlanGuidance>);
    impl GuidanceProvider for CompleteVisionTable {
        fn authoring(
            &self,
            ctx: &PlanContext,
            dir: &SessionDir,
            offer: Option<&str>,
            message: Option<&str>,
            feature: Option<&str>,
        ) -> anyhow::Result<LaunchGuidance> {
            if offer.is_some() {
                std::fs::write(ctx.root().join("doc/product/alpha/index.md"), SECTION_TABLE)?;
                *ctx.project_mut() = Project::load(ctx.root())?;
            }
            self.0.authoring(ctx, dir, offer, message, feature)
        }

        fn closing_message(&self) -> String {
            self.0.closing_message()
        }
    }

    let tmp = project_with_alpha();
    store_interrupted_offer(tmp.path(), "fix-vision-table");
    let f = Fixture::install_config(tmp, None, |ctx| {
        std::sync::Arc::new(CompleteVisionTable(crate::plan_server::guidance::provider(
            ctx,
        )))
    });
    assert!(resume(&f).starts_with("This conversation continues after a planner restart."));
    let vision = f.ctx.root().join("doc/product/alpha/index.md");
    assert_eq!(std::fs::read_to_string(vision).unwrap(), SECTION_TABLE);
}

const SECTION_TABLE: &str =
    "# Vision\n\n## Specification sections\n\n| # | Section |\n| --- | --- |\n| 01 | Delivery |\n";

#[test]
#[serial_test::serial]
fn test_relaunch_keeps_guidance_for_missing_section() {
    let tmp = project_with_alpha();
    std::fs::write(tmp.path().join("doc/product/alpha/index.md"), SECTION_TABLE).unwrap();
    let f = interrupted_offer(tmp, "write-section:01");
    let prefix = offer_prefix(&f.ctx, "write-section:01");
    let ada = editor(&f, "ada");
    let text = "x".repeat(MAX_DELIVERED_BYTES - prefix.len());
    let too_large = post(Some("room"), "large", &text, true);
    assert_eq!(
        ada.refused(&f.ctx, too_large),
        "This message is too long for Claude."
    );
    let opening = resume(&f);
    let continuation = opening.strip_prefix(&format!("{prefix}\n\n")).unwrap();
    assert!(continuation.contains("keep me"));
}

#[test]
#[serial_test::serial]
fn test_relaunch_refuses_plan_with_unsettled_metaplan() {
    let tmp = project_with_alpha();
    let plans = tmp.path().join("doc/plans/alpha");
    std::fs::create_dir_all(&plans).unwrap();
    std::fs::write(
        plans.join("index.md"),
        "# Metaplan\n\n## 1. Delivery (`PLAN-delivery.md`)\n\nDeliver it.\n",
    )
    .unwrap();
    let f = interrupted_offer(tmp, "write-plan:delivery");
    let ada = editor(&f, "ada");
    let wake = post(Some("room"), "wake", "new request", true);
    assert_eq!(ada.refused(&f.ctx, wake), "Settle the metaplan first");
}

/// A room whose first launch failed has no session. It leaves Starting for Idle, keeps the
/// message queued, and a later addressed message may launch it again.
#[test]
#[serial_test::serial]
fn test_failed_first_launch_leaves_the_room_idle() {
    use crate::plan_server::{chat::guidance::GuidanceProvider, context::PlanContext};
    use crate::plan_session::{bridge::LaunchGuidance, kind::SessionDir};

    struct Unavailable;
    impl GuidanceProvider for Unavailable {
        fn authoring(
            &self,
            _: &PlanContext,
            _: &SessionDir,
            _: Option<&str>,
            _: Option<&str>,
            _: Option<&str>,
        ) -> anyhow::Result<LaunchGuidance> {
            anyhow::bail!("launch files unavailable")
        }

        fn closing_message(&self) -> String {
            String::new()
        }
    }

    let f = Fixture::install_config(project_with_alpha(), None, |_| {
        std::sync::Arc::new(Unavailable)
    });
    let ada = editor(&f, "ada");
    ada.send(&f.ctx, post(None, "first", "hello", true));
    let reply = ada.frame(|frame| frame["frame"] == "result");
    assert_eq!(reply["ok"], false, "{reply}");
    let rooms = f.store.read(|db| chats_of(db, "alpha")).unwrap();
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms[0].state, ChatState::Idle);
    assert_eq!(rooms[0].session, None);
    let rows = f.store.read(|db| messages(db, &rooms[0].id)).unwrap();
    assert_eq!(rows[0].state, MessageState::Queued);
}
