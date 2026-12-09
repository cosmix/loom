use std::fs;
use std::path::Path;

use tempfile::TempDir;

use super::*;
use crate::testrun::fixture_support::words;

const PACKAGE: &str = "[package]\nname = \"p\"\nversion = \"0.1.0\"\n";

fn write(dir: &Path, relative: &str, text: &str) {
    let path = dir.join(relative);
    fs::create_dir_all(path.parent().expect("a parent")).expect("create the directory");
    fs::write(path, text).expect("write the file");
}

fn closed(command: &str, dir: &Path) -> bool {
    selection_closed(&words(command), dir)
}

#[test]
fn a_plain_package_is_closed() {
    let temp = TempDir::new().expect("a temporary directory");
    write(temp.path(), "Cargo.toml", PACKAGE);
    assert!(closed("cargo test --lib", temp.path()));
    write(temp.path(), "sub/dir/x.rs", "");
    assert!(closed("cargo test --lib", &temp.path().join("sub/dir")));
}

#[test]
fn a_registry_dependency_leaves_a_package_closed() {
    let temp = TempDir::new().expect("a temporary directory");
    let manifest = format!(
        "{PACKAGE}[dependencies]\nserde = \"1\"\nrand = {{ version = \"0.8\", features = [\"std\"] }}\n\n\
         [dev-dependencies]\ntempfile = \"3\"\n\n[[test]]\nname = \"t\"\npath = \"tests/t.rs\"\n"
    );
    write(temp.path(), "Cargo.toml", &manifest);
    assert!(closed("cargo test --lib", temp.path()));
}

#[test]
fn no_manifest_is_not_closed() {
    let temp = TempDir::new().expect("a temporary directory");
    assert!(!closed("cargo test --lib", temp.path()));
}

#[test]
fn an_unparsable_manifest_is_not_closed() {
    let temp = TempDir::new().expect("a temporary directory");
    write(temp.path(), "Cargo.toml", "[package\nname = ");
    assert!(!closed("cargo test --lib", temp.path()));
}

#[test]
fn a_virtual_workspace_root_is_not_closed() {
    let temp = TempDir::new().expect("a temporary directory");
    write(temp.path(), "Cargo.toml", "[workspace]\nmembers = [\"a\"]\n");
    write(temp.path(), "a/Cargo.toml", PACKAGE);
    assert!(!closed("cargo test --lib", temp.path()));
}

#[test]
fn a_package_that_is_also_a_workspace_root_is_not_closed() {
    let temp = TempDir::new().expect("a temporary directory");
    let manifest = format!("{PACKAGE}[workspace]\nmembers = [\"a\"]\n");
    write(temp.path(), "Cargo.toml", &manifest);
    write(temp.path(), "a/Cargo.toml", PACKAGE);
    assert!(!closed("cargo test --lib", temp.path()));
}

#[test]
fn a_workspace_member_is_not_closed() {
    let temp = TempDir::new().expect("a temporary directory");
    write(temp.path(), "Cargo.toml", "[workspace]\nmembers = [\"a\"]\n");
    write(temp.path(), "a/Cargo.toml", PACKAGE);
    assert!(!closed("cargo test --lib", &temp.path().join("a")));
    let from_root = "cargo test --lib --manifest-path a/Cargo.toml";
    assert!(!closed(from_root, temp.path()));
}

#[test]
fn a_package_under_a_workspace_directory_is_not_closed() {
    let temp = TempDir::new().expect("a temporary directory");
    write(temp.path(), "Cargo.toml", "[workspace]\n");
    write(temp.path(), "deep/er/pkg/Cargo.toml", PACKAGE);
    assert!(!closed("cargo test --lib", &temp.path().join("deep/er/pkg")));
}

#[test]
fn a_manifest_path_naming_a_workspace_is_not_closed() {
    let temp = TempDir::new().expect("a temporary directory");
    write(temp.path(), "Cargo.toml", PACKAGE);
    write(temp.path(), "ws/Cargo.toml", "[workspace]\nmembers = []\n");
    assert!(closed("cargo test --lib", temp.path()));
    assert!(!closed("cargo test --lib --manifest-path ws/Cargo.toml", temp.path()));
    assert!(!closed("cargo test --manifest-path=ws/Cargo.toml --lib", temp.path()));
    assert!(!closed("cargo test --lib --manifest-path", temp.path()));
    assert!(!closed("cargo test --lib --manifest-path=", temp.path()));
}

#[test]
fn a_manifest_path_after_the_separator_is_not_read() {
    let temp = TempDir::new().expect("a temporary directory");
    write(temp.path(), "Cargo.toml", PACKAGE);
    write(temp.path(), "ws/Cargo.toml", "[workspace]\n");
    let command = "cargo test --lib -- --skip --manifest-path ws/Cargo.toml";
    assert!(closed(command, temp.path()));
}

#[test]
fn a_manifest_path_selects_its_own_package() {
    let temp = TempDir::new().expect("a temporary directory");
    write(temp.path(), "Cargo.toml", "[workspace]\n");
    write(temp.path(), "other/Cargo.toml", PACKAGE);
    let command = "cargo test --lib --manifest-path other/Cargo.toml";
    assert!(!closed(command, temp.path()), "the root above is a workspace");
}

