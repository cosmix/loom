use super::{lex, parse, Command, ParseError, Parsed, Terminator, Token};

fn parsed(src: &str) -> Parsed {
    parse(src).unwrap_or_else(|err| panic!("{src:?} must parse: {err}"))
}

fn some_command(src: &str, pred: impl Fn(&Command) -> bool) -> bool {
    parsed(src).commands.iter().any(pred)
}

fn invokes(src: &str, program: &str) -> bool {
    some_command(src, |c| c.invokes(program))
}

fn has_arg(src: &str, program: &str, arg: &str) -> bool {
    some_command(src, |c| c.invokes(program) && c.has_arg(arg))
}

fn traversal(word: &str) -> bool {
    word.contains("../..")
}

/// The first word values of every command, in order.
fn programs(src: &str) -> Vec<String> {
    parsed(src)
        .commands
        .iter()
        .map(|c| c.words.first().map_or(String::new(), |w| w.value.clone()))
        .collect()
}

// --- Scanner fixes -----------------------------------------------------------

#[test]
fn ansi_c_backslash_escapes_the_quote() {
    let p = parsed(r"echo $'\'' ; git add -A #'");
    assert_eq!(p.commands[0].words[1].value, "'");
    assert!(p.commands[1].invokes("git") && p.commands[1].has_arg("-A"));
    assert_eq!(p.commands.len(), 2, "the trailing #' is a comment");
}

#[test]
fn ansi_c_and_locale_quotes_drop_the_dollar() {
    assert!(has_arg("git $'commit' -m x", "git", "commit"));
    assert!(has_arg("git $\"commit\" -m x", "git", "commit"));
    let tokens = lex("echo $'a\\nb'");
    assert_eq!(tokens[1], Token::Word(word_value(&tokens[1], "a\nb")));
}

fn word_value(token: &Token, expected: &str) -> super::Word {
    match token {
        Token::Word(word) if word.value == expected => word.clone(),
        other => panic!("expected the word {expected:?}, got {other:?}"),
    }
}

#[test]
fn a_quoted_heredoc_operator_opens_nothing() {
    assert_eq!(programs("echo '<<EOF'\ngit add -A"), ["echo", "git"]);
    assert_eq!(programs("echo a<<<EOF\ngit add -A"), ["echo", "git"]);
}

#[test]
fn heredoc_body_text_is_never_a_command() {
    let p = parsed("cat <<EOF\ngit add -A\nEOF\nls");
    assert_eq!(programs("cat <<EOF\ngit add -A\nEOF\nls"), ["cat", "ls"]);
    assert_eq!(p.commands[0].heredocs[0].body, "git add -A");
}

#[test]
fn heredoc_without_terminator_runs_to_the_end() {
    let p = parsed("cat <<EOF\nbody\nmore");
    assert_eq!(p.commands.len(), 1);
    assert_eq!(p.commands[0].heredocs[0].body, "body\nmore");
}

#[test]
fn heredoc_marker_spellings_set_quoted() {
    for (src, quoted) in [
        ("cat <<EOF\nx\nEOF", false),
        ("cat <<'EOF'\nx\nEOF", true),
        ("cat <<\"EOF\"\nx\nEOF", true),
        ("cat <<\\EOF\nx\nEOF", true),
        ("cat <<'E'OF\nx\nEOF", true),
    ] {
        let heredoc = &parsed(src).commands[0].heredocs[0];
        assert_eq!(heredoc.delimiter, "EOF", "{src:?}");
        assert_eq!(heredoc.quoted, quoted, "{src:?}");
        assert_eq!(heredoc.body, "x", "{src:?}");
    }
}

#[test]
fn dash_heredoc_strips_leading_tabs() {
    let heredoc = &parsed("cat <<-EOF\n\tone\n\t\ttwo\n\tEOF\nls").commands[0].heredocs[0];
    assert!(heredoc.strip_tabs);
    assert_eq!(heredoc.body, "one\ntwo");
}

#[test]
fn a_heredoc_inside_a_substitution_ends_with_it() {
    let p = parsed("x=$(cat <<'EOF'\nbody ' )\nEOF)\nloom stage complete s");
    let last = p.commands.last().expect("commands");
    assert!(last.invokes("loom") && last.depth == 0, "{:?}", p.commands);
    let cat = p.commands.iter().find(|c| c.invokes("cat")).expect("cat");
    assert_eq!(cat.depth, 1);
    assert_eq!(cat.heredocs[0].body, "body ' )");
}

