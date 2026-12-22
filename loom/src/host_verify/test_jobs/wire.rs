//! The files a worker and the daemon exchange in a stage's request directory:
//! their names, the request's shape and the bounds both sides check.

use std::borrow::Cow;
use std::path::{Component, Path};

use serde::{Deserialize, Serialize};

use crate::parser::shell_lex::Word;
use crate::plan::schema::validation::acceptance_command::check_timeout_secs;
use crate::testrun::command::{shell_quote, shell_word};
use crate::utils::sha256_hex;
use crate::validation::lower_hex;
use crate::verify::criteria::DEFAULT_COMMAND_TIMEOUT;

pub(crate) const MAX_REQUEST_BYTES: usize = 64 * 1024;
pub(crate) const MAX_ARGV_WORDS: usize = 256;
pub(crate) const MAX_WORD_BYTES: usize = 8 * 1024;
pub(crate) const DEFAULT_TIMEOUT_SECS: u64 = DEFAULT_COMMAND_TIMEOUT.as_secs();
/// `verification/<stage>/tests/claims/<request id>` holds the job id.
pub(crate) const CLAIMS_DIR: &str = "claims";
/// Test jobs of one stage that may be queued or running at once.
pub(crate) const MAX_LIVE_TEST_JOBS: usize = 12;

/// The words `sh` or `bash` reads as syntax at the start of a command that
/// [`shell_word`] leaves unquoted.
const RESERVED_WORDS: &[&str] = &[
    "case", "coproc", "do", "done", "elif", "else", "esac", "fi", "for", "function", "if", "in",
    "select", "then", "time", "until", "while",
];
const REQUEST_SUFFIX: &str = ".request.json";
const ID_HEX_DIGITS: usize = 32;

/// `<id>.request.json`: the command a worker asks for. It names no stage and
/// no session; the directory it lies in does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct RequestFile {
    pub(crate) argv: Vec<String>,
    /// Relative to the worktree root; empty is the root itself.
    pub(crate) dir: String,
    pub(crate) timeout_secs: Option<u64>,
}

/// `<id>.claimed.json`: the job that runs a request.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct ClaimNote {
    pub(crate) stage_id: String,
    pub(crate) job_id: String,
}

pub(crate) fn request_name(id: &str) -> String {
    format!("{id}{REQUEST_SUFFIX}")
}

pub(crate) fn claimed_name(id: &str) -> String {
    format!("{id}.claimed.json")
}

pub(crate) fn result_name(id: &str) -> String {
    format!("{id}.result.json")
}

pub(crate) fn log_name(id: &str) -> String {
    format!("{id}.log")
}

/// The marker of a call that ended while its job was pending.
pub(crate) fn pending_name(digest: &str) -> String {
    format!("{digest}.pending")
}

/// The id of `<32 lowercase hex>.request.json`; `None` for any other name.
pub(crate) fn request_id_of(name: &str) -> Option<&str> {
    name.strip_suffix(REQUEST_SUFFIX)
        .filter(|id| lower_hex(id, &[ID_HEX_DIGITS]))
}

/// `argv` as one shell line in which every word stays the word it was.
pub(crate) fn command_line(argv: &[String]) -> String {
    let words: Vec<Cow<'_, str>> = argv
        .iter()
        .enumerate()
        .map(|(index, word)| match index {
            0 if read_as_syntax(word) => Cow::Owned(shell_quote(word)),
            _ => shell_word(word),
        })
        .collect();
    words.join(" ")
}

/// Whether the shell reads a bare `word` at the start of a command as an assignment (`NAME=`,
/// `NAME+=`) or as a reserved word, and so runs something else than a program of that name.
fn read_as_syntax(word: &str) -> bool {
    let assignment = Word {
        raw: word.replacen("+=", "=", 1),
        ..Word::default()
    };
    assignment.assignment_name().is_some() || RESERVED_WORDS.contains(&word)
}

/// Names a command, its directory and its timeout. No field holds a NUL
/// ([`check_request`]), so the separators keep two requests apart.
pub(crate) fn command_digest(file: &RequestFile) -> String {
    let mut bytes = file.dir.clone().into_bytes();
    bytes.push(0);
    for word in &file.argv {
        bytes.extend_from_slice(word.as_bytes());
        bytes.push(0);
    }
    if let Some(secs) = file.timeout_secs {
        bytes.extend_from_slice(secs.to_string().as_bytes());
    }
    let mut digest = sha256_hex(&bytes);
    digest.truncate(ID_HEX_DIGITS);
    digest
}

pub(crate) fn check_request(file: &RequestFile) -> Result<(), String> {
    match file.argv.first() {
        None => return Err("the request names no command".to_string()),
        Some(program) if program.is_empty() => {
            return Err("the command's first word is empty".to_string())
        }
        Some(_) => {}
    }
    if file.argv.len() > MAX_ARGV_WORDS {
        return Err(format!(
            "the command has {} words, more than {MAX_ARGV_WORDS}",
            file.argv.len()
        ));
    }
    for (index, word) in file.argv.iter().enumerate() {
        if word.len() > MAX_WORD_BYTES {
            return Err(format!(
                "word {index} of the command exceeds {MAX_WORD_BYTES} bytes"
            ));
        }
        if word.contains('\0') {
            return Err(format!("word {index} of the command holds a NUL"));
        }
    }
    check_dir(Path::new(&file.dir))?;
    check_timeout_secs(file.timeout_secs)
}

/// Accept a path that stays below the directory it is joined to by its own
/// words; links in it are the caller's to resolve.
pub(super) fn check_dir(dir: &Path) -> Result<(), String> {
    let inside = dir
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
    if !inside {
        return Err("the working directory must be relative to the worktree, without '..'".into());
    }
    if dir.as_os_str().as_encoded_bytes().contains(&0) {
        return Err("the working directory holds a NUL".to_string());
    }
    Ok(())
}
