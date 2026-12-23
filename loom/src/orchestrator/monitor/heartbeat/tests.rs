//! Tests for the heartbeat protocol.

use super::*;
use tempfile::TempDir;

#[test]
fn test_heartbeat_creation() {
    let hb = Heartbeat::new("stage-1".to_string(), "session-abc".to_string())
        .with_context_tokens(91_000)
        .with_transcript_path("/tmp/transcript.jsonl")
        .with_last_tool("Bash".to_string())
        .with_activity("Running tests".to_string());

    assert_eq!(hb.stage_id, "stage-1");
    assert_eq!(hb.session_id, "session-abc");
    assert_eq!(hb.context_tokens, Some(91_000));
    assert_eq!(
        hb.transcript_path,
        Some("/tmp/transcript.jsonl".to_string())
    );
    assert_eq!(hb.last_tool, Some("Bash".to_string()));
    assert_eq!(hb.activity, Some("Running tests".to_string()));
    assert_eq!(hb.progress_at, Some(hb.timestamp));
    assert_eq!(hb.activity_kind, Some(ActivityKind::Progress));
}

#[test]
fn legacy_and_malformed_progress_fall_back_to_observation_time() {
    let legacy: Heartbeat = serde_json::from_str(
        r#"{"stage_id":"legacy","session_id":"session-legacy","timestamp":"2026-09-14T10:00:00Z"}"#,
    )
    .unwrap();
    let mut malformed = legacy.clone();
    malformed.progress_at = Some(legacy.timestamp + chrono::Duration::seconds(1));

    assert_eq!(
        (
            legacy.effective_progress_at(),
            malformed.effective_progress_at()
        ),
        (legacy.timestamp, legacy.timestamp)
    );
}

#[test]
fn optional_liveness_fields_are_omitted_and_activity_kind_is_snake_case() {
    let mut heartbeat = Heartbeat::new("wire".to_string(), "session-wire".to_string());
    heartbeat.progress_at = None;
    heartbeat.activity_kind = None;
    let legacy_json = serde_json::to_value(&heartbeat).unwrap();
    heartbeat.activity_kind = Some(ActivityKind::Observation);
    let observation_json = serde_json::to_value(&heartbeat).unwrap();

    assert_eq!(
        (
            legacy_json.get("progress_at"),
            legacy_json.get("activity_kind"),
            observation_json.get("activity_kind")
        ),
        (None, None, Some(&serde_json::json!("observation")))
    );
}

#[test]
fn test_heartbeat_staleness() {
    let mut hb = Heartbeat::new("stage-1".to_string(), "session-abc".to_string());

    // Fresh heartbeat should not be stale
    assert!(!hb.is_stale(Duration::from_secs(300)));

    // Past progress is stale with zero timeout, even within the same clock tick.
    hb.progress_at = Some(hb.timestamp - chrono::Duration::seconds(1));
    assert!(hb.is_stale(Duration::from_secs(0)));
}

#[test]
fn test_write_and_read_heartbeat() -> Result<()> {
    let tmp = TempDir::new()?;
    let work_dir = tmp.path();

    let hb = Heartbeat::new("test-stage".to_string(), "test-session".to_string())
        .with_context_tokens(101_000);

    let path = write_heartbeat(work_dir, &hb)?;
    assert!(path.exists());

    let read_hb = read_heartbeat(&path)?;
    assert_eq!(read_hb.stage_id, "test-stage");
    assert_eq!(read_hb.session_id, "test-session");
    assert_eq!(read_hb.context_tokens, Some(101_000));

    Ok(())
}

