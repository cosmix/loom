//! Raw-byte grammar for commands the hook may explicitly allow.

use std::collections::HashMap;
use std::sync::LazyLock;

use regex::Regex;

use crate::units::{queue::is_unit_id, request::check_refusal};

const TRAILING_REDIRECT: &str = " 2>&1";
/// The one flag that may be given more than once; every value is kept in order.
const REPEATABLE_FLAG: &str = "--check";
const START_FLAGS: &[&str] = &["--unit-id", "--brief", REPEATABLE_FLAG];
/// The flags of `start` that take no value.
const BARE_FLAGS: &[&str] = &["--mechanical"];
const MESSAGE_FLAGS: &[&str] = &[
    "--worker",
    "--invocation",
    "--delivery",
    "--message-id",
    "--text",
    "--file",
];
const CANCEL_FLAGS: &[&str] = &["--worker", "--invocation", "--reason"];

#[derive(Clone, Copy)]
struct Value<'a> {
    text: &'a str,
    quoted: bool,
}

impl<'a> Value<'a> {
    /// A value as the `FLAG` pattern matched it: one bare word, or one quoted string.
    fn from_word(word: &'a str) -> Self {
        let quoted = word.starts_with(['\'', '"']);
        let text = if quoted {
            &word[1..word.len() - 1]
        } else {
            word
        };
        Value { text, quoted }
    }
}

type Flags<'a> = HashMap<&'a str, Value<'a>>;

/// The flags given at most once, and the values of [`REPEATABLE_FLAG`] in the order given.
type Parsed<'a> = (Flags<'a>, Vec<Value<'a>>);

pub(super) fn pin(raw: &str, binary: &str) -> Result<String, String> {
    if raw.contains(['\n', '\r', '\0']) {
        return Err("newline, carriage return and NUL bytes are not allowed".into());
    }
    if raw.len() > 8192 {
        return Err("the command exceeds 8192 bytes".into());
    }
    let body = raw
        .strip_prefix("loom")
        .or_else(|| raw.strip_prefix(binary))
        .and_then(|rest| rest.strip_prefix(" subagents "))
        .ok_or("the command must begin with loom subagents, unquoted, one space between words")?;
    let verb = body.split(' ').next().unwrap_or("");
    let allowed = match verb {
        "start" => START_FLAGS,
        "message" => MESSAGE_FLAGS,
        "cancel" => CANCEL_FLAGS,
        _ => return Err("the verb must be start, message or cancel".into()),
    };
    let (flags, checks) = parse_flags(&body[verb.len()..], verb, allowed)?;
    match verb {
        "start" => {
            validate_start(&flags)?;
            validate_checks(&checks)?;
        }
        "message" => validate_message(&flags)?,
        _ => {
            need_worker_and_invocation(&flags)?;
            need(&flags, "--reason")?;
        }
    }
    Ok(format!("{binary} subagents {body}"))
}

fn parse_flags<'a>(mut rest: &'a str, verb: &str, allowed: &[&str]) -> Result<Parsed<'a>, String> {
    static FLAG: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r#"^ (--[a-z][a-z-]*) ([A-Za-z0-9._/@%+=:,][A-Za-z0-9._/@%+=:,-]*|'[^']*'|"[^"$\x60\\!]*")( |$)"#,
        )
        .unwrap()
    });
    let mut flags = Flags::new();
    let mut repeated = Vec::new();
    loop {
        if let Some((flag, tail)) = split_bare_flag(rest, verb) {
            insert_once(&mut flags, flag, Value::from_word(""))?;
            rest = tail;
            continue;
        }
        let Some(captures) = FLAG.captures(rest) else {
            break;
        };
        let flag = captures.get(1).unwrap().as_str();
        let value = captures.get(2).unwrap();
        rest = &rest[value.end()..];
        if verb == "cancel" && flag == "--stage" {
            return Err(
                "--stage is the operator form of cancel; a stage session names --invocation".into(),
            );
        }
        if !allowed.contains(&flag) {
            return Err(format!("unknown flag {flag} for loom subagents {verb}"));
        }
        let value = Value::from_word(value.as_str());
        if flag == REPEATABLE_FLAG {
            repeated.push(value);
        } else {
            insert_once(&mut flags, flag, value)?;
        }
    }
    if rest.is_empty() || rest == TRAILING_REDIRECT {
        Ok((flags, repeated))
    } else {
        Err(format!(
            "only --flag value pairs and one trailing 2>&1 may follow loom subagents {verb}: no pipes, separators, redirections, substitutions, unquoted variables or expansion characters in double quotes"
        ))
    }
}

