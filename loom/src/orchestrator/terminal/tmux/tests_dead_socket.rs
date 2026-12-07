//! A socket file nothing listens on, for tests of what a dead server leaves.
//!
//! `UnixListener::bind` then `drop` is not one: it listens at once, and on macOS
//! std marks the descriptor close-on-exec only after `socket(2)` returns, so a
//! child that a concurrent test forks in that window inherits a LISTENING socket
//! and keeps it alive past the drop. Connecting then succeeds, and code that
//! treats a refused connect as a dead server sees a live one. A socket that was
//! bound but never listened on refuses connections on Linux and macOS alike,
//! however many copies of its descriptor stay open.

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::os::unix::ffi::OsStrExt;
use std::path::Path;

/// Bind a stream socket at `path` without listening, then close it.
pub(crate) fn leave_dead_socket(path: &Path) {
    // SAFETY: socket(2) has no memory preconditions.
    let fd = unsafe { libc::socket(libc::AF_UNIX, libc::SOCK_STREAM, 0) };
    assert!(fd >= 0, "socket: {}", io::Error::last_os_error());
    // SAFETY: `fd` is a fresh descriptor this function alone owns.
    let socket = unsafe { OwnedFd::from_raw_fd(fd) };
    // SAFETY: an all-zero `sockaddr_un` is a valid empty address.
    let mut address: libc::sockaddr_un = unsafe { std::mem::zeroed() };
    address.sun_family = libc::AF_UNIX as libc::sa_family_t;
    let bytes = path.as_os_str().as_bytes();
    assert!(
        bytes.len() < address.sun_path.len(),
        "socket path too long: {}",
        path.display()
    );
    for (slot, byte) in address.sun_path.iter_mut().zip(bytes) {
        *slot = *byte as libc::c_char;
    }
    let length = std::mem::size_of::<libc::sockaddr_un>() as libc::socklen_t;
    // SAFETY: `address` is a NUL-terminated `sockaddr_un` of `length` bytes.
    let bound = unsafe {
        libc::bind(
            socket.as_raw_fd(),
            std::ptr::addr_of!(address).cast::<libc::sockaddr>(),
            length,
        )
    };
    assert_eq!(
        bound,
        0,
        "bind {}: {}",
        path.display(),
        io::Error::last_os_error()
    );
}