#[test]
fn line_continuation_joins_lines() {
    assert!(has_arg("git \\\nadd -A", "git", "add"));
    assert!(invokes("git\\\nadd", "gitadd"));
}

#[test]
fn quoted_text_is_never_a_command_or_comment() {
    assert!(!invokes("echo 'git add -A'", "git"));
    assert!(!invokes("echo \"x; git add -A\"", "git"));
    assert_eq!(parsed("echo a#b # c").commands[0].words.len(), 2);
}

#[test]
fn unterminated_text_is_a_parse_error() {
    for src in ["git add 'x", "echo \"x", "echo $'x", "echo `x", "echo $(x"] {
        assert_eq!(parse(src), Err(ParseError::Unterminated), "{src:?}");
    }
    assert!(
        !lex("git add 'x").is_empty(),
        "lex ignores the unterminated flag"
    );
}

#[test]
fn literal_dollar_is_reported() {
    assert!(parsed("echo '$HOME'").literal_dollar);
    assert!(parsed("echo \\$HOME").literal_dollar);
    assert!(parsed("echo a$ b").literal_dollar);
    assert!(!parsed("echo $HOME \"$PWD\" ${X}").literal_dollar);
}

// --- Old lexer view ----------------------------------------------------------

#[test]
fn lex_keeps_its_token_shapes() {
    let tokens = lex("a 2>&1 | b\nc");
    let shapes: Vec<String> = tokens
        .iter()
        .map(|t| match t {
            Token::Word(w) => w.value.clone(),
            Token::Control(op) | Token::Redirect(op) => (*op).to_string(),
        })
        .collect();
    assert_eq!(shapes, ["a", ">&", "1", "|", "b", ";", "c"]);
}

// --- Commands, redirects and terminators ---------------------------------------

#[test]
fn terminators_name_the_separator() {
    let p = parsed("a && b || c | d |& e & f ;; g\nh; i");
    let terminators: Vec<Terminator> = p.commands.iter().map(|c| c.terminator).collect();
    use Terminator::*;
    assert_eq!(
        terminators,
        [And, Or, Pipe, PipeAmp, Background, Semi, Newline, Semi, End]
    );
}

#[test]
fn redirects_carry_descriptor_and_glue() {
    let p = parsed("loom check s --criterion 2 > log 2>err x>y");
    let c = &p.commands[0];
    assert!(c.has_arg("2"));
    let r: Vec<(Option<u32>, bool, String)> = c
        .redirects
        .iter()
        .map(|r| {
            (
                r.fd,
                r.glued,
                r.target.as_ref().map_or(String::new(), |t| t.value.clone()),
            )
        })
        .collect();
    assert_eq!(
        r,
        [
            (None, false, "log".into()),
            (Some(2), true, "err".into()),
            (None, true, "y".into())
        ]
    );
}

#[test]
fn nested_commands_follow_their_holder_one_level_deeper() {
    let p = parsed("echo $(git add -A) `ls` (cd x && pwd)");
    let depths: Vec<(String, u8)> = p
        .commands
        .iter()
        .map(|c| (c.words[0].value.clone(), c.depth))
        .collect();
    let expected = [("echo", 0), ("git", 1), ("ls", 1), ("cd", 1), ("pwd", 1)];
    assert_eq!(depths, expected.map(|(w, d)| (w.to_string(), d)));
}

#[test]
fn a_case_pattern_paren_changes_no_depth() {
    let p = parsed("case x in a) git add -A;; esac; ls");
    assert!(p.commands.iter().all(|c| c.depth == 0), "{:?}", p.commands);
    assert!(p.commands.iter().any(|c| c.invokes("git")));
}

// --- Effective command -------------------------------------------------------

#[test]
fn wrappers_keywords_and_assignments_unwrap() {
    for src in [
        "sudo git commit",
        "env -u LOOM_MAIN_AGENT_PID git commit",
        "GIT_DIR=/x git status",
        "timeout 60 git commit -m x",
        "nice -n 10 git commit",
        "sudo env FOO=bar timeout 5 git commit",
        "exec -a mygit git commit -m x",
        "doas -u root git commit -m x",
        "setsid -f git commit -m x",
        "exec setsid sudo git commit -m x",
        "builtin git commit",
        "if git commit -m x; then :; fi",
        "{ git commit -m x; }",
        "/usr/bin/git commit",
        "npx -p pkg git commit",
    ] {
        assert!(invokes(src, "git"), "{src:?}");
    }
    assert!(invokes("xargs -n 1 grep foo", "grep"));
    assert!(invokes("xargs -I {} grep x {}", "grep"));
    assert!(invokes("while read -r f; do grep x \"$f\"; done", "grep"));
}

