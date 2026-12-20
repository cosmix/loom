use std::{
    io::{Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};

use anyhow::{bail, Context, Result};

use super::native_args::{parse_worker, refuse, MessageArgs, StartArgs};
use crate::{
    agy::{agy_efforts, resolve_agy_model, AGY_MODELS},
    codex::{resolve_codex_model, CODEX_EFFORTS},
    native_worker::{
        ids::{
            validate_invocation_id, validate_message_id, validate_unit_id, MAX_BRIEF_BYTES,
            MAX_MESSAGE_BYTES, MAX_PREDECESSORS,
        },
        model::Provider,
    },
    relay::{
        emit::{mode, EnvSnapshot, RelayContext, RelayMode, RelaySink, StdSink},
        RequestKind, WorkerControlPayload,
    },
    utils::sha256_hex,
};

pub(super) struct Site {
    pub mode: RelayMode,
    pub cwd: PathBuf,
}

pub(super) fn run_start(args: StartArgs) -> Result<i32> {
    let relay_mode = mode(&EnvSnapshot::from_process_env());
    let cwd = std::env::current_dir()?;
    start_in(
        args,
        &Site {
            mode: relay_mode,
            cwd,
        },
        &mut std::io::stderr(),
        &mut StdSink::default(),
    )
}

pub(super) fn start_in(
    args: StartArgs,
    site: &Site,
    err: &mut dyn Write,
    sink: &mut dyn RelaySink,
) -> Result<i32> {
    let context = match relay_context(&site.mode, "start") {
        Ok(context) => context,
        Err(reason) => return Ok(refuse(err, "start", &reason)),
    };
    let provider = match args.provider.parse::<Provider>() {
        Ok(provider) => provider,
        Err(error) => return Ok(refuse(err, "start", &error)),
    };
    if let Some(reason) = super::fix_lane::refusal(context, provider)? {
        return Ok(refuse(err, "start", &reason));
    }
    let payload = match start_payload(args, provider) {
        Ok(payload) => payload,
        Err(error) => return Ok(refuse(err, "start", &format!("{error:#}"))),
    };
    relay_request(
        context,
        &site.cwd,
        payload,
        "loom subagents start",
        sink,
        err,
    )
}

/// The model id and effort the provider accepts, or the reason it refuses them.
fn resolve_model(provider: Provider, model: &str, effort: &str) -> Result<String> {
    match provider {
        Provider::Codex => {
            let Some(model) = resolve_codex_model(model) else {
                bail!("unknown --model '{model}'");
            };
            if !CODEX_EFFORTS.contains(&effort) {
                bail!("unknown --effort '{effort}'");
            }
            Ok(model.to_owned())
        }
        Provider::Agy => {
            let Some(family) = resolve_agy_model(model) else {
                bail!(
                    "unknown agy model '{model}'; use one of {}",
                    AGY_MODELS.join(", ")
                );
            };
            if !agy_efforts(family).contains(&effort) {
                bail!(
                    "unknown --effort '{effort}' for {family}; use one of {}",
                    agy_efforts(family).join(", ")
                );
            }
            Ok(family.to_owned())
        }
    }
}

fn start_payload(args: StartArgs, provider: Provider) -> Result<WorkerControlPayload> {
    validate_unit_id(&args.unit).context("invalid --unit-id")?;
    let after = predecessor_units(&args.after, &args.unit)?;
    let model = resolve_model(provider, &args.model, &args.effort)?;
    if !args.brief.is_absolute() {
        bail!("--brief must be an absolute path");
    }
    let meta = std::fs::symlink_metadata(&args.brief).context("cannot read --brief")?;
    if !meta.is_file() {
        bail!("--brief must be a regular file, not a symlink");
    }
    if meta.len() > MAX_BRIEF_BYTES {
        bail!("--brief exceeds {MAX_BRIEF_BYTES} bytes");
    }
    let text = read_text_file(&args.brief, MAX_BRIEF_BYTES).context("invalid --brief")?;
    Ok(WorkerControlPayload::Start {
        unit_id: args.unit,
        brief_path: args.brief,
        brief_sha256: sha256_hex(text.as_bytes()),
        model,
        effort: args.effort,
        after,
        provider,
    })
}

/// The selectors named by `--after`, forwarded verbatim in the order given. Only what the
/// arguments alone decide is refused here; the daemon judges each predecessor against the
/// stage's records, including whether its prefix names the unit's provider.
fn predecessor_units(values: &[String], unit: &str) -> Result<Vec<String>> {
    if values.len() > MAX_PREDECESSORS {
        bail!("at most {MAX_PREDECESSORS} --after predecessors may be named");
    }
    let mut selectors: Vec<String> = Vec::with_capacity(values.len());
    for value in values {
        let Ok((_, predecessor)) = parse_worker(value) else {
            bail!("--after must be codex:<unit-id> or agy:<unit-id>, got '{value}'");
        };
        if selectors.contains(value) {
            bail!("--after {value} is given twice");
        }
        if predecessor == unit {
            bail!("--after {value} names the unit being started");
        }
        selectors.push(value.clone());
    }
    Ok(selectors)
}

pub(super) fn relay_context<'a>(
    mode: &'a RelayMode,
    command: &str,
) -> Result<&'a RelayContext, String> {
    match mode {
        RelayMode::Relay(context) => Ok(context),
        RelayMode::Operator => Err(format!("{command} runs only inside a stage session")),
        RelayMode::NoScratch => Err(
            "this session cannot relay (no LOOM_SCRATCH_DIR); start it from a stage session".into(),
        ),
    }
}

