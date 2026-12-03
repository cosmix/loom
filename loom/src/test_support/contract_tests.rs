//! Contract `write-executable-sets-the-mode`: the shared helper leaves the
//! file executable, so a test that spawns it never fails with "permission
//! denied".

use std::os::unix::fs::PermissionsExt;
use std::process::Command;

use super::write_executable;

#[test]
fn write_executable_sets_the_mode() {
    let dir = tempfile::TempDir::new().expect("create temp dir");
    let script = dir.path().join("stand-in.sh");

    write_executable(&script, "#!/bin/sh\nprintf 'ran:%s' \"$1\"\n");

    let mode = std::fs::metadata(&script)
        .expect("script metadata")
        .permissions()
        .mode();
    assert_eq!(
        mode & 0o777,
        0o755,
        "write_executable must leave {} with mode 0o755, found {:o}",
        script.display(),
        mode & 0o777
    );

    let output = Command::new(&script)
        .arg("probe")
        .output()
        .expect("the written script must be spawnable as a child process");
    assert!(
        output.status.success(),
        "script exited with {:?}: {}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&output.stdout), "ran:probe");
}