#[test]
fn heartbeat_read_refuses_special_files_and_links() -> Result<()> {
    use std::os::unix::fs::symlink;
    let tmp = TempDir::new()?;
    let dir = tmp.path().join("heartbeat");
    std::fs::create_dir(&dir)?;
    let path = dir.join("s.json");
    let outside = tmp.path().join("outside");
    std::fs::write(&outside, "{}")?;
    symlink(&outside, &path)?;
    assert!(read_heartbeat(&path).is_err());
    std::fs::remove_file(&path)?;
    nix::unistd::mkfifo(&path, nix::sys::stat::Mode::S_IRUSR)?;
    assert!(read_heartbeat(&path).is_err());
    std::fs::remove_file(&path)?;
    std::fs::write(&path, " ".repeat(64 * 1024 + 1))?;
    assert!(read_heartbeat(&path).is_err());
    std::fs::rename(&dir, tmp.path().join("real-heartbeat"))?;
    symlink(tmp.path().join("real-heartbeat"), &dir)?;
    assert!(read_heartbeat(&path).is_err());
    Ok(())
}

#[test]
fn test_heartbeat_watcher_poll() -> Result<()> {
    let tmp = TempDir::new()?;
    let work_dir = tmp.path();

    // Write a heartbeat
    let hb = Heartbeat::new("stage-1".to_string(), "session-1".to_string());
    write_heartbeat(work_dir, &hb)?;

    // Poll should find it
    let mut watcher = HeartbeatWatcher::new();
    let updates = watcher.poll(work_dir)?;

    assert_eq!(updates.len(), 1);
    assert_eq!(updates[0].stage_id, "stage-1");
    assert!(updates[0].is_new);

    // Second poll should not return update (no change)
    let updates = watcher.poll(work_dir)?;
    assert!(updates.is_empty());

    Ok(())
}

#[test]
fn test_heartbeat_watcher_check_hung() {
    let budget = Duration::from_secs(60);
    let now = Utc::now();
    let mut watcher = HeartbeatWatcher::with_now(now);

    // No heartbeat
    assert_eq!(
        watcher.check_session_hung("unknown", "session-1", budget),
        HeartbeatStatus::NoHeartbeat
    );

    // Add a fresh heartbeat
    let mut hb = Heartbeat::new("stage-1".to_string(), "session-1".to_string());
    hb.timestamp = now - chrono::Duration::seconds(1);
    hb.progress_at = Some(hb.timestamp);
    watcher.heartbeats.insert("stage-1".to_string(), hb);

    assert_eq!(
        watcher.check_session_hung("stage-1", "session-1", budget),
        HeartbeatStatus::Healthy
    );

    // A heartbeat from a different session for the same stage must not
    // flag the current session — treated as NoHeartbeat.
    assert_eq!(
        watcher.check_session_hung("stage-1", "session-2", budget),
        HeartbeatStatus::NoHeartbeat
    );

    // The same cached heartbeat read against a zero budget is Hung — the
    // threshold is the caller's, not the watcher's.
    let zero = Duration::from_secs(0);
    match watcher.check_session_hung("stage-1", "session-1", zero) {
        HeartbeatStatus::Hung { .. } => (),
        other => panic!("Expected Hung, got {other:?}"),
    }

    // Stale-session guard still wins even when the cached heartbeat is old.
    assert_eq!(
        watcher.check_session_hung("stage-1", "session-2", zero),
        HeartbeatStatus::NoHeartbeat
    );
}

#[test]
fn fresh_observations_report_stale_progress_and_observation_age_separately() {
    let now = Utc::now();
    let mut watcher = HeartbeatWatcher::with_now(now);
    let mut heartbeat = Heartbeat::new("stage-observe".to_string(), "session-observe".to_string());
    heartbeat.timestamp = now - chrono::Duration::seconds(2);
    heartbeat.progress_at = Some(now - chrono::Duration::seconds(120));
    heartbeat.activity_kind = Some(ActivityKind::Observation);
    watcher
        .heartbeats
        .insert("stage-observe".to_string(), heartbeat);

    assert_eq!(
        watcher.check_session_hung("stage-observe", "session-observe", Duration::from_secs(60)),
        HeartbeatStatus::Hung {
            stale_duration_secs: 120,
            observation_age_secs: 2,
        }
    );
}