pub(super) fn relay_request(
    context: &RelayContext,
    cwd: &Path,
    payload: WorkerControlPayload,
    what: &str,
    sink: &mut dyn RelaySink,
    err: &mut dyn Write,
) -> Result<i32> {
    let command = what.strip_prefix("loom subagents ").unwrap_or(what);
    // SAFETY: `getuid` has no preconditions and cannot fail.
    let uid = unsafe { libc::getuid() };
    if let Err(error) = context.check(
        RequestKind::WorkerControl,
        context.stage_id.as_deref(),
        cwd,
        uid,
    ) {
        return Ok(refuse(err, command, &format!("{error:#}")));
    }
    let line = match context.emit(
        RequestKind::WorkerControl,
        serde_json::to_value(&payload)?,
        what,
        false,
        sink,
    ) {
        Ok(line) => line,
        Err(error) => return Ok(refuse(err, command, &format!("{error:#}"))),
    };
    // A failed hint must never strand an already emitted ticket.
    let _ = writeln!(
        err,
        "Wait for it in your NEXT Bash call: loom request status {} --wait 90",
        line.id
    );
    Ok(0)
}

pub(super) fn run_message(args: MessageArgs) -> Result<i32> {
    let site = Site {
        mode: mode(&EnvSnapshot::from_process_env()),
        cwd: std::env::current_dir()?,
    };
    message_in(args, &site, &mut std::io::stderr(), &mut StdSink::default())
}

pub(super) fn message_in(
    args: MessageArgs,
    site: &Site,
    err: &mut dyn Write,
    sink: &mut dyn RelaySink,
) -> Result<i32> {
    let context = match relay_context(&site.mode, "message") {
        Ok(context) => context,
        Err(reason) => return Ok(refuse(err, "message", &reason)),
    };
    let payload = match message_payload(args) {
        Ok(payload) => payload,
        Err(error) => return Ok(refuse(err, "message", &format!("{error:#}"))),
    };
    relay_request(
        context,
        &site.cwd,
        payload,
        "loom subagents message",
        sink,
        err,
    )
}

fn message_payload(args: MessageArgs) -> Result<WorkerControlPayload> {
    let (provider, unit_id) = parse_worker(&args.worker).map_err(anyhow::Error::msg)?;
    validate_invocation_id(&args.invocation).context("invalid --invocation")?;
    validate_message_id(&args.message_id).context("invalid --message-id")?;
    let text = match (args.text, args.file) {
        (Some(text), None) => text,
        (None, Some(path)) => {
            read_text_file(&path, MAX_MESSAGE_BYTES as u64).context("invalid --file")?
        }
        _ => bail!("supply exactly one of --text and --file"),
    };
    if text.is_empty() || text.len() > MAX_MESSAGE_BYTES {
        bail!("--text/--file must contain 1 to {MAX_MESSAGE_BYTES} bytes");
    }
    Ok(WorkerControlPayload::Message {
        unit_id,
        invocation_id: args.invocation,
        message_id: args.message_id,
        delivery: args.delivery.into(),
        text,
        provider,
    })
}

fn read_text_file(path: &Path, max: u64) -> Result<String> {
    // O_NONBLOCK keeps `open` from waiting on a FIFO writer; the regular-file
    // check below then refuses anything but a file.
    let file = std::fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)?;
    if !file.metadata()?.is_file() {
        bail!("must be a regular file");
    }
    let mut bytes = Vec::new();
    file.take(max + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > max {
        bail!("exceeds {max} bytes");
    }
    String::from_utf8(bytes).context("must contain UTF-8 text")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codex::CODEX_IMPLEMENTER_MODEL_ASTRA;

    fn args(brief: PathBuf, model: &str) -> StartArgs {
        StartArgs {
            provider: "codex".into(),
            unit: "unit".into(),
            brief,
            model: model.into(),
            effort: "high".into(),
            after: Vec::new(),
        }
    }

    fn model_of(model: &str) -> Result<String> {
        let dir = tempfile::tempdir().unwrap();
        let brief = dir.path().join("brief.md");
        std::fs::write(&brief, "brief").unwrap();
        match start_payload(args(brief, model), Provider::Codex)? {
            WorkerControlPayload::Start { model, .. } => Ok(model),
            other => panic!("not a start payload: {other:?}"),
        }
    }

    #[test]
    fn a_superseded_model_id_starts_with_the_current_model() {
        assert_eq!(
            model_of("gpt-0.1-astra").unwrap(),
            CODEX_IMPLEMENTER_MODEL_ASTRA
        );
        assert_eq!(
            model_of(CODEX_IMPLEMENTER_MODEL_ASTRA).unwrap(),
            CODEX_IMPLEMENTER_MODEL_ASTRA
        );
    }

    #[test]
    fn an_id_that_does_not_resolve_is_refused() {
        for id in ["gpt-0.1-nova", "gpt-999-astra"] {
            let error = model_of(id).unwrap_err().to_string();
            assert!(error.contains("unknown --model"), "{error}");
        }
    }
}
