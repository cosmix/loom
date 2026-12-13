//! One long-lived `git cat-file --batch` answering many object reads, for loops that
//! would otherwise start two git processes per object.
use super::{git_command, global_args, refuse_links_in_discovered_git_dir, GIT_READ_TIMEOUT};
use crate::git::worktree::{HeldSpawn, WorktreeGit};
use crate::process::OwnedProcess;
use anyhow::{bail, ensure, Context, Result};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::process::CommandExt;
use std::path::Path;
use std::process::{ChildStdin, ChildStdout, Stdio};
use std::sync::mpsc;

/// What `cat-file --batch` answered for one object name.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum BatchObject {
    Missing,
    /// A blob over the reader's limit; its bytes were read and dropped.
    TooLarge(u64),
    /// An object of another type (named), its bytes read and dropped.
    NotBlob(String),
    Blob(Vec<u8>),
}

/// Reads stay in request order: each `read` writes one name and waits for its answer.
/// Any I/O or protocol failure, or an answer slower than [`GIT_READ_TIMEOUT`], leaves the
/// stream out of step, so the reader refuses every later read. Drop retires the process.
pub(crate) struct CatFileBatch {
    // Drop order closes stdin, retires git, then releases its private directory.
    stdin: ChildStdin,
    replies: mpsc::Receiver<io::Result<BatchObject>>,
    _process: OwnedProcess,
    _held: HeldSpawn,
    broken: bool,
}

impl CatFileBatch {
    /// Start `git cat-file --batch` in `root`; blobs over `limit` bytes answer `TooLarge`.
    pub(crate) fn start(root: &Path, limit: u64) -> Result<Self> {
        let held = WorktreeGit::discovered(root).spawn_held(&["cat-file", "--batch"])?;
        let argv: Vec<_> = held.argv.iter().map(String::as_str).collect();
        let exec_args = global_args(&argv);
        let mut command = git_command("git", &exec_args, &[], root);
        command
            .envs(held.env.iter().map(|(key, value)| (key, value)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .process_group(0);
        refuse_links_in_discovered_git_dir(&command, &exec_args)?;
        let mut process = OwnedProcess::new(command.spawn().context("spawn git cat-file --batch")?);
        let stdin = process.child().stdin.take().context("git stdin missing")?;
        let stdout = process
            .child()
            .stdout
            .take()
            .context("git stdout missing")?;
        let (send, replies) = mpsc::channel();
        std::thread::Builder::new()
            .name("git-cat-file-reader".into())
            .spawn(move || answer(BufReader::new(stdout), limit, &send))
            .context("spawn git cat-file reader")?;
        Ok(Self {
            stdin,
            replies,
            _process: process,
            _held: held,
            broken: false,
        })
    }

    /// The object `name` (any revision syntax without a newline, e.g. `<commit>:<path>`).
    pub(crate) fn read(&mut self, name: &str) -> Result<BatchObject> {
        ensure!(!self.broken, "git cat-file --batch failed earlier");
        ensure!(!name.contains('\n'), "object name contains a newline");
        self.broken = true;
        writeln!(self.stdin, "{name}")
            .and_then(|()| self.stdin.flush())
            .context("write to git cat-file --batch")?;
        let reply = match self.replies.recv_timeout(GIT_READ_TIMEOUT) {
            Ok(reply) => reply.context("read from git cat-file --batch")?,
            Err(mpsc::RecvTimeoutError::Timeout) => bail!("git cat-file --batch timed out"),
            Err(mpsc::RecvTimeoutError::Disconnected) => bail!("git cat-file --batch exited"),
        };
        self.broken = false;
        Ok(reply)
    }

    #[cfg(test)]
    pub(super) fn pid(&mut self) -> u32 {
        self._process.child().id()
    }
}

/// Parse answers until EOF or the requester goes away.
fn answer(
    mut out: BufReader<ChildStdout>,
    limit: u64,
    send: &mpsc::Sender<io::Result<BatchObject>>,
) {
    loop {
        let reply = match next_object(&mut out, limit) {
            Ok(Some(object)) => Ok(object),
            Ok(None) => return,
            Err(error) => Err(error),
        };
        let failed = reply.is_err();
        if send.send(reply).is_err() || failed {
            return;
        }
    }
}

/// One answer: `<name> missing`, or `<oid> <type> <size>` then the bytes and a newline.
pub(super) fn next_object(out: &mut impl BufRead, limit: u64) -> io::Result<Option<BatchObject>> {
    let mut header = String::new();
    if out.read_line(&mut header)? == 0 {
        return Ok(None);
    }
    let header = header
        .strip_suffix('\n')
        .ok_or_else(|| protocol("truncated header"))?;
    // Any other short header, such as `<oid> submodule` for a gitlink, fails as a protocol
    // error and latches the reader broken: docs paths name blobs, never gitlinks.
    if header.ends_with(" missing") {
        return Ok(Some(BatchObject::Missing));
    }
    let mut fields = header.split(' ');
    let (Some(_), Some(kind), Some(size), None) =
        (fields.next(), fields.next(), fields.next(), fields.next())
    else {
        return Err(protocol(header));
    };
    let size: u64 = size.parse().map_err(|_| protocol(header))?;
    let object = if kind == "blob" && size <= limit {
        let mut bytes = Vec::with_capacity(usize::try_from(size).map_err(|_| protocol(header))?);
        out.by_ref().take(size).read_to_end(&mut bytes)?;
        ensure_read(bytes.len() as u64, size)?;
        BatchObject::Blob(bytes)
    } else {
        ensure_read(
            io::copy(&mut out.by_ref().take(size), &mut io::sink())?,
            size,
        )?;
        if kind == "blob" {
            BatchObject::TooLarge(size)
        } else {
            BatchObject::NotBlob(kind.to_owned())
        }
    };
    let mut newline = [0u8; 1];
    out.read_exact(&mut newline)?;
    if newline != *b"\n" {
        return Err(protocol("object not followed by a newline"));
    }
    Ok(Some(object))
}

fn ensure_read(read: u64, size: u64) -> io::Result<()> {
    if read == size {
        Ok(())
    } else {
        Err(io::Error::from(io::ErrorKind::UnexpectedEof))
    }
}

fn protocol(detail: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("unexpected git cat-file --batch output: {detail}"),
    )
}
