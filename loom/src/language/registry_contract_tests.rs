//! Contracts for the one language table (`crate::language::registry`) and the
//! file-scope skill selector that reads it (plan stage 8, unit C1).

use crate::language::registry::{by_extension, by_id};
use crate::skills::project::ProjectProfile;

#[test]
fn kotlin_source_has_a_language() {
    let cases: [(&str, &str, &[&str]); 5] = [
        ("kt", "kotlin", &["build.gradle.kts", "settings.gradle.kts"]),
        ("scala", "scala", &["build.sbt"]),
        ("swift", "swift", &["Package.swift"]),
        ("ex", "elixir", &["mix.exs"]),
        ("dart", "dart", &["pubspec.yaml"]),
    ];
    for (extension, id, manifests) in cases {
        let spec = by_extension(extension)
            .unwrap_or_else(|| panic!("no language for extension {extension}"));
        assert_eq!(spec.id, id, "extension {extension}");
        assert!(spec.extensions.contains(&extension), "{id} extensions");
        for manifest in manifests {
            assert!(spec.manifests.contains(manifest), "{id} lacks {manifest}");
        }
        assert_eq!(spec.skill, Some(id), "{id} skill");
        let again = by_id(id).unwrap_or_else(|| panic!("by_id({id}) is None"));
        assert_eq!(again.id, id);
        assert!(
            std::ptr::eq(again, spec),
            "{id}: by_id and by_extension differ"
        );
    }
    for (extension, id) in [("kts", "kotlin"), ("sc", "scala"), ("exs", "elixir")] {
        assert_eq!(by_extension(extension).map(|spec| spec.id), Some(id));
    }
}

#[test]
fn file_scope_selects_the_table_skill() {
    let root = tempfile::TempDir::new().expect("temp dir");
    let profile = ProjectProfile {
        root: root.path().to_path_buf(),
        types: vec![],
        packages: vec![],
        truncated: false,
    };
    let cases = [
        ("src/Main.kt", "kotlin"),
        ("src/App.scala", "scala"),
        ("Sources/App.swift", "swift"),
        ("lib/app.ex", "elixir"),
        ("lib/main.dart", "dart"),
        ("src/**/*.rs", "rust"),
    ];
    for (file, kind) in cases {
        let selected = profile.for_files(&[file.to_string()]);
        let kinds: Vec<&str> = selected.iter().map(|t| t.kind.as_str()).collect();
        assert_eq!(kinds, vec![kind], "for_files({file})");
    }
    assert_eq!(crate::language::skill_for_path("Makefile"), None);
    assert_eq!(
        crate::language::skill_for_path("src/**/*.kt"),
        Some("kotlin")
    );
}

#[test]
fn rust_registry_domains_match_the_lint() {
    let rust = by_id("rust").expect("rust row");
    for host in ["crates.io", "index.crates.io", "static.crates.io"] {
        assert!(rust.registry_domains.contains(&host), "rust lacks {host}");
    }
    let python = by_id("python").expect("python row");
    for host in ["pypi.org", "files.pythonhosted.org"] {
        assert!(
            python.registry_domains.contains(&host),
            "python lacks {host}"
        );
    }
}