#[test]
fn env_value_flags_never_become_the_command() {
    for src in [
        "env --unset LOOM_MAIN_AGENT_PID git commit",
        "env -C /repo git commit",
        "env --chdir /repo git commit",
        "env -S 'FOO=1' git commit",
        "env --split-string FOO=1 git commit",
    ] {
        assert!(invokes(src, "git"), "{src:?}");
    }
    assert_eq!(parsed("env -C /repo").commands[0].program(), None);
}

#[test]
fn env_split_strings_are_spliced() {
    for src in [
        "env -S 'git add -A'",
        "env -S'git add -A'",
        "env --split-string 'git add -A'",
        "env --split-string='git add -A'",
        "sudo env -u X -S 'git add -A' extra",
    ] {
        assert!(has_arg(src, "git", "-A"), "{src:?}");
    }
    let p = parsed("env -S 'loom stage block x' $(y)");
    assert_eq!(
        programs("env -S 'loom stage block x' $(y)"),
        ["env", "loom", "y"]
    );
    assert_eq!(p.commands[1].depth, 1);
    assert!(!has_arg("printf -S 'git add -A'", "git", "-A"));
    let depth3 = "env -S \"bash -c \\\"sh -c 'git commit'\\\"\"";
    assert!(has_arg(depth3, "git", "commit"));
    let depth5 = nested(&["env -S"; 5], "git commit");
    assert_eq!(parse(&depth5), Err(ParseError::SpliceTooDeep));
}

#[test]
fn eval_is_not_transparent() {
    assert!(invokes("eval \"git commit\"", "eval"));
    assert!(!invokes("eval \"git commit\"", "git"));
}

#[test]
fn an_arg_taking_flag_never_crosses_a_separator() {
    let p = parsed("env -u; git commit");
    assert_eq!(p.commands[0].program(), None);
    assert!(p.commands[1].invokes("git"));
}

#[test]
fn args_and_pairs_read_after_the_program() {
    let p = parsed("loom stage complete x");
    let c = &p.commands[0];
    assert_eq!(c.program(), Some("loom"));
    assert!(c.has_arg_pair("stage", "complete"));
    assert!(!c.has_arg_pair("complete", "stage"));
    assert_eq!(c.args().len(), 3);
}

// --- Prose stays data --------------------------------------------------------

const QUOTED_BRIEF: &str = "report render 'Fix the bug.\nDo NOT run git at all (no git add, no git commit).\nimport { helper } from \"../../../src/y\";\nARR.find((c) => c.k === k)\n' --format text --output report.txt --quiet";

#[test]
fn a_quoted_brief_stays_one_word() {
    let p = parsed(QUOTED_BRIEF);
    assert_eq!(p.commands.len(), 1);
    assert_eq!(p.commands[0].words.len(), 8);
    assert!(!invokes(QUOTED_BRIEF, "git") && !invokes(QUOTED_BRIEF, "find"));
    assert!(!p.has_plain_word(traversal));
}

#[test]
fn plain_words_exclude_prose() {
    assert!(
        !parsed("loom memory note \"a path like ../../../src/y is bad\"").has_plain_word(traversal)
    );
    assert!(parsed("cat ../../foo").has_plain_word(traversal));
    assert!(parsed("GIT_DIR=/x git status").has_plain_word(|w| w.starts_with("GIT_DIR=")));
    assert!(
        !parsed("echo \"See $(pwd) and import from ../../../src/y\"").has_plain_word(traversal)
    );
    assert!(
        !parsed("echo \"Fix it. Use `pwd`; import from ../../../src/y\"").has_plain_word(traversal)
    );
}

#[test]
fn substitutions_inside_double_quotes_parse() {
    assert!(invokes("echo \"today is $(date)\"", "date"));
    assert!(invokes("echo \"today is `date` ok\"", "date"));
    assert!(has_arg("echo $(git commit)", "git", "commit"));
}

// --- sh -c splices -----------------------------------------------------------

