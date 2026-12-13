use super::*;

#[test]
fn codex_generic_word_alone_with_repo_marker_stays_silent() {
    if skip_unless_python3(
        "hooks_skill_trigger::codex_generic_word_alone_with_repo_marker_stays_silent",
    ) {
        return;
    }
    let home = FakeHome::new();
    home.add_go_project();
    let (_hook_dir, hook) = install_hook();

    // `context` is the only matching generic keyword (score 1, keyword-only).
    // The Go project marker used to add the second point that cleared
    // MIN_SCORE by itself; a repo marker is never evidence now, only an
    // ordering tie-breaker among already-qualified skills, so a lone generic
    // word plus it must stay silent (report section 4.4).
    let out = run_hook(&hook, &home, "context", None, true);
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    assert!(
        out.stdout.trim().is_empty(),
        "a lone generic keyword plus a repo marker should not qualify: {}",
        out.stdout
    );
}

#[test]
fn codex_single_word_alone_stays_silent() {
    if skip_unless_python3("hooks_skill_trigger::codex_single_word_alone_stays_silent") {
        return;
    }
    let home = FakeHome::new();
    home.add_go_project();
    let (_hook_dir, hook) = install_hook();

    let out = run_hook(&hook, &home, "refactor", None, true);
    assert_eq!(out.code, 0, "stderr={}", out.stderr);
    assert!(
        out.stdout.trim().is_empty(),
        "a single word without its own marker should not qualify: {}",
        out.stdout
    );
}

#[test]
fn codex_exact_name_beside_its_own_marker_names_the_path() {
    if skip_unless_python3(
        "hooks_skill_trigger::codex_exact_name_beside_its_own_marker_names_the_path",
    ) {
        return;
    }
    let home = FakeHome::new();
    home.add_go_project();
    let (_hook_dir, hook) = install_hook();

    let exact = run_hook(&hook, &home, "golang", None, true);
    assert_eq!(exact.code, 0, "stderr={}", exact.stderr);
    let ctx = additional_context(&exact.stdout);
    let path = home.catalog_skill_md("loom-golang");
    let line = assert_skill_line(&ctx, "loom-golang", &path);
    assert!(line.contains("repo:golang"), "missing marker: {line}");
    assert_no_retired_wording(&ctx);
}

#[test]
fn codex_ignores_requests_without_keywords() {
    if skip_unless_python3("hooks_skill_trigger::codex_ignores_requests_without_keywords") {
        return;
    }
    let home = FakeHome::new();
    home.add_go_project();
    let (_hook_dir, hook) = install_hook();

    let no_keyword = run_hook(&hook, &home, "make changes", None, true);
    assert_eq!(no_keyword.code, 0, "stderr={}", no_keyword.stderr);
    assert!(
        no_keyword.stdout.trim().is_empty(),
        "unexpected: {}",
        no_keyword.stdout
    );
}

#[test]
fn codex_generic_collisions_print_a_plain_path_line() {
    if skip_unless_python3("hooks_skill_trigger::codex_generic_collisions_print_a_plain_path_line")
    {
        return;
    }
    let home = FakeHome::new();
    home.add_go_project();
    let (_hook_dir, hook) = install_hook();
    // Each generic keyword scores one point, so this reaches MIN_SCORE without
    // relying on project discovery.
    let collision = run_hook(&hook, &home, "context pointer", None, true);
    assert_eq!(collision.code, 0, "stderr={}", collision.stderr);
    let ctx = additional_context(&collision.stdout);
    assert_skill_line(&ctx, "loom-golang", &home.catalog_skill_md("loom-golang"));
    assert_no_retired_wording(&ctx);
}