/// The bare flag at the start of `rest` and the text after it, which is empty
/// or starts with a space. Only `start` has bare flags.
fn split_bare_flag<'a>(rest: &'a str, verb: &str) -> Option<(&'static str, &'a str)> {
    if verb != "start" {
        return None;
    }
    let body = rest.strip_prefix(' ')?;
    BARE_FLAGS.iter().find_map(|flag| {
        let tail = body.strip_prefix(flag)?;
        (tail.is_empty() || tail.starts_with(' ')).then_some((*flag, tail))
    })
}

fn insert_once<'a>(flags: &mut Flags<'a>, flag: &'a str, value: Value<'a>) -> Result<(), String> {
    if flags.insert(flag, value).is_some() {
        return Err(format!("flag {flag} given twice"));
    }
    Ok(())
}

pub(super) fn word_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"._/@%+=:,-".contains(&byte)
}

fn need<'a>(flags: &Flags<'a>, flag: &str) -> Result<Value<'a>, String> {
    flags
        .get(flag)
        .copied()
        .ok_or_else(|| format!("missing {flag}"))
}

fn need_word(
    flags: &Flags<'_>,
    flag: &str,
    what: &str,
    valid: impl FnOnce(&str) -> bool,
) -> Result<(), String> {
    let value = need(flags, flag)?;
    if !value.quoted && valid(value.text) {
        Ok(())
    } else {
        Err(format!("{flag} must be {what}"))
    }
}

fn need_path(flags: &Flags<'_>, flag: &str) -> Result<(), String> {
    let value = need(flags, flag)?.text;
    if value.starts_with('/') && !value.split('/').any(|part| part == "..") {
        Ok(())
    } else {
        Err(format!(
            "{flag} must be an absolute path without a .. component"
        ))
    }
}

fn is_identifier(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value.as_bytes()[0].is_ascii_alphanumeric()
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b"_-".contains(&byte))
}

/// A native worker selector: `codex:<unit-id>` or `agy:<unit-id>`.
fn is_native_worker(value: &str) -> bool {
    ["codex:", "agy:"]
        .iter()
        .any(|prefix| value.strip_prefix(prefix).is_some_and(is_identifier))
}

fn need_worker_and_invocation(flags: &Flags<'_>) -> Result<(), String> {
    need_word(
        flags,
        "--worker",
        "codex:<unit-id> or agy:<unit-id>",
        is_native_worker,
    )?;
    need_word(
        flags,
        "--invocation",
        "inv- and 32 lowercase hex digits",
        |value| {
            value
                .strip_prefix("inv-")
                .is_some_and(|id| crate::validation::lower_hex(id, &[32]))
        },
    )
}

fn validate_start(flags: &Flags<'_>) -> Result<(), String> {
    need_word(
        flags,
        "--unit-id",
        "a unit id (lower-case letters, digits and -, at most 64)",
        is_unit_id,
    )?;
    need_path(flags, "--brief")
}

fn validate_checks(checks: &[Value<'_>]) -> Result<(), String> {
    let commands: Vec<&str> = checks.iter().map(|check| check.text).collect();
    check_refusal(&commands).map_or(Ok(()), Err)
}

fn validate_message(flags: &Flags<'_>) -> Result<(), String> {
    need_worker_and_invocation(flags)?;
    need_word(flags, "--delivery", "steer or next-turn", |delivery| {
        matches!(delivery, "steer" | "next-turn")
    })?;
    need_word(
        flags,
        "--message-id",
        "a message id (letters, digits, _ and -, at most 64)",
        is_identifier,
    )?;
    match (flags.get("--text"), flags.contains_key("--file")) {
        (None, false) => Err("one of --text or --file is required".into()),
        (Some(_), true) => Err("--text and --file cannot be given together".into()),
        (None, true) => need_path(flags, "--file"),
        // The raw command's 8192-byte cap also bounds the text value.
        (Some(_), false) => Ok(()),
    }
}