#[test]
fn shell_scripts_are_spliced() {
    assert!(has_arg("bash -c 'git commit -m wip'", "git", "commit"));
    assert!(parsed("sh -c 'cat ../../foo'").has_plain_word(traversal));
    assert!(has_arg("sh -c 'git -C /other status'", "git", "-C"));
    assert!(has_arg("bash -lc 'git commit'", "git", "commit"));
    assert!(has_arg("exec bash -c 'git commit'", "git", "commit"));
    assert!(!has_arg("notashell -c 'git commit'", "git", "commit"));
    let p = parsed("bash -c 'git commit'");
    assert_eq!(p.commands[1].depth, 1);
}

#[test]
fn a_spliced_script_keeps_its_source_position() {
    assert_eq!(programs("bash $(a) -c 'b' $(c)"), ["bash", "a", "b", "c"]);
}

/// `script` wrapped in each of `runners` in turn (innermost first), as one
/// single-quoted argument.
fn nested(runners: &[&str], script: &str) -> String {
    runners.iter().fold(script.to_string(), |inner, runner| {
        format!("{runner} '{}'", inner.replace('\'', r"'\''"))
    })
}

#[test]
fn splices_are_bounded() {
    assert!(has_arg("bash -c \"sh -c 'git commit'\"", "git", "commit"));
    let depth3 = "bash -c \"bash -c \\\"bash -c 'git commit'\\\"\"";
    assert!(has_arg(depth3, "git", "commit"));
    let depth4 = nested(&["bash -c"; 4], "git commit");
    assert!(has_arg(&depth4, "git", "commit"));
    let depth5 = nested(&["bash -c"; 5], "git commit");
    assert_eq!(parse(&depth5), Err(ParseError::SpliceTooDeep));
}

#[test]
fn spliced_scripts_have_a_byte_limit() {
    let long = format!("bash -c '{}'", "x".repeat(131073));
    assert_eq!(parse(&long), Err(ParseError::SpliceTooLong));
    let filler = "echo hi;".repeat((100_000 - "git commit".len()) / 8);
    let padding = " ".repeat(100_000 - "git commit".len() - filler.len());
    let within = format!("bash -c '{filler}{padding}git commit'");
    assert_eq!(within.len(), "bash -c ''".len() + 100_000);
    assert!(has_arg(&within, "git", "commit"));
}

#[test]
fn a_huge_deeply_nested_splice_is_refused_quickly() {
    let deep = nested(&["bash -c"; 8], &"x".repeat(1 << 20));
    let started = std::time::Instant::now();
    let refused = parse(&deep);
    assert!(started.elapsed() < std::time::Duration::from_secs(5));
    assert!(matches!(
        refused,
        Err(ParseError::SpliceTooLong | ParseError::SpliceTooDeep | ParseError::TooLarge)
    ));
}

#[test]
fn deep_substitution_nesting_is_refused_not_overflowed() {
    let deep = format!("{}x{}", "$(".repeat(200), ")".repeat(200));
    assert_eq!(parse(&deep), Err(ParseError::SpliceTooDeep));
    assert!(!lex(&deep).is_empty());
}

// --- Groups and pipelines ----------------------------------------------------

fn index_of(p: &Parsed, first: &str) -> usize {
    p.commands
        .iter()
        .position(|c| c.words.first().is_some_and(|w| w.value == first))
        .unwrap_or_else(|| panic!("no command starts with {first}"))
}

#[test]
fn groups_list_enclosing_closers_innermost_first() {
    let p = parsed("if x; then { loom a; echo; } 2>&1 | rg y; fi");
    let (brace, fi) = (index_of(&p, "}"), index_of(&p, "fi"));
    let loom = p
        .commands
        .iter()
        .position(|c| c.invokes("loom"))
        .expect("loom");
    assert_eq!(p.commands[loom].groups, [brace, fi]);
    assert_eq!(p.commands[brace].groups, [fi]);
    assert_eq!(p.commands[brace].redirects[0].op, ">&");
    assert_eq!(p.commands[brace].terminator, Terminator::Pipe);
    assert!(p.commands[fi].effective().is_empty());
    assert!(p.commands[fi].groups.is_empty());
}

#[test]
fn loops_and_nesting_group() {
    let p = parsed("for f in a; do while x; do loom b; done; done");
    let loom = p
        .commands
        .iter()
        .position(|c| c.invokes("loom"))
        .expect("loom");
    let closers: Vec<usize> = p
        .commands
        .iter()
        .enumerate()
        .filter(|(_, c)| c.words.first().is_some_and(|w| w.value == "done"))
        .map(|(i, _)| i)
        .collect();
    assert_eq!(p.commands[loom].groups, [closers[0], closers[1]]);
    assert_eq!(
        p.commands[0].groups,
        [closers[1]],
        "the opener is inside its group"
    );
}

