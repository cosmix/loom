//! The agy lane's run loop against a scripted process with the owner
//! thread's semantics: the deadline and a stop end the run on their own.

use std::cell::{Cell, RefCell};
use std::time::{Duration, Instant};

use clap::{CommandFactory, Parser};
use serial_test::serial;

use super::agy::{ask_with, reply, ASK_AGY_EFFORT};
use super::AskArgs;
use crate::agy::print::{
    AgyRunEnd, AgyUsage, PrintEnd, PrintOutcome, PrintRequest, PrintStatus, PrintStop,
};
use crate::agy::AGY_NOT_SIGNED_IN;
use crate::pressure::agy_review::{AgyProcess, AgySpawn};

fn outcome(status: PrintStatus, response: &str) -> PrintOutcome {
    PrintOutcome {
        status,
        response: response.to_owned(),
        usage: AgyUsage {
            input_tokens: 1000,
            output_tokens: 50,
            thinking_tokens: 20,
            cache_read_tokens: 400,
            total_tokens: 1050,
        },
        finished_reason: None,
        error: None,
        duration_secs: 1.5,
    }
}

/// What the next spawn does, and what the last one saw.
struct Script {
    /// The outcome to finish with at once; `None` never finishes.
    finish: Option<PrintOutcome>,
    spawn_error: Option<String>,
    spawns: usize,
    request: Option<PrintRequest>,
    cwd_entries: usize,
    stop: Option<PrintStop>,
}

thread_local! {
    static SCRIPT: RefCell<Script> = const { RefCell::new(Script {
        finish: None,
        spawn_error: None,
        spawns: 0,
        request: None,
        cwd_entries: usize::MAX,
        stop: None,
    }) };
}

struct ScriptedAgy {
    finish: Option<PrintOutcome>,
    stop: PrintStop,
    timeout: Duration,
    deadline: Instant,
}

impl AgyProcess for ScriptedAgy {
    fn is_finished(&self) -> bool {
        self.finish.is_some() || self.stop.is_stopped() || Instant::now() >= self.deadline
    }

    fn wait(self: Box<Self>) -> PrintEnd {
        while !self.is_finished() {
            std::thread::sleep(Duration::from_millis(10));
        }
        if self.stop.is_stopped() {
            return AgyRunEnd::Stopped;
        }
        match self.finish {
            Some(done) => AgyRunEnd::Exited(Ok(done)),
            None => AgyRunEnd::TimedOut {
                after: self.timeout,
            },
        }
    }
}

fn scripted_spawn(request: &PrintRequest, stop: &PrintStop) -> anyhow::Result<Box<dyn AgyProcess>> {
    SCRIPT.with(|script| {
        let mut script = script.borrow_mut();
        script.spawns += 1;
        script.cwd_entries = std::fs::read_dir(&request.cwd).map_or(usize::MAX, Iterator::count);
        script.request = Some(request.clone());
        script.stop = Some(stop.clone());
        if let Some(error) = &script.spawn_error {
            anyhow::bail!("{error}");
        }
        Ok(Box::new(ScriptedAgy {
            finish: script.finish.clone(),
            stop: stop.clone(),
            timeout: request.timeout,
            deadline: Instant::now() + request.timeout,
        }) as Box<dyn AgyProcess>)
    })
}

fn script(finish: Option<PrintOutcome>, spawn_error: Option<&str>) {
    SCRIPT.with(|script| {
        *script.borrow_mut() = Script {
            finish,
            spawn_error: spawn_error.map(str::to_owned),
            spawns: 0,
            request: None,
            cwd_entries: usize::MAX,
            stop: None,
        };
    });
}

fn spawns() -> usize {
    SCRIPT.with(|script| script.borrow().spawns)
}

const SPAWN: AgySpawn = scripted_spawn;

fn run(
    interrupted: &dyn Fn() -> bool,
    payload: String,
    timeout: Duration,
) -> anyhow::Result<super::WorkerReply> {
    ask_with(SPAWN, interrupted, payload, "gemini-4-neon", timeout)
}

#[test]
fn reply_maps_tokens_errors_and_empty_answers() {
    let ok = reply(&outcome(PrintStatus::Success, "answer")).unwrap();
    assert_eq!((ok.input_tokens, ok.cache_read_tokens), (600, 400));
    assert_eq!((ok.cache_write_tokens, ok.output_tokens), (0, 50));

    let mut failed = outcome(PrintStatus::Error, "");
    failed.finished_reason = Some("quota".into());
    assert!(format!("{:#}", reply(&failed).unwrap_err()).contains("agy failed: quota"));
    failed.finished_reason = None;
    assert!(format!("{:#}", reply(&failed).unwrap_err()).contains("no reason given"));

    let empty = reply(&outcome(PrintStatus::Success, " \u{7}\n")).unwrap_err();
    assert!(
        format!("{empty:#}").contains("no agent message"),
        "{empty:#}"
    );
}

#[test]
fn an_oversized_payload_is_refused_before_any_spawn() {
    script(Some(outcome(PrintStatus::Success, "x")), None);
    let payload = "a".repeat(crate::agy::print::AGY_PROMPT_MAX_BYTES + 1);
    let error = run(&|| false, payload, Duration::from_secs(1)).unwrap_err();
    assert!(format!("{error:#}").contains("180000"), "{error:#}");
    assert_eq!(spawns(), 0);
}

