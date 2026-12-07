//! Fails when `web/` inputs changed without rebuilding the committed
//! `web/dist`, which the binary embeds. The hash definition mirrors
//! `web/scripts/source-hash.mjs`; change both together.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use sha2::{Digest, Sha256};

const EXCLUDED_PREFIXES: [&str; 3] = ["dist/", "output/", "node_modules/"];

fn is_input(path: &str) -> bool {
    !EXCLUDED_PREFIXES
        .iter()
        .any(|prefix| path.starts_with(prefix))
        && !path.contains(".test.")
        && !path.starts_with("__tests__/")
        && !path.contains("/__tests__/")
        && !path.ends_with(".md")
}

/// `None` when git cannot list the files (git missing or not a work tree).
fn input_paths(web: &Path) -> Option<Vec<Vec<u8>>> {
    let output = Command::new("git")
        .args([
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
            "--",
            ".",
        ])
        .current_dir(web)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let mut paths: Vec<Vec<u8>> = output
        .stdout
        .split(|byte| *byte == 0)
        .filter(|raw| !raw.is_empty())
        .filter(|raw| {
            std::str::from_utf8(raw).is_ok_and(|path| is_input(path) && web.join(path).is_file())
        })
        .map(<[u8]>::to_vec)
        .collect();
    paths.sort();
    paths.dedup();
    Some(paths)
}

fn source_hash(web: &Path, paths: &[Vec<u8>]) -> String {
    let mut hasher = Sha256::new();
    for path in paths {
        let relative = std::str::from_utf8(path).expect("input paths are filtered as UTF-8");
        let bytes = fs::read(web.join(relative))
            .unwrap_or_else(|error| panic!("failed to read web/{relative}: {error}"));
        hasher.update(path);
        hasher.update([0]);
        hasher.update(&bytes);
        hasher.update([0]);
    }
    hex::encode(hasher.finalize())
}

#[test]
fn web_dist_matches_web_sources() {
    let web: PathBuf = Path::new(env!("CARGO_MANIFEST_DIR")).join("../web");
    if !web.is_dir() {
        eprintln!(
            "web_bundle_fresh: skipped, {} does not exist",
            web.display()
        );
        return;
    }
    // build.rs already warns when web/dist is absent; only a present dist can be stale.
    if !web.join("dist").is_dir() {
        eprintln!("web_bundle_fresh: skipped, web/dist does not exist");
        return;
    }
    let Some(paths) = input_paths(&web) else {
        eprintln!("web_bundle_fresh: skipped, git cannot list files under web/");
        return;
    };
    let computed = source_hash(&web, &paths);
    let stamp = fs::read_to_string(web.join("dist/.source-hash")).unwrap_or_default();
    assert_eq!(
        computed,
        stamp.trim(),
        "web/dist is stale for web/src: run `cd web && bun run build` and commit web/dist\n  computed: {computed}\n  stamped:  {}",
        stamp.trim()
    );
}