#[test]
fn unclosed_and_quoted_groups_contribute_nothing() {
    assert!(parsed("{ loom a").commands[0].groups.is_empty());
    let p = parsed("{ loom a; '}' x; }");
    let brace = p.commands.len() - 1;
    assert_eq!(p.commands[0].groups, [brace]);
    assert_eq!(p.commands[1].groups, [brace]);
}

#[test]
fn pipelines_join_siblings_at_one_depth() {
    let p = parsed("a && b | c");
    assert_eq!(p.pipeline(2), [1, 2]);
    assert_eq!(p.pipeline(0), [0]);
    let p = parsed("a $(x) | b");
    assert_eq!(p.pipeline(2), [0, 2]);
    assert_eq!(p.pipeline(0), [0, 2]);
    let p = parsed("{ loom s; } 2>&1 | tail -3");
    let brace = index_of(&p, "}");
    assert_eq!(p.pipeline(brace), [brace, brace + 1]);
}

/// The index of the wordless command closing the innermost subshell around
/// `first`.
fn subshell_closer(p: &Parsed, first: &str) -> usize {
    let closer = *p.commands[index_of(p, first)]
        .groups
        .first()
        .expect("inside a subshell");
    assert!(p.commands[closer].words.is_empty());
    closer
}

#[test]
fn a_pipe_after_a_subshell_stays_at_the_enclosing_depth() {
    let p = parsed("(cat big.txt) | wc -l");
    let closer = subshell_closer(&p, "cat");
    assert_eq!(p.commands[closer].depth, 0);
    assert_eq!(p.commands[closer].terminator, Terminator::Pipe);
    assert_eq!(p.pipeline(closer), [closer, index_of(&p, "wc")]);
    let p = parsed("a | (b) | c");
    let closer = subshell_closer(&p, "b");
    assert_eq!(p.pipeline(0), [0, closer, index_of(&p, "c")]);
    let p = parsed("(loom x) &");
    let closer = subshell_closer(&p, "loom");
    assert_eq!(p.commands[closer].terminator, Terminator::Background);
}

#[test]
fn a_redirect_after_a_subshell_belongs_to_its_closer() {
    let p = parsed("(git status; loom x) 2>&1 | head");
    let closer = subshell_closer(&p, "loom");
    assert_eq!(p.commands[index_of(&p, "git")].groups, [closer]);
    assert_eq!(p.commands[closer].redirects[0].op, ">&");
    assert_eq!(p.commands[closer].terminator, Terminator::Pipe);
    let p = parsed("(loom x) > log; echo");
    let closer = subshell_closer(&p, "loom");
    assert_eq!(p.commands[closer].redirects[0].op, ">");
    assert!(p.commands[index_of(&p, "echo")].groups.is_empty());
}

#[test]
fn subshells_and_groups_nest_innermost_first() {
    let p = parsed("{ (loom a; (b) | c) | d; } 2>&1");
    let brace = index_of(&p, "}");
    let inner = subshell_closer(&p, "b");
    let outer = subshell_closer(&p, "loom");
    assert_eq!(p.commands[index_of(&p, "b")].groups, [inner, outer, brace]);
    assert_eq!(p.commands[index_of(&p, "c")].groups, [outer, brace]);
    assert_eq!(p.commands[outer].groups, [brace]);
    assert_eq!(p.commands[inner].depth, 1);
}

#[test]
fn an_unredirected_subshell_adds_no_closer() {
    assert_eq!(programs("(cd x && pwd); ls"), ["cd", "pwd", "ls"]);
    assert!(parsed("(a) && b")
        .commands
        .iter()
        .all(|c| c.groups.is_empty()));
    let p = parsed("{ (loom a); b; } | grep x");
    let brace = index_of(&p, "}");
    assert_eq!(p.commands[index_of(&p, "loom")].groups, [brace]);
    assert_eq!(p.commands.len(), 5, "{:?}", p.commands);
    let p = parsed("echo $( (x) | y )");
    let closer = subshell_closer(&p, "x");
    assert_eq!(
        (p.commands[closer].depth, p.commands[closer].terminator),
        (1, Terminator::Pipe)
    );
}
