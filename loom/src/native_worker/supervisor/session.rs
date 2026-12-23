//! The supervisor loop of one worker: feeds provider frames, control requests
//! and timers to the provider's reducer and applies its actions.

use std::collections::VecDeque;
use std::path::Path;
use std::time::{Duration, Instant};

use anyhow::{anyhow, Context, Result};

use super::control::{ControlEvent, ControlPoller};
use super::driver::{process_name, Driver};
use super::Clock;
use crate::native_worker::acp::{AcpConfig, AcpMachine};
use crate::native_worker::machine::{
    Action, Input, Machine, MachineConfig, HANDOFF_TURN_SECS, STARTUP_DEADLINE_SECS,
};
use crate::native_worker::model::{
    NativeEvent, NativeManifest, Outcome, Provider, INTERRUPT_GRACE_SECS, MAX_BRIEF_BYTES,
    PROGRESS_EVENT_INTERVAL_SECS,
};
use crate::native_worker::protocol::frame::{classify, FrameError, Transport};
use crate::native_worker::protocol::wire::SandboxMode;
use crate::native_worker::store::{self, EventLog};
use crate::native_worker::{prompt, store_io};

const CONTROL_POLL: Duration = Duration::from_millis(100);
const RECV_TIMEOUT: Duration = Duration::from_millis(200);
const STARTUP: Duration = Duration::from_secs(STARTUP_DEADLINE_SECS);
const GRACE: Duration = Duration::from_secs(INTERRUPT_GRACE_SECS);
const HANDOFF: Duration = Duration::from_secs(HANDOFF_TURN_SECS);
const PROGRESS_INTERVAL: Duration = Duration::from_secs(PROGRESS_EVENT_INTERVAL_SECS);

pub(super) struct Session<'a, T: Transport> {
    dir: &'a Path,
    transport: &'a mut T,
    clock: &'a dyn Clock,
    driver: Driver,
    /// The provider process, as log texts name it.
    process: &'static str,
    log: EventLog,
    control: ControlPoller,
    deadline: Duration,
    deadline_at: Option<Instant>,
    startup_at: Option<Instant>,
    grace_at: Option<Instant>,
    handoff_at: Option<Instant>,
    last_poll: Option<Instant>,
    last_event: Instant,
    teardown: Option<(Outcome, String)>,
}

/// The reducer for `manifest`'s provider. `sandbox` is used only by Codex:
/// `thread/start` and `turn/start` carry it.
fn driver_for(manifest: &NativeManifest, brief: &str, sandbox: SandboxMode) -> Driver {
    let client_version = env!("CARGO_PKG_VERSION").to_string();
    match manifest.provider {
        Provider::Codex => Driver::Codex(Machine::new(MachineConfig {
            cwd: manifest.workspace_root.clone(),
            model: manifest.model.clone(),
            effort: manifest.effort.clone(),
            task_text: prompt::task_text(&manifest.brief_path, brief),
            client_version,
            sandbox,
        })),
        Provider::Agy => Driver::Agy(AcpMachine::new(AcpConfig {
            cwd: manifest.workspace_root.clone(),
            model: manifest.model.clone(),
            effort: manifest.effort.clone(),
            task_text: prompt::agy_task_text(&manifest.brief_path, brief),
            client_version,
            subagents: manifest.subagents,
        })),
    }
}

impl<'a, T: Transport> Session<'a, T> {
    pub(super) fn new(
        dir: &'a Path,
        transport: &'a mut T,
        clock: &'a dyn Clock,
        sandbox: SandboxMode,
    ) -> Result<Self> {
        let manifest = store::read_manifest(dir).context("manifest.json")?;
        let brief = store_io::read_regular(dir, "brief.md", MAX_BRIEF_BYTES)
            .context("brief.md")?
            .ok_or_else(|| anyhow!("brief.md is missing"))?;
        let brief = String::from_utf8(brief).context("brief.md is not UTF-8")?;
        Ok(Self {
            dir,
            transport,
            clock,
            driver: driver_for(&manifest, &brief, sandbox),
            process: process_name(manifest.provider),
            log: EventLog::open(dir).context("events.jsonl")?,
            control: ControlPoller::new(dir),
            deadline: Duration::from_secs(manifest.deadline_secs),
            deadline_at: None,
            startup_at: None,
            grace_at: None,
            handoff_at: None,
            last_poll: None,
            last_event: clock.now(),
            teardown: None,
        })
    }

