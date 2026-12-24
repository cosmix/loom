use super::*;
use crate::fs::session_files::save_session;
use crate::models::session::Session;
use crate::process::sandbox_probe::require_directory_owners;
use crate::test_native_seed::seed_invocation;
use crate::test_private_dirs::create_dirs;
use crate::tokens::tests_fixture::Fixture;
use std::fs;

const STAGE: &str = "stage";
const NOW: i64 = 1_788_523_200;

fn new_fixture() -> Fixture {
    let fx = Fixture::new();
    let mut session = Session::new();
    session.stage_id = Some(STAGE.into());
    save_session(&session, &fx.work_root).unwrap();
    fx
}

fn unit() -> NativeUnit {
    NativeUnit {
        unit_id: "unit-1".into(),
        model: "gpt-6.1-terra".into(),
        effort: "xhigh".into(),
    }
}

fn setup(started: bool) -> (Fixture, PathBuf) {
    let fx = new_fixture();
    let root = fx.tmp.path().join("rollouts");
    fs::create_dir(&root).unwrap();
    fs::write(
        root.join("rollout-2026-09-04T12-00-00-thread-n.jsonl"),
        "{}\n",
    )
    .unwrap();
    seed_invocation(&fx.work_root, STAGE, started);
    (fx, root)
}

fn discover_fixture(fx: &Fixture, root: &Path) -> Vec<Source> {
    discover_with(fx, root, &mut BTreeMap::new(), NOW)
}

fn discover_with(
    fx: &Fixture,
    root: &Path,
    threads: &mut BTreeMap<String, ThreadLookup>,
    now: i64,
) -> Vec<Source> {
    discover(&fx.work_root, Some(root), threads, &BTreeMap::new(), now).unwrap()
}

#[test]
fn native_thread_is_attributed_to_its_stage() {
    let (fx, root) = setup(true);
    let sources = discover_fixture(&fx, &root);
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].key, "codex-thread-n");
    assert_eq!(sources[0].stage_id, STAGE);
    assert_eq!(sources[0].unit, Some(unit()));
}

#[test]
fn unit_without_a_thread_adds_no_source() {
    let (fx, root) = setup(false);
    assert!(discover_fixture(&fx, &root).is_empty());
}

/// A macOS worker's rollout lives in its private Codex home until the
/// boundary is reclaimed; the reclaim moves it below the host sessions tree,
/// where the next lookup finds it.
#[test]
fn a_macos_workers_rollout_is_found_once_its_private_root_is_reclaimed() {
    require_directory_owners!(
        "a_macos_workers_rollout_is_found_once_its_private_root_is_reclaimed"
    );
    use crate::native_worker::boundary::{private_root, Quiescence};
    let fx = new_fixture();
    seed_invocation(&fx.work_root, STAGE, true);
    let base = fx.tmp.path().canonicalize().unwrap();
    let cache = base.join("cache");
    create_dirs(&cache).unwrap();
    let invocation = "inv-0123456789abcdef0123456789abcdef";
    let private = private_root::create(&cache, invocation, &base.join("no-codex")).unwrap();
    let day = private.codex_home.join("sessions/2026/09/04");
    fs::create_dir_all(&day).unwrap();
    fs::write(
        day.join("rollout-2026-09-04T12-00-00-thread-n.jsonl"),
        "{}\n",
    )
    .unwrap();
    let host = base.join("host-sessions");
    fs::create_dir(&host).unwrap();
    let mut threads = BTreeMap::new();
    assert!(discover_with(&fx, &host, &mut threads, NOW).is_empty());
    let mac = crate::native_worker::model::MacIdentity {
        invocation: invocation.into(),
        session: 1,
        leader_start: "0".into(),
        boot_id: "boot".into(),
        scratch_root: private.root.clone(),
    };
    let reclaimed = private_root::reclaim_into(Some(&mac), Quiescence::Released, Some(&host));
    assert_eq!(reclaimed, Ok(Quiescence::Released));
    let sources = discover_with(&fx, &host, &mut threads, NOW + 5);
    assert_eq!(sources.len(), 1);
    assert_eq!(sources[0].key, "codex-thread-n");
    assert_eq!(sources[0].unit, Some(unit()));
    assert!(Path::new(&sources[0].path).starts_with(host.join("2026/09/04")));
}
