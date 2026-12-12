//! The npm/bun Codex launcher resolves to its platform package's native
//! binary; any other script, an escaping link or a script binary is refused.
use std::os::unix::fs::symlink;
use std::path::{Path, PathBuf};

use super::codex_launcher::platform;
use super::mounts::codex_package;

const LAUNCHER: &str = "#!/usr/bin/env node\nimport { spawn } from \"node:child_process\";\n";

fn canonical_tempdir() -> (tempfile::TempDir, PathBuf) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().canonicalize().unwrap();
    (tmp, path)
}

fn suffix() -> (&'static str, &'static str) {
    platform().expect("a supported test host")
}

/// `<prefix>/lib/node_modules/@openai/codex` with `bin/codex.js` and a
/// `package.json` named `name`; returns the package directory.
fn launcher_package(prefix: &Path, name: &str) -> PathBuf {
    let package = prefix.join("lib/node_modules/@openai/codex");
    std::fs::create_dir_all(package.join("bin")).unwrap();
    std::fs::write(package.join("bin/codex.js"), LAUNCHER).unwrap();
    let manifest = format!("{{\"name\": \"{name}\", \"bin\": {{\"codex\": \"bin/codex.js\"}}}}");
    std::fs::write(package.join("package.json"), manifest).unwrap();
    package
}

/// `<platform_root>/vendor/<triple>` with a native `bin/codex`, the release
/// marker and the `codex-path` helper directory; returns the vendor dir.
fn native_vendor(platform_root: &Path) -> PathBuf {
    let vendor = platform_root.join("vendor").join(suffix().0);
    std::fs::create_dir_all(vendor.join("bin")).unwrap();
    std::fs::create_dir_all(vendor.join("codex-path")).unwrap();
    std::fs::write(vendor.join("bin/codex"), b"\xcf\xfa\xed\xfe native").unwrap();
    std::fs::write(vendor.join("codex-package.json"), "{}").unwrap();
    vendor
}

fn nested_platform_root(package: &Path) -> PathBuf {
    package.join(format!("node_modules/@openai/codex-{}", suffix().1))
}

#[test]
fn nested_platform_package_resolves_to_its_release() {
    let (_tmp, prefix) = canonical_tempdir();
    let package = launcher_package(&prefix, "@openai/codex");
    let vendor = native_vendor(&nested_platform_root(&package));
    let resolved = codex_package(&package.join("bin/codex.js")).unwrap();
    assert_eq!(resolved.program, vendor.join("bin/codex"));
    assert_eq!(resolved.root, vendor);
    assert_eq!(resolved.helper_dir, Some(vendor.join("codex-path")));
}

#[test]
fn hoisted_platform_package_resolves() {
    let (_tmp, prefix) = canonical_tempdir();
    let package = launcher_package(&prefix, "@openai/codex");
    let sibling = package.with_file_name(format!("codex-{}", suffix().1));
    let vendor = native_vendor(&sibling);
    let resolved = codex_package(&package.join("bin/codex.js")).unwrap();
    assert_eq!(resolved.program, vendor.join("bin/codex"));
    assert_eq!(resolved.root, vendor);
}

#[test]
fn bin_link_to_the_launcher_resolves() {
    let (_tmp, prefix) = canonical_tempdir();
    let package = launcher_package(&prefix, "@openai/codex");
    let vendor = native_vendor(&nested_platform_root(&package));
    std::fs::create_dir_all(prefix.join("bin")).unwrap();
    let link = prefix.join("bin/codex");
    symlink("../lib/node_modules/@openai/codex/bin/codex.js", &link).unwrap();
    let resolved = codex_package(&link).unwrap();
    assert_eq!(resolved.program, vendor.join("bin/codex"));
}

#[test]
fn package_vendor_without_marker_binds_the_binary_alone() {
    let (_tmp, prefix) = canonical_tempdir();
    let package = launcher_package(&prefix, "@openai/codex");
    let vendor = native_vendor(&package);
    std::fs::remove_file(vendor.join("codex-package.json")).unwrap();
    let resolved = codex_package(&package.join("bin/codex.js")).unwrap();
    assert_eq!(resolved.root, vendor.join("bin/codex"));
    assert_eq!(resolved.helper_dir, None);
}

#[test]
fn launcher_of_another_package_is_refused_as_a_script() {
    let (_tmp, prefix) = canonical_tempdir();
    let package = launcher_package(&prefix, "codex-impostor");
    native_vendor(&nested_platform_root(&package));
    let error = codex_package(&package.join("bin/codex.js")).unwrap_err();
    assert!(format!("{error:#}").contains("is a script"), "{error:#}");
}

