//! The npm/bun Codex launcher (`@openai/codex/bin/codex.js`) and the native
//! binary its platform package bundles. The launcher is recognised by its
//! layout and its `package.json` name only: it is never executed and its
//! JavaScript is never parsed. Candidates mirror the launcher's own lookup.
use std::ffi::OsStr;
use std::io::Read;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

/// The npm package name the launcher's `package.json` carries.
const LAUNCHER_PACKAGE: &str = "@openai/codex";

/// Largest `package.json` read to recognise the launcher.
const MAX_PACKAGE_JSON_BYTES: u64 = 1024 * 1024;

/// `(target triple, platform package suffix)` the launcher picks on this host.
pub(super) fn platform() -> Option<(&'static str, &'static str)> {
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some(("x86_64-unknown-linux-musl", "linux-x64"))
    } else if cfg!(all(target_os = "linux", target_arch = "aarch64")) {
        Some(("aarch64-unknown-linux-musl", "linux-arm64"))
    } else if cfg!(all(target_os = "macos", target_arch = "x86_64")) {
        Some(("x86_64-apple-darwin", "darwin-x64"))
    } else if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
        Some(("aarch64-apple-darwin", "darwin-arm64"))
    } else {
        None
    }
}

/// Whether the file at `path` starts with `#!`.
pub(super) fn is_script(path: &Path) -> Result<bool> {
    let mut head = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(2).read_to_end(&mut head))
        .with_context(|| format!("read {}", path.display()))?;
    Ok(head == b"#!")
}

/// The native codex binary the launcher at the canonical path `launcher`
/// runs; `Ok(None)` when `launcher` is not the Codex launcher.
///
/// Trust: the package directory is trusted as far as the `codex` on PATH
/// that led to it. The binary must canonicalise inside the install tree
/// (the `node_modules` holding `@openai/codex`, else the package itself),
/// so a symlink planted in the package cannot point the boundary at an
/// executable elsewhere.
pub(super) fn launcher_native(launcher: &Path) -> Result<Option<PathBuf>> {
    let Some(package) = launcher_package(launcher) else {
        return Ok(None);
    };
    let Some((triple, platform)) = platform() else {
        bail!(
            "the Codex launcher {} has no native binary for this platform",
            launcher.display()
        );
    };
    let binary = Path::new("vendor").join(triple).join("bin/codex");
    let roots = platform_roots(&package, platform);
    let found = roots
        .iter()
        .chain(std::iter::once(&package))
        .map(|root| root.join(&binary))
        .find(|path| path.symlink_metadata().is_ok());
    let Some(candidate) = found else {
        match roots.iter().find(|root| root.symlink_metadata().is_ok()) {
            Some(root) => bail!(
                "the Codex launcher {} has no native binary: the platform package {} is \
                 present but its native binary is not at {}; reinstall Codex",
                launcher.display(),
                root.display(),
                root.join(&binary).display()
            ),
            None => bail!(
                "the Codex launcher {} has no native binary: the platform package \
                 @openai/codex-{platform} is missing (looked for {triple}); reinstall Codex",
                launcher.display()
            ),
        }
    };
    native_in_tree(&candidate, &install_tree(&package)).map(Some)
}

/// `<pkg>` when `launcher` is `<pkg>/bin/codex.js` and `<pkg>/package.json`
/// is a regular file naming `@openai/codex`.
fn launcher_package(launcher: &Path) -> Option<PathBuf> {
    if launcher.file_name() != Some(OsStr::new("codex.js")) {
        return None;
    }
    let package = launcher
        .parent()
        .filter(|bin| bin.file_name() == Some(OsStr::new("bin")))?
        .parent()?;
    let manifest = crate::fs::safe_read::read_to_string_no_follow(
        &package.join("package.json"),
        MAX_PACKAGE_JSON_BYTES,
    )
    .ok()?;
    let value: serde_json::Value = serde_json::from_str(&manifest).ok()?;
    (value.get("name")?.as_str()? == LAUNCHER_PACKAGE).then(|| package.to_path_buf())
}

/// The platform package directories: the nested one, then the hoisted
/// sibling in the `@openai` scope directory (bun and flat installs). The
/// launcher also falls back to the package's own `vendor`.
fn platform_roots(package: &Path, platform: &str) -> Vec<PathBuf> {
    let platform_package = format!("codex-{platform}");
    let mut roots = vec![package.join("node_modules/@openai").join(&platform_package)];
    if let Some(scope) = scope_dir(package) {
        roots.push(scope.join(&platform_package));
    }
    roots
}

/// The `@openai` scope directory holding `package`, when it sits in a
/// `node_modules`.
fn scope_dir(package: &Path) -> Option<&Path> {
    package
        .parent()
        .filter(|scope| scope.file_name() == Some(OsStr::new("@openai")))
        .filter(|scope| {
            scope.parent().and_then(Path::file_name) == Some(OsStr::new("node_modules"))
        })
}

/// The `node_modules` holding the package, else the package itself.
fn install_tree(package: &Path) -> PathBuf {
    scope_dir(package)
        .and_then(Path::parent)
        .unwrap_or(package)
        .to_path_buf()
}

/// The canonical `candidate`, refused unless it is a regular file inside
/// `tree` and not itself a script.
fn native_in_tree(candidate: &Path, tree: &Path) -> Result<PathBuf> {
    let native = candidate
        .canonicalize()
        .with_context(|| format!("resolve the codex executable {}", candidate.display()))?;
    if !native.starts_with(tree) {
        bail!(
            "the Codex native binary {} resolves to {}, outside the Codex install {}; \
             the boundary refuses it",
            candidate.display(),
            native.display(),
            tree.display()
        );
    }
    let metadata =
        std::fs::metadata(&native).with_context(|| format!("inspect {}", native.display()))?;
    if !metadata.is_file() {
        bail!("the Codex native binary {} is not a file", native.display());
    }
    if is_script(&native)? {
        bail!(
            "native Codex workers need the native codex binary; {} is a script",
            native.display()
        );
    }
    Ok(native)
}
