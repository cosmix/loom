//! Overlap and containment of `files:` and `owns:` entries, dynamic route directories included.

use super::{glob_prefixes_overlap, matches_declared_files};

fn assert_overlap(a: &str, b: &str, expected: bool) {
    assert_eq!(glob_prefixes_overlap(a, b), expected, "{a} against {b}");
    assert_eq!(glob_prefixes_overlap(b, a), expected, "{b} against {a}");
}

#[test]
fn distinct_files_of_a_bracketed_directory_do_not_overlap() {
    assert_overlap("app/[id]/page.tsx", "app/[id]/layout.tsx", false);
    assert_overlap("app/[id]/page.tsx", "app/about/page.tsx", false);
    assert_overlap("app/[id]/page.tsx", "app/[slug]/page.tsx", false);
    assert_overlap("pages/[...path].py", "pages/about.py", false);
    assert_overlap("routes/[id]/**", "routes/about/**", false);
    assert_overlap("routes/[id]/*.go", "routes/[slug]/*.go", false);
}

#[test]
fn a_bracketed_path_still_meets_what_holds_or_matches_it() {
    assert_overlap("app/[id]/page.tsx", "app/[id]/page.tsx", true);
    assert_overlap("app/[id]", "app/[id]/page.tsx", true);
    assert_overlap("app/[id]/**", "app/[id]/page.tsx", true);
    assert_overlap("app/**/*.tsx", "app/[id]/page.tsx", true);
    assert_overlap("app/[id]/*.tsx", "app/[id]", true);
    assert_overlap("app/[[...slug]]/**", "app/[[...slug]]/page.tsx", true);
}

#[test]
fn a_character_class_overlaps_a_file_it_matches() {
    assert_overlap("src/file[0-9].py", "src/file1.py", true);
    assert_overlap("app/[id]/page.tsx", "app/i/page.tsx", true);
    assert_overlap("src/file[0-9].py", "src/filex.py", false);
}

#[test]
fn true_globs_stay_conservative() {
    assert_overlap("**/x", "src/store/load.py", true);
    assert_overlap("**/*.rs", "**/*.md", true);
    assert_overlap("src/st*", "src/store/load.py", true);
    assert_overlap("src/file[0-9]*.py", "src/file1.py", true);
    assert_overlap("src/store/**", "src/store/load.py", true);
    assert_overlap("src/store", "src/storefront", false);
}

#[test]
fn a_bracketed_directory_in_files_holds_its_own_files() {
    let files = vec!["app/[id]/**".to_string()];
    assert!(matches_declared_files("app/[id]/page.tsx", &files));
    assert!(matches_declared_files("app/[id]/*.tsx", &files));
    assert!(!matches_declared_files("app/about/page.tsx", &files));
    let exact = vec!["web/[locale]/index.ts".to_string()];
    assert!(matches_declared_files("web/[locale]/index.ts", &exact));
    let class = vec!["src/file[0-9].py".to_string()];
    assert!(matches_declared_files("src/file1.py", &class));
}