#[test]
fn plain_script_keeps_the_script_refusal() {
    let (_tmp, dir) = canonical_tempdir();
    let script = dir.join("codex");
    std::fs::write(&script, "#!/bin/sh\nexec node codex.js\n").unwrap();
    let error = codex_package(&script).unwrap_err();
    assert!(format!("{error:#}").contains("is a script"), "{error:#}");
}

#[test]
fn launcher_without_platform_package_names_it() {
    let (_tmp, prefix) = canonical_tempdir();
    let package = launcher_package(&prefix, "@openai/codex");
    let launcher = package.join("bin/codex.js");
    let error = format!("{:#}", codex_package(&launcher).unwrap_err());
    let missing = format!("@openai/codex-{} is missing", suffix().1);
    assert!(error.contains(&missing), "{error}");
    assert!(error.contains(&launcher.display().to_string()), "{error}");
    assert!(error.contains(suffix().0), "{error}");
    assert!(error.contains("reinstall Codex"), "{error}");
}

#[test]
fn platform_binary_escaping_the_install_is_refused() {
    let (_tmp, root) = canonical_tempdir();
    let outside = root.join("elsewhere/codex");
    std::fs::create_dir_all(outside.parent().unwrap()).unwrap();
    std::fs::write(&outside, b"\x7fELF").unwrap();
    let package = launcher_package(&root.join("prefix"), "@openai/codex");
    let vendor = native_vendor(&nested_platform_root(&package));
    std::fs::remove_file(vendor.join("bin/codex")).unwrap();
    symlink(&outside, vendor.join("bin/codex")).unwrap();
    let error = codex_package(&package.join("bin/codex.js")).unwrap_err();
    assert!(
        format!("{error:#}").contains("outside the Codex install"),
        "{error:#}"
    );
}

#[test]
fn platform_binary_that_is_a_script_is_refused() {
    let (_tmp, prefix) = canonical_tempdir();
    let package = launcher_package(&prefix, "@openai/codex");
    let vendor = native_vendor(&nested_platform_root(&package));
    std::fs::write(vendor.join("bin/codex"), "#!/bin/sh\nexit 0\n").unwrap();
    let error = codex_package(&package.join("bin/codex.js")).unwrap_err();
    let expected = format!("{} is a script", vendor.join("bin/codex").display());
    assert!(format!("{error:#}").contains(&expected), "{error:#}");
}

#[test]
fn nested_platform_binary_wins_over_the_hoisted_sibling() {
    let (_tmp, prefix) = canonical_tempdir();
    let package = launcher_package(&prefix, "@openai/codex");
    let vendor = native_vendor(&nested_platform_root(&package));
    native_vendor(&package.with_file_name(format!("codex-{}", suffix().1)));
    let resolved = codex_package(&package.join("bin/codex.js")).unwrap();
    assert_eq!(resolved.program, vendor.join("bin/codex"));
}

#[test]
fn a_refused_first_candidate_does_not_fall_through() {
    let (_tmp, root) = canonical_tempdir();
    let outside = root.join("elsewhere/codex");
    std::fs::create_dir_all(outside.parent().unwrap()).unwrap();
    std::fs::write(&outside, b"\x7fELF").unwrap();
    let package = launcher_package(&root.join("prefix"), "@openai/codex");
    let nested = native_vendor(&nested_platform_root(&package));
    std::fs::remove_file(nested.join("bin/codex")).unwrap();
    symlink(&outside, nested.join("bin/codex")).unwrap();
    native_vendor(&package.with_file_name(format!("codex-{}", suffix().1)));
    let error = codex_package(&package.join("bin/codex.js")).unwrap_err();
    assert!(
        format!("{error:#}").contains("outside the Codex install"),
        "{error:#}"
    );
}

#[test]
fn symlinked_package_manifest_is_not_followed() {
    let (_tmp, prefix) = canonical_tempdir();
    let package = launcher_package(&prefix, "@openai/codex");
    native_vendor(&nested_platform_root(&package));
    let real = prefix.join("real-package.json");
    std::fs::rename(package.join("package.json"), &real).unwrap();
    symlink(&real, package.join("package.json")).unwrap();
    let error = codex_package(&package.join("bin/codex.js")).unwrap_err();
    assert!(format!("{error:#}").contains("is a script"), "{error:#}");
}

#[test]
fn platform_package_without_its_binary_names_the_path() {
    let (_tmp, prefix) = canonical_tempdir();
    let package = launcher_package(&prefix, "@openai/codex");
    let root = nested_platform_root(&package);
    std::fs::create_dir_all(&root).unwrap();
    let error = format!(
        "{:#}",
        codex_package(&package.join("bin/codex.js")).unwrap_err()
    );
    let path = root.join("vendor").join(suffix().0).join("bin/codex");
    assert!(
        error.contains("is present but its native binary is not at"),
        "{error}"
    );
    assert!(error.contains(&path.display().to_string()), "{error}");
    assert!(error.contains("reinstall Codex"), "{error}");
}