#[test]
fn ask_with_sends_the_requested_model_at_the_fixed_effort() {
    script(Some(outcome(PrintStatus::Success, "answer")), None);
    let reply = run(&|| false, "payload".into(), Duration::from_secs(5)).unwrap();
    assert_eq!(reply.answer, "answer");
    SCRIPT.with(|script| {
        let script = script.borrow();
        let request = script.request.as_ref().expect("a request was made");
        assert_eq!(request.model, "gemini-4-neon");
        assert_eq!(request.effort, ASK_AGY_EFFORT);
        assert_eq!(request.effort, "low");
        assert!(!request.writable);
        assert!(request.extra_env.is_empty());
        assert_eq!(request.prompt, "payload");
        assert_eq!(script.cwd_entries, 0, "cwd must exist and be empty");
    });
}

/// macOS refuses a worktree that is not canonical, and its temp directory is a link
/// (`/var` to `/private/var`); a linked TMPDIR stands in for it here.
#[test]
#[serial]
fn ask_runs_in_the_canonical_form_of_its_scratch_directory() {
    let base = tempfile::tempdir().unwrap();
    let base_path = base.path().canonicalize().unwrap();
    let (real, link) = (base_path.join("real"), base_path.join("link"));
    std::fs::create_dir(&real).unwrap();
    std::os::unix::fs::symlink(&real, &link).unwrap();
    script(Some(outcome(PrintStatus::Success, "answer")), None);
    let saved = std::env::var_os("TMPDIR");
    std::env::set_var("TMPDIR", &link);
    let result = run(&|| false, "payload".into(), Duration::from_secs(5));
    match saved {
        Some(value) => std::env::set_var("TMPDIR", value),
        None => std::env::remove_var("TMPDIR"),
    }
    result.unwrap();
    let cwd = SCRIPT.with(|script| script.borrow().request.clone().unwrap().cwd);
    assert!(cwd.starts_with(&real), "{cwd:?} is not under {real:?}");
}

#[test]
fn ask_deadline_does_not_depend_on_polling() {
    script(None, None);
    let started = Instant::now();
    let error = run(&|| false, "p".into(), Duration::from_secs(1)).unwrap_err();
    assert!(started.elapsed() < Duration::from_secs(3));
    assert_eq!(format!("{error:#}"), "worker timed out after 1 s");
}

#[test]
fn ask_interrupt_stops_the_run() {
    script(None, None);
    let polls = Cell::new(0);
    let interrupted = || {
        polls.set(polls.get() + 1);
        polls.get() > 2
    };
    let error = run(&interrupted, "p".into(), Duration::from_secs(30)).unwrap_err();
    assert_eq!(format!("{error:#}"), "interrupted");
    assert_ne!(format!("{error:#}"), "worker timed out after 30 s");
    let stopped = SCRIPT.with(|script| script.borrow().stop.as_ref().map(PrintStop::is_stopped));
    assert_eq!(stopped, Some(true));
}

#[test]
fn ask_interrupt_before_spawn_never_spawns() {
    script(Some(outcome(PrintStatus::Success, "x")), None);
    let error = run(&|| true, "p".into(), Duration::from_secs(1)).unwrap_err();
    assert_eq!(format!("{error:#}"), "interrupted");
    assert_eq!(spawns(), 0);
}

#[test]
fn ask_interrupt_after_completion_returns_the_reply() {
    script(Some(outcome(PrintStatus::Success, "answer")), None);
    let calls = Cell::new(0);
    let interrupted = || {
        calls.set(calls.get() + 1);
        calls.get() > 1
    };
    let reply = run(&interrupted, "p".into(), Duration::from_secs(5)).unwrap();
    assert_eq!(reply.answer, "answer");
}

#[test]
#[serial]
fn ask_not_signed_in_in_a_session_is_explained() {
    script(None, Some(AGY_NOT_SIGNED_IN));
    let saved = std::env::var_os("LOOM_SESSION_ID");
    let stage = std::env::var_os("LOOM_STAGE_ID");
    std::env::remove_var("LOOM_STAGE_ID");
    std::env::set_var("LOOM_SESSION_ID", "session-1");
    let explained = run(&|| false, "p".into(), Duration::from_secs(1)).unwrap_err();
    std::env::set_var("LOOM_SESSION_ID", "  ");
    let plain = run(&|| false, "p".into(), Duration::from_secs(1)).unwrap_err();
    match saved {
        Some(value) => std::env::set_var("LOOM_SESSION_ID", value),
        None => std::env::remove_var("LOOM_SESSION_ID"),
    }
    if let Some(value) = stage {
        std::env::set_var("LOOM_STAGE_ID", value);
    }
    assert!(
        format!("{explained:#}").ends_with(" (loom sessions cannot read loom's agy login)"),
        "{explained:#}"
    );
    assert!(!format!("{plain:#}").contains("loom sessions"), "{plain:#}");
}

#[test]
fn the_backend_flag_accepts_agy_and_the_model_help_names_the_default() {
    let args =
        AskArgs::try_parse_from(["ask", "--question", "q", "--paths", "a", "--backend", "agy"])
            .expect("parse");
    assert_eq!(args.backend, super::Backend::Agy);
    let command = AskArgs::command();
    let help = command
        .get_arguments()
        .find(|argument| argument.get_id() == "model")
        .and_then(|argument| argument.get_help())
        .map(ToString::to_string)
        .unwrap_or_default();
    assert!(help.contains("gemini-helium"), "{help}");
}