    pub(super) fn run(mut self) -> Result<(Outcome, String)> {
        let start = self.last_event;
        self.feed(Input::Start, start)?;
        while !self.driver.is_finished() {
            self.iteration()?;
        }
        self.teardown
            .ok_or_else(|| anyhow!("the reducer finished without a teardown"))
    }

    /// One pass; reads the clock exactly once and uses that reading throughout.
    fn iteration(&mut self) -> Result<()> {
        let now = self.clock.now();
        if self.last_poll.is_none_or(|at| now >= at + CONTROL_POLL) {
            self.last_poll = Some(now);
            self.poll_control(now)?;
        }
        // Checked before the receive: a handshake frame that arrives after expiry loses.
        if self.startup_at.is_some_and(|at| now >= at) {
            self.startup_at = None;
            self.feed(Input::StartupDeadline, now)?;
        }
        if self.driver.is_finished() {
            return Ok(());
        }
        let arrived = self.receive(now)?;
        if self.deadline_at.is_some_and(|at| now >= at) {
            self.deadline_at = None;
            self.feed(Input::Deadline, now)?;
        }
        if self.grace_at.is_some_and(|at| now >= at) {
            self.grace_at = None;
            self.feed(Input::GraceElapsed, now)?;
        }
        if self.handoff_at.is_some_and(|at| now >= at) {
            self.handoff_at = None;
            self.feed(Input::HandoffElapsed, now)?;
        }
        let quiet = now.saturating_duration_since(self.last_event);
        if arrived && !self.driver.is_finished() && quiet >= PROGRESS_INTERVAL {
            self.persist(NativeEvent::Progress, now)?;
        }
        Ok(())
    }

    fn poll_control(&mut self, now: Instant) -> Result<()> {
        let (events, error) = self.control.poll();
        if let Some(error) = error {
            eprintln!("control: {error}");
        }
        for event in events {
            let input = match event {
                ControlEvent::Cancel(cancel) => Input::Cancel {
                    reason: cancel.reason,
                },
                ControlEvent::Message(message) => Input::Control(message),
            };
            self.feed(input, now)?;
        }
        Ok(())
    }

    /// Feeds at most one provider frame; true when a frame arrived.
    fn receive(&mut self, now: Instant) -> Result<bool> {
        match self.transport.recv(RECV_TIMEOUT) {
            Ok(Some(frame)) => {
                if let Ok(incoming) = classify(frame) {
                    self.feed(Input::Frame(incoming), now)?;
                }
                Ok(true)
            }
            Ok(None) | Err(FrameError::Oversized | FrameError::Malformed(_)) => Ok(false),
            Err(FrameError::Eof | FrameError::Io(_)) => {
                self.feed(Input::TransportClosed, now)?;
                Ok(false)
            }
        }
    }

    fn feed(&mut self, input: Input, now: Instant) -> Result<()> {
        let mut inputs = VecDeque::from([input]);
        while let Some(input) = inputs.pop_front() {
            for action in self.driver.step(input) {
                self.apply(action, now, &mut inputs)?;
            }
        }
        Ok(())
    }

    fn apply(&mut self, action: Action, now: Instant, inputs: &mut VecDeque<Input>) -> Result<()> {
        match action {
            Action::Send(frame) => {
                if let Err(error) = self.transport.send(&frame) {
                    eprintln!("send to {} failed: {error}", self.process);
                    inputs.push_back(Input::TransportClosed);
                }
            }
            Action::Persist(event) => self.persist(event, now)?,
            Action::StoreReport { text, complete } => {
                let info = store::write_report(self.dir, &text).context("report.md")?;
                let (bytes, sha256) = (info.bytes, info.sha256);
                let event = NativeEvent::ReportStored {
                    bytes,
                    sha256,
                    complete,
                };
                self.persist(event, now)?;
            }
            Action::ArmStartupDeadline => self.startup_at = Some(now + STARTUP),
            Action::ArmDeadline => {
                self.startup_at = None;
                self.deadline_at = Some(now + self.deadline);
            }
            Action::ArmGrace => self.grace_at = Some(now + GRACE),
            Action::ArmHandoff => self.handoff_at = Some(now + HANDOFF),
            Action::Teardown { outcome, reason } => self.teardown = Some((outcome, reason)),
        }
        Ok(())
    }

    fn persist(&mut self, event: NativeEvent, now: Instant) -> Result<()> {
        self.log.append(event).context("events.jsonl append")?;
        self.last_event = now;
        Ok(())
    }
}