fn observed_heartbeat(now: DateTime<Utc>, timestamp_age: i64, context_tokens: u32) -> Heartbeat {
    let mut heartbeat = Heartbeat::new("stage-observe".to_string(), "session-observe".to_string());
    heartbeat.timestamp = now - chrono::Duration::seconds(timestamp_age);
    heartbeat.progress_at = Some(now - chrono::Duration::seconds(120));
    heartbeat.activity_kind = Some(ActivityKind::Observation);
    heartbeat.context_tokens = Some(context_tokens);
    heartbeat
}

fn assert_observation_update(updates: &[HeartbeatUpdate], context_tokens: u32) {
    assert_eq!(updates.len(), 1);
    assert_eq!(
        (
            updates[0].heartbeat.context_tokens,
            updates[0].progress_advanced,
        ),
        (Some(context_tokens), false)
    );
}

fn assert_observation_hung(
    watcher: &HeartbeatWatcher,
    budget: Duration,
    observation_age_secs: u64,
) {
    assert_eq!(
        watcher.check_session_hung("stage-observe", "session-observe", budget),
        HeartbeatStatus::Hung {
            stale_duration_secs: 120,
            observation_age_secs,
        }
    );
}

#[test]
fn advancing_observations_keep_context_current_while_progress_remains_hung() -> Result<()> {
    let temp = TempDir::new()?;
    let now = Utc::now();
    let mut watcher = HeartbeatWatcher::with_now(now);
    let budget = Duration::from_secs(60);

    write_heartbeat(temp.path(), &observed_heartbeat(now, 3, 10_000))?;
    let first = watcher.poll(temp.path())?;
    assert_observation_update(&first, 10_000);
    assert_observation_hung(&watcher, budget, 3);

    write_heartbeat(temp.path(), &observed_heartbeat(now, 2, 20_000))?;
    let second = watcher.poll(temp.path())?;
    assert_observation_update(&second, 20_000);
    assert_observation_hung(&watcher, budget, 2);

    write_heartbeat(temp.path(), &observed_heartbeat(now, 1, 30_000))?;
    let third = watcher.poll(temp.path())?;
    assert_observation_update(&third, 30_000);
    assert_observation_hung(&watcher, budget, 1);
    Ok(())
}

#[test]
fn a_new_session_does_not_inherit_progress_from_the_previous_owner() -> Result<()> {
    let temp = TempDir::new()?;
    let now = Utc::now();
    let mut watcher = HeartbeatWatcher::with_now(now);
    let mut heartbeat = Heartbeat::new("owned-stage".to_string(), "session-old".to_string());
    heartbeat.timestamp = now - chrono::Duration::seconds(100);
    heartbeat.progress_at = Some(heartbeat.timestamp);
    write_heartbeat(temp.path(), &heartbeat)?;
    let old = watcher.poll(temp.path())?;
    assert_eq!(
        (old.len(), old[0].is_new, old[0].progress_advanced),
        (1, true, false)
    );

    heartbeat.session_id = "session-new".to_string();
    heartbeat.timestamp = now;
    heartbeat.progress_at = Some(now);
    write_heartbeat(temp.path(), &heartbeat)?;
    let new = watcher.poll(temp.path())?;
    assert_eq!(
        (
            new.len(),
            new[0].heartbeat.session_id.as_str(),
            new[0].progress_advanced
        ),
        (1, "session-new", false)
    );
    Ok(())
}

