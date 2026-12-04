use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};

use super::lock;

static FAULTS: LazyLock<Mutex<HashMap<PathBuf, io::ErrorKind>>> = LazyLock::new(Mutex::default);

pub struct WriteFault;

impl WriteFault {
    pub fn set(path: &Path, kind: io::ErrorKind) {
        lock(&FAULTS).insert(path.into(), kind);
    }

    pub fn clear(path: &Path) {
        lock(&FAULTS).remove(path);
    }

    pub(super) fn check(path: &Path) -> io::Result<()> {
        match lock(&FAULTS).get(path) {
            Some(kind) => Err(io::Error::from(*kind)),
            None => Ok(()),
        }
    }
}
