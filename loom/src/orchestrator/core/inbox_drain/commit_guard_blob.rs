//! Whether a committed tree holds a frozen file.
//!
//! The committed entry and its blob are read by object id, and no filter or
//! attribute is consulted: `.gitattributes` and `<common git dir>/info/attributes`
//! are the session's to write, so whatever they say `git add` would store
//! proves nothing about the file. The entry must be a regular file, and its
//! bytes one of:
//!
//! - the frozen bytes;
//! - the frozen bytes with CRLF as LF, when they hold no NUL;
//! - either of those with `$Id: ...$` collapsed to `$Id$` (the `ident`
//!   attribute);
//! - the Git LFS pointer to the frozen bytes.
//!
//! A custom clean filter or a `working-tree-encoding` that rewrites a frozen
//! file is therefore refused.

use anyhow::{ensure, Context, Result};

use crate::git::worktree::WorktreeGit;
use crate::utils::sha256_hex;

/// The modes of a regular file in a tree.
const FILE_MODES: [&str; 2] = ["100644", "100755"];

/// No Git LFS pointer is longer.
const MAX_POINTER_BYTES: usize = 1024;

/// Whether `tree` holds, at `path`, a regular file with the `frozen` bytes in
/// one of the forms the module lists.
pub(super) fn holds(git: &WorktreeGit, tree: &str, path: &str, frozen: &[u8]) -> Result<bool> {
    let Some((mode, id)) = entry(git, tree, path)? else {
        return Ok(false);
    };
    if !FILE_MODES.contains(&mode.as_str()) {
        return Ok(false);
    }
    // Sized first: no accepted blob is longer than this, and the session
    // chooses what it commits.
    let size = read(git, &["cat-file", "-s", &id])?;
    let size: usize = std::str::from_utf8(&size)?.trim().parse()?;
    if size > frozen.len().max(MAX_POINTER_BYTES) {
        return Ok(false);
    }
    Ok(is_stored_form(
        &read(git, &["cat-file", "blob", &id])?,
        frozen,
    ))
}

/// The mode and object id of `path` in `tree`; `None` when the tree holds none.
fn entry(git: &WorktreeGit, tree: &str, path: &str) -> Result<Option<(String, String)>> {
    let listing = read(git, &["ls-tree", "-z", tree, "--", path])?;
    for record in listing.split(|byte| *byte == 0) {
        let Some(tab) = record.iter().position(|byte| *byte == b'\t') else {
            continue;
        };
        if &record[tab + 1..] != path.as_bytes() {
            continue;
        }
        let mut fields = std::str::from_utf8(&record[..tab])?.split(' ');
        let mode = fields.next().context("git named no mode")?;
        let id = fields.nth(1).context("git named no object")?;
        return Ok(Some((mode.to_string(), id.to_string())));
    }
    Ok(None)
}

/// The raw stdout of a `git <args>` that must succeed.
fn read(git: &WorktreeGit, args: &[&str]) -> Result<Vec<u8>> {
    let output = git.run(args)?;
    ensure!(
        output.status.success(),
        "git {} failed: {}",
        args.join(" "),
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(output.stdout)
}

/// Whether `blob` is a form of `frozen` the module lists.
fn is_stored_form(blob: &[u8], frozen: &[u8]) -> bool {
    let unix = (!frozen.contains(&0)).then(|| crlf_to_lf(frozen));
    let plain = [Some(frozen), unix.as_deref()];
    plain
        .into_iter()
        .flatten()
        .any(|bytes| blob == bytes || blob == collapse_ident(bytes))
        || blob == lfs_pointer(frozen).as_bytes()
}

fn crlf_to_lf(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut rest = bytes.iter().peekable();
    while let Some(&byte) = rest.next() {
        if byte != b'\r' || rest.peek() != Some(&&b'\n') {
            out.push(byte);
        }
    }
    out
}

/// `bytes` as git's `ident` attribute stores them: each `$Id:`, up to a `$`
/// on the same line, becomes `$Id$` (`ident_to_git` in git's `convert.c`).
fn collapse_ident(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    let mut rest = bytes;
    while let Some(dollar) = rest.iter().position(|byte| *byte == b'$') {
        out.extend_from_slice(&rest[..=dollar]);
        rest = &rest[dollar + 1..];
        if rest.len() <= 3 || !rest.starts_with(b"Id:") {
            continue;
        }
        let Some(end) = rest[3..].iter().position(|byte| *byte == b'$') else {
            break;
        };
        if rest[3..3 + end].contains(&b'\n') {
            continue;
        }
        out.extend_from_slice(b"Id$");
        rest = &rest[3 + end + 1..];
    }
    out.extend_from_slice(rest);
    out
}

/// The pointer Git LFS stores for `bytes`.
fn lfs_pointer(bytes: &[u8]) -> String {
    format!(
        "version https://git-lfs.github.com/spec/v1\noid sha256:{}\nsize {}\n",
        sha256_hex(bytes),
        bytes.len()
    )
}