/// `loom handoff` stamps the context figure it finds here into the handoff it
/// writes, so an absent or unmeasured heartbeat must read as "no reading"
/// rather than as zero tokens.
#[test]
fn stage_context_tokens_reads_the_latest_reading() -> Result<()> {
    let tmp = TempDir::new()?;
    let work_dir = tmp.path();

    assert_eq!(stage_context_tokens(work_dir, "absent"), None);

    let unmeasured = Heartbeat::new("quiet".to_string(), "session-1".to_string());
    write_heartbeat(work_dir, &unmeasured)?;
    assert_eq!(stage_context_tokens(work_dir, "quiet"), None);

    let measured =
        Heartbeat::new("loud".to_string(), "session-2".to_string()).with_context_tokens(147_000);
    write_heartbeat(work_dir, &measured)?;
    assert_eq!(stage_context_tokens(work_dir, "loud"), Some(147_000));

    Ok(())
}

fn write_contract_heartbeat(work_dir: &Path, hb: &Heartbeat) -> Result<std::path::PathBuf> {
    let path = contract_heartbeat_path(work_dir, &hb.stage_id);
    std::fs::create_dir_all(path.parent().unwrap())?;
    std::fs::write(&path, serde_json::to_string_pretty(hb)?)?;
    Ok(path)
}

#[test]
fn contract_heartbeat_path_has_contract_stem() -> Result<()> {
    let tmp = TempDir::new()?;
    let dir = tmp.path();
    let contract = contract_heartbeat_path(dir, "stage-1");
    assert!(contract.ends_with(Path::new("heartbeat").join("stage-1.contract.json")));
    assert_ne!(contract, heartbeat_path(dir, "stage-1"));
    assert_ne!(contract, judge_heartbeat_path(dir, "stage-1"));
    Ok(())
}

#[test]
fn writer_heartbeat_never_overwrites_stage_heartbeat() -> Result<()> {
    let tmp = TempDir::new()?;
    let work_dir = tmp.path();
    write_heartbeat(
        work_dir,
        &Heartbeat::new("stage-1".to_string(), "stage-session".to_string()),
    )?;
    write_contract_heartbeat(
        work_dir,
        &Heartbeat::new("stage-1".to_string(), "writer-session".to_string()),
    )?;

    let mut watcher = HeartbeatWatcher::new();
    let updates = watcher.poll(work_dir)?;
    assert_eq!(updates.len(), 2);
    assert!(updates.iter().all(|u| u.stage_id == "stage-1"));
    let sessions: std::collections::HashSet<&str> = updates
        .iter()
        .map(|u| u.heartbeat.session_id.as_str())
        .collect();
    assert_eq!(
        sessions,
        std::collections::HashSet::from(["stage-session", "writer-session"])
    );
    assert!(watcher.poll(work_dir)?.is_empty());

    assert_eq!(
        watcher
            .get_heartbeat("stage-1")
            .map(|h| h.session_id.as_str()),
        Some("stage-session")
    );
    assert!(watcher.get_heartbeat("stage-1.contract").is_none());
    assert_eq!(
        watcher
            .contract_heartbeat("stage-1")
            .map(|h| h.session_id.as_str()),
        Some("writer-session")
    );
    assert_eq!(
        read_heartbeat(&heartbeat_path(work_dir, "stage-1"))?.session_id,
        "stage-session"
    );
    Ok(())
}

/// The stage record still names the finished worker, so the two files describe
/// two sessions, and each session is judged by its own.
#[test]
fn a_resolver_heartbeat_answers_only_for_the_resolver() -> Result<()> {
    let tmp = TempDir::new()?;
    let work_dir = tmp.path();
    let now = Utc::now();
    let mut worker = Heartbeat::new("stage-1".to_string(), "worker".to_string());
    worker.timestamp = now - chrono::Duration::hours(2);
    worker.progress_at = Some(worker.timestamp);
    write_heartbeat(work_dir, &worker)?;
    let mut resolver = Heartbeat::new("stage-1".to_string(), "resolver".to_string());
    resolver.timestamp = now;
    resolver.progress_at = Some(now);
    let path = merge_heartbeat_path(work_dir, "stage-1");
    std::fs::write(&path, serde_json::to_string(&resolver)?)?;

    let mut watcher = HeartbeatWatcher::with_now(now);
    assert_eq!(watcher.poll(work_dir)?.len(), 2);

    let budget = Duration::from_secs(300);
    let hung = |session| watcher.check_session_hung("stage-1", session, budget);
    assert_eq!(hung("resolver"), HeartbeatStatus::Healthy);
    assert!(matches!(hung("worker"), HeartbeatStatus::Hung { .. }));
    assert_eq!(watcher.get_heartbeat("stage-1"), Some(&worker));

    cleanup_merge_heartbeat_of(work_dir, "stage-1", "worker");
    assert!(path.exists(), "only the resolver that wrote it removes it");
    cleanup_merge_heartbeat_of(work_dir, "stage-1", "resolver");
    assert!(!path.exists());
    assert!(heartbeat_path(work_dir, "stage-1").exists());
    Ok(())
}