#[test]
fn a_path_dependency_is_not_closed() {
    let cases = [
        "[dependencies]\nsibling = { path = \"../sibling\" }\n",
        "[dev-dependencies]\nsibling = { path = \"../sibling\", version = \"1\" }\n",
        "[build-dependencies]\nsibling.path = \"../sibling\"\n",
        "[dependencies.sibling]\npath = \"../sibling\"\n",
        "[target.'cfg(unix)'.dependencies]\nsibling = { path = \"../sibling\" }\n",
        "[target.x86_64-unknown-linux-gnu.dev-dependencies]\ns = { path = \"s\" }\n",
        "[patch.crates-io]\nserde = { path = \"../serde\" }\n",
        "[replace]\n\"serde:1.0.0\" = { path = \"../serde\" }\n",
    ];
    for (n, extra) in cases.iter().enumerate() {
        let temp = TempDir::new().expect("a temporary directory");
        write(temp.path(), "Cargo.toml", &format!("{PACKAGE}{extra}"));
        assert!(!closed("cargo test --lib", temp.path()), "case {n}: {extra}");
    }
}

#[test]
fn a_target_table_without_a_path_dependency_stays_closed() {
    let temp = TempDir::new().expect("a temporary directory");
    let extra = "[target.'cfg(unix)'.dependencies]\nlibc = \"0.2\"\n";
    write(temp.path(), "Cargo.toml", &format!("{PACKAGE}{extra}"));
    assert!(closed("cargo test --lib", temp.path()));
}

/// This crate's own acceptance criteria must stay test-runner criteria.
#[test]
fn this_crate_is_closed() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    assert!(closed("cargo test --lib", dir));
    assert!(closed("cargo test --manifest-path Cargo.toml --lib", dir));
}

/// A copy of `MANIFEST` in `host_verify/tests_kept_vouched.rs:32`, private there:
/// an empty `[workspace]` makes the package its own workspace root.
const VOUCHED_FIXTURE_MANIFEST: &str = "[package]\nname = \"vouch_crate\"\nversion = \"0.1.0\"\n\
                                        edition = \"2021\"\n\n[features]\nextra = []\n\n[workspace]\n";

#[test]
fn a_package_that_is_its_own_empty_workspace_root_is_closed() {
    let temp = TempDir::new().expect("a temporary directory");
    write(temp.path(), "Cargo.toml", VOUCHED_FIXTURE_MANIFEST);
    assert!(closed("cargo test --lib alpha::", temp.path()));
}

#[test]
fn the_kept_vouched_fixture_manifest_stays_closed() {
    let table: Table = VOUCHED_FIXTURE_MANIFEST.parse().expect("the fixture parses");
    let workspace = table.get("workspace").and_then(Value::as_table);
    assert!(workspace.is_some_and(Table::is_empty), "an empty [workspace]");
    assert!(table.contains_key("package"));
    let temp = TempDir::new().expect("a temporary directory");
    write(temp.path(), "Cargo.toml", VOUCHED_FIXTURE_MANIFEST);
    assert!(closed("cargo test --lib beta::", temp.path()));
}

#[test]
fn a_workspace_whose_only_member_is_the_package_is_closed() {
    for members in ["[\".\"]", "[\"./\"]", "[]"] {
        let temp = TempDir::new().expect("a temporary directory");
        let manifest = format!("{PACKAGE}[workspace]\nmembers = {members}\nresolver = \"2\"\n");
        write(temp.path(), "Cargo.toml", &manifest);
        assert!(closed("cargo test --lib", temp.path()), "members = {members}");
    }
}

#[test]
fn a_package_workspace_with_other_members_is_not_closed() {
    let cases = [
        "[workspace]\nmembers = [\"crates/*\"]\n",
        "[workspace]\nmembers = [\".\", \"a\"]\n",
        "[workspace]\ndefault-members = [\"a\"]\n",
        "[workspace]\nmembers = \".\"\n",
    ];
    for (n, extra) in cases.iter().enumerate() {
        let temp = TempDir::new().expect("a temporary directory");
        write(temp.path(), "Cargo.toml", &format!("{PACKAGE}{extra}"));
        assert!(!closed("cargo test --lib", temp.path()), "case {n}: {extra}");
    }
}

#[test]
fn an_own_workspace_root_stops_the_search_for_a_parent_workspace() {
    let temp = TempDir::new().expect("a temporary directory");
    write(temp.path(), "Cargo.toml", "[workspace]\nmembers = [\"*\"]\n");
    write(temp.path(), "pkg/Cargo.toml", &format!("{PACKAGE}[workspace]\n"));
    assert!(closed("cargo test --lib", &temp.path().join("pkg")));
}

#[test]
fn a_workspace_path_dependency_is_not_closed() {
    let temp = TempDir::new().expect("a temporary directory");
    let extra = "[workspace]\n\n[workspace.dependencies]\nsibling = { path = \"../sibling\" }\n";
    write(temp.path(), "Cargo.toml", &format!("{PACKAGE}{extra}"));
    assert!(!closed("cargo test --lib", temp.path()));
}