fn save_running_session(work_dir: &Path, id: &str, contract: bool) -> Result<()> {
    use crate::fs::session_files::save_session;
    use crate::models::session::{Session, SessionStatus};

    let mut session = if contract {
        Session::new_contract("stage-1")
    } else {
        let mut s = Session::new();
        s.assign_to_stage("stage-1".to_string());
        s
    };
    session.id = id.to_string();
    session.status = SessionStatus::Running;
    save_session(&session, work_dir)
}

#[test]
fn a_writers_heartbeat_reaches_its_own_record() -> Result<()> {
    use crate::fs::session_files::{load_session_exact, record_session_heartbeat_exact};

    let tmp = TempDir::new()?;
    let work_dir = tmp.path();
    save_running_session(work_dir, "stage-session", false)?;
    save_running_session(work_dir, "writer-session", true)?;

    let writer_hb = Heartbeat::new("stage-1".to_string(), "writer-session".to_string())
        .with_context_tokens(90_000)
        .with_transcript_path("/tmp/writer.jsonl");
    write_contract_heartbeat(work_dir, &writer_hb)?;

    let mut watcher = HeartbeatWatcher::new();
    let updates = watcher.poll(work_dir)?;
    assert_eq!(updates.len(), 1);
    let u = &updates[0];
    assert!(record_session_heartbeat_exact(
        work_dir,
        &u.heartbeat.session_id,
        &u.stage_id,
        u.heartbeat.effective_progress_at(),
        u.heartbeat.context_tokens,
        u.heartbeat.transcript_path.clone(),
    )?);

    let writer = load_session_exact(work_dir, "writer-session")?.unwrap();
    assert_eq!(
        (writer.context_tokens, writer.transcript_path.as_deref()),
        (90_000, Some("/tmp/writer.jsonl"))
    );
    let stage = load_session_exact(work_dir, "stage-session")?.unwrap();
    assert_eq!((stage.context_tokens, stage.transcript_path), (0, None));
    Ok(())
}

#[test]
fn watcher_forgets_a_retired_writer_heartbeat() -> Result<()> {
    let tmp = TempDir::new()?;
    let work_dir = tmp.path();
    write_heartbeat(
        work_dir,
        &Heartbeat::new("stage-1".to_string(), "stage-session".to_string()),
    )?;
    let writer_path = write_contract_heartbeat(
        work_dir,
        &Heartbeat::new("stage-1".to_string(), "writer-session".to_string()),
    )?;

    let mut watcher = HeartbeatWatcher::new();
    watcher.poll(work_dir)?;
    watcher.remove_contract("stage-1");
    assert!(watcher.contract_heartbeat("stage-1").is_none());
    assert_eq!(
        watcher
            .get_heartbeat("stage-1")
            .map(|h| h.session_id.as_str()),
        Some("stage-session")
    );

    cleanup_contract_heartbeat(work_dir, "stage-1");
    assert!(!writer_path.exists());
    cleanup_contract_heartbeat(work_dir, "stage-1");
    assert!(heartbeat_path(work_dir, "stage-1").exists());
    Ok(())
}
