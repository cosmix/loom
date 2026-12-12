//! One test per language row, the `for_id` and `for_path` lookups, and a pass over real files.

use std::fs;
use std::path::{Path, PathBuf};

use super::tests::render;
use super::{lex_spans, Span, SpanKind, Syntax};
use crate::language::registry::LANGUAGES;
use crate::testrun::languages;

#[test]
fn rust_literals_and_lifetimes() {
    assert_eq!(render("r#\"a\"b\"#", "rust"), ["lit:r#\"a\"b\"#"]);
    assert!(render("fn f<'a>(x: &'a str)", "rust").is_empty());
    assert_eq!(render("'\"'", "rust"), ["lit:'\"'"]);
    assert_eq!(render("b'('", "rust"), ["lit:'('"]);
    assert_eq!(render("// x (\n y", "rust"), ["line:// x ("]);
}

#[test]
fn go_backtick_has_no_escapes() {
    assert_eq!(
        render("s := `C:\\` /* c */", "go"),
        ["lit:`C:\\`", "block:/* c */"]
    );
}

#[test]
fn python_triple_quotes_comments_and_open_quote() {
    assert_eq!(
        render("\"\"\"We assert it.\"\"\"\n# c\n'it\nx", "python"),
        ["lit:\"\"\"We assert it.\"\"\"", "line:# c", "lit:'it"]
    );
}

#[test]
fn javascript_regex_literals_and_division() {
    assert_eq!(
        render("expect(s).toMatch(/\\(/);", "javascript"),
        ["lit:/\\(/"]
    );
    assert_eq!(
        render("expect(s).toMatch(/\"/);", "javascript"),
        ["lit:/\"/"]
    );
    assert!(render("a / b / c", "javascript").is_empty());
    assert_eq!(render("const r = a / b; // x", "javascript"), ["line:// x"]);
}

#[test]
fn javascript_slash_after_a_tag_opener_or_postfix_operator_is_division() {
    let cases: [(&str, &[&str]); 7] = [
        (
            "const x = <b>1</b>; expect(x).toBe(\"a/b\");",
            &["lit:\"a/b\""],
        ),
        ("expect(<p>a</p>).toBe(y); // don't", &["line:// don't"]),
        ("<div>\n  </div>; f(\"a/b\");", &["lit:\"a/b\""]),
        ("n = i++ / 2; expect(n).toBe(a / b);", &[]),
        ("n = i-- / 2; expect(n).toBe(a / b);", &[]),
        ("n = a! / 2; expect(n).toBe(a / b);", &[]),
        ("n = f(x)! / y[0]! / 2;", &[]),
    ];
    for (content, spans) in cases {
        assert_eq!(render(content, "typescript"), spans, "{content}");
    }
}

#[test]
fn javascript_regex_still_opens_after_negation_and_binary_operators() {
    for content in [
        "!/a b/.test(x)",
        "f(!/a b/.test(x))",
        "return!/a b/.test(x)",
        "a != /a b/",
        "a + /a b/",
        "a + +/a b/",
    ] {
        assert_eq!(render(content, "javascript"), ["lit:/a b/"], "{content}");
    }
}

#[test]
fn java_text_block() {
    assert_eq!(
        render("s = \"\"\"\na \" b\n\"\"\"; // c", "java"),
        ["lit:\"\"\"\na \" b\n\"\"\"", "line:// c"]
    );
}

#[test]
fn kotlin_raw_string() {
    assert_eq!(
        render("assertEquals(\"\"\"5\" (\"\"\", s)", "kotlin"),
        ["lit:\"\"\"5\" (\"\"\""]
    );
}

#[test]
fn scala_symbols_and_chars() {
    assert!(render("s == 'sym", "scala").is_empty());
    assert_eq!(render("'a'", "scala"), ["lit:'a'"]);
}

#[test]
fn csharp_verbatim_string() {
    assert_eq!(render("@\"C:\\dir\\\"", "csharp"), ["lit:@\"C:\\dir\\\""]);
}

#[test]
fn c_and_cpp_digit_separators() {
    for id in ["c", "cpp"] {
        assert!(render("1'000 + 0xFF'FF", id).is_empty(), "syntax {id}");
        assert_eq!(render("'a'", id), ["lit:'a'"], "syntax {id}");
    }
}

#[test]
fn ruby_block_and_line_comments() {
    assert_eq!(
        render("=begin\ntext\n=end\nx = 1 # c", "ruby"),
        ["block:=begin\ntext\n=end", "line:# c"]
    );
}

#[test]
fn php_has_three_comment_forms() {
    assert_eq!(
        render("# c\n// c\n/* c */", "php"),
        ["line:# c", "line:// c", "block:/* c */"]
    );
}

#[test]
fn swift_nested_comment_and_text_block() {
    assert_eq!(
        render("/* /* a */ */ \"\"\"\nx\n\"\"\"", "swift"),
        ["block:/* /* a */ */", "lit:\"\"\"\nx\n\"\"\""]
    );
}

#[test]
fn elixir_heredoc_strings_and_comments() {
    assert_eq!(
        render("\"\"\"\n# doc\n\"\"\" # c", "elixir"),
        ["lit:\"\"\"\n# doc\n\"\"\"", "line:# c"]
    );
}

#[test]
fn dart_triple_quotes_and_nested_comment() {
    assert_eq!(
        render("'''a ' b''' /* /* x */ */", "dart"),
        ["lit:'''a ' b'''", "block:/* /* x */ */"]
    );
}

#[test]
fn hash_apostrophes_and_leaders_need_a_boundary() {
    assert_eq!(render("echo don't # note", "hash"), ["line:# note"]);
    assert!(render("a#b", "hash").is_empty());
    assert!(render("title: don't stop\nnext: isn't", "hash").is_empty());
}

#[test]
fn hash_quote_after_a_glob_or_dollar_opens_the_literal() {
    assert_eq!(
        render("[[ \"$a\" == *'Docs root:'* ]] # c", "hash"),
        ["lit:\"$a\"", "lit:'Docs root:'", "line:# c"]
    );
    assert_eq!(
        render("x=${line##*'saved to: '}\necho $'a: '", "hash"),
        ["lit:'saved to: '", "lit:'a: '"]
    );
}

#[test]
fn hash_closer_after_a_glob_or_dollar_inside_a_word_opens_nothing() {
    for content in ["grep -e'^$' f # c", "grep -e'a*' f # c"] {
        assert_eq!(render(content, "hash"), ["line:# c"], "{content}");
    }
}

#[test]
fn toml_triple_quoted_string_holds_no_comment() {
    assert_eq!(
        render("k = \"\"\"a\n#b\"\"\"", "toml"),
        ["lit:\"\"\"a\n#b\"\"\""]
    );
}

#[test]
fn css_and_scss_comments() {
    assert_eq!(render("a { b: \"/*\"; } // x", "css"), ["lit:\"/*\""]);
    assert_eq!(
        render("// x\n/* y */", "scss"),
        ["line:// x", "block:/* y */"]
    );
}

#[test]
fn markup_comments_only() {
    assert_eq!(
        render("<p>TODO</p> <!-- FIXME -->", "markup"),
        ["block:<!-- FIXME -->"]
    );
}

#[test]
fn sql_literal_holds_dashes() {
    assert_eq!(
        render("select 'a--b' -- c", "sql"),
        ["lit:'a--b'", "line:-- c"]
    );
}

#[test]
fn for_path_maps_extensions_and_file_names() {
    let id = |name: &str| Syntax::for_path(Path::new(name)).map(Syntax::id);
    assert_eq!(id("a.ts"), Some("javascript"));
    assert_eq!(id("a.pyi"), Some("python"));
    assert_eq!(id("Dockerfile"), Some("hash"));
    assert_eq!(id("dir/Makefile"), Some("hash"));
    for name in ["a.md", "a.json", "a.txt", "noext"] {
        assert_eq!(id(name), None, "{name}");
    }
}

#[test]
fn typescript_shares_the_javascript_syntax() {
    let typescript = Syntax::for_id("typescript").expect("typescript");
    let javascript = Syntax::for_id("javascript").expect("javascript");
    assert_eq!(typescript.id(), javascript.id());
    assert!(Syntax::for_id("markdown").is_none());
}

/// Real-file roots relative to the crate, with the extensions sampled in each.
const SAMPLES: &[(&str, &[&str])] = &[
    ("src/verify", &["rs"]),
    ("src/hooks", &["rs"]),
    ("../web/src", &["ts", "tsx"]),
    ("../loom-hooks", &["sh"]),
    ("../scripts", &["py"]),
];

/// Files left out of the sample, each for a documented limit of the lexer.
const SKIPPED: &[&str] = &[
    // JSX text holding `loom/*` reads as a block comment opener.
    "web/src/plan/run/abandon-dialog.tsx",
];

fn walk(dir: &Path, extensions: &[&str], files: &mut Vec<PathBuf>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.expect("directory entry").path();
        if path.is_dir() {
            walk(&path, extensions, files);
        } else if path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extensions.contains(&extension))
        {
            files.push(path);
        }
    }
}

/// Whether a span that reaches the end of the file is closed there by its own closer.
fn closed(content: &str, span: &Span) -> bool {
    let text = &content[span.start..span.end];
    match span.kind {
        SpanKind::LineComment => true,
        SpanKind::BlockComment => text.ends_with("*/"),
        SpanKind::Literal => text.len() > 1 && text.ends_with(['"', '\'', '`', '#', '/']),
    }
}

fn is_closed_at_end(path: &Path) -> bool {
    let content = fs::read_to_string(path).expect("readable source file");
    let syntax = Syntax::for_path(path).expect("sampled file has a syntax");
    lex_spans(&content, syntax)
        .last()
        .filter(|span| span.end == content.len())
        .is_none_or(|span| closed(&content, span))
}

#[test]
fn no_real_file_leaves_a_span_open_at_end_of_file() {
    let manifest = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut open = Vec::new();
    for (root, extensions) in SAMPLES {
        let mut files = Vec::new();
        walk(&manifest.join(root), extensions, &mut files);
        open.extend(files.into_iter().filter(|path| {
            !SKIPPED.iter().any(|skipped| path.ends_with(skipped)) && !is_closed_at_end(path)
        }));
    }
    assert!(open.is_empty(), "spans left open at end of file: {open:#?}");
}

#[test]
fn ruby_regex_literals_hold_quotes_and_leave_later_strings_intact() {
    assert_eq!(
        render(
            "expect(s).to match(/can't/)\n  puts 'see # TODO: list'\n",
            "ruby"
        ),
        ["lit:/can't/", "lit:'see # TODO: list'"]
    );
    for content in [
        "match(/x'/)",
        "x =~ /x'/",
        "when /x'/",
        "split /x'/",
        "return /x'/ if y",
        "s.scan /x'/",
    ] {
        assert_eq!(render(content, "ruby"), ["lit:/x'/"], "{content}");
    }
}

#[test]
fn ruby_division_and_operator_symbols_open_no_regex() {
    for content in [
        "a / b / c",
        "a/b/c",
        "x /= 2; y / 3",
        "10 /2 + 6 /3",
        "f(x) /2 /3",
        "a[0] /2 /3",
    ] {
        assert!(render(content, "ruby").is_empty(), "{content}");
    }
    assert_eq!(render("ops = [:+, :/, \"a/b\"]", "ruby"), ["lit:\"a/b\""]);
}

#[test]
fn ruby_and_elixir_character_literals_open_no_string() {
    for content in [
        "assert hd(cs) == ?'\nassert x == 1\n",
        "assert hd(cs) == ?\"\nassert x == 1\n",
        "f(?', ?\", ?\\', ?\\\")\n",
        "[?']",
    ] {
        for id in ["ruby", "elixir"] {
            assert!(render(content, id).is_empty(), "{id}: {content}");
        }
    }
    assert!(render("case c do\n  ?' -> 1\nend", "elixir").is_empty());
    assert!(render("when ?' then 1", "ruby").is_empty());
    assert!(render("f(?`)\nx = ?\\`\n", "ruby").is_empty());
    // `$'`, `$"` and `` $` `` are global variables.
    assert_eq!(
        render("assert_equal \"b\", $'\nassert_equal 'c', x\n", "ruby"),
        ["lit:\"b\"", "lit:'c'"]
    );
    assert_eq!(
        render("s =~ /,/ && $'\n# TODO: handle no match\n", "ruby"),
        ["lit:/,/", "line:# TODO: handle no match"]
    );
    assert!(render("a = $\"\nb = $`\n", "ruby").is_empty());
}

#[test]
fn ruby_backtick_symbol_and_method_name_open_no_literal() {
    // `:`` is a symbol and `def `(cmd)` a method name; neither opens a multi-line backtick.
    assert_eq!(
        render(
            "expect(s).to receive(:`).with(\"ls\")\nassert_equal 1, x\n",
            "ruby"
        ),
        ["lit:\"ls\""]
    );
    assert_eq!(render("def `(cmd) = 1\nx = \"a\"\n", "ruby"), ["lit:\"a\""]);
    assert_eq!(
        render("def self.`(cmd) = 1\nself.`(\"ls\")\n", "ruby"),
        ["lit:\"ls\""]
    );
    assert_eq!(
        render("ops = [:'x', :\"y\"]", "ruby"),
        ["lit:'x'", "lit:\"y\""]
    );
}

#[test]
fn every_registry_language_and_test_profile_has_a_syntax() {
    let registry = LANGUAGES.iter().map(|spec| spec.id);
    let profiles = languages::all().iter().map(|profile| profile.name);
    for id in registry.chain(profiles) {
        assert!(Syntax::for_id(id).is_some(), "no syntax for {id}");
    }
}

#[test]
fn ruby_ternary_and_predicate_names_still_open_strings() {
    assert_eq!(render("x ?\",\" : \"\"", "ruby"), ["lit:\",\"", "lit:\"\""]);
    assert_eq!(render("f(a) ?' ' : b", "ruby"), ["lit:' '"]);
    assert_eq!(render("ok?' '", "elixir"), ["lit:' '"]);
}

#[test]
fn toml_quote_opens_a_literal_wherever_it_appears() {
    assert_eq!(
        render("[tool.\"x # TODO: y\"]", "toml"),
        ["lit:\"x # TODO: y\""]
    );
    assert_eq!(
        render("[a.'b # c'] # d", "toml"),
        ["lit:'b # c'", "line:# d"]
    );
}

#[test]
fn php_attributes_are_code() {
    let content = "#[Test] public function t(): void { $this->assertTrue(true); }";
    assert!(render(content, "php").is_empty());
    assert_eq!(
        render("#[Group('a')] // b\n# [c]", "php"),
        ["lit:'a'", "line:// b", "line:# [c]"]
    );
}

#[test]
fn csharp_verbatim_interpolated_strings_span_lines() {
    for prefix in ["@$", "$@"] {
        let content = format!("var p = {prefix}\"a\nb {{x}}\";\nvar q = \"c\";");
        let spans = render(&content, "csharp");
        assert_eq!(spans.len(), 2, "{spans:?}");
        assert!(spans[0].ends_with("\"a\nb {x}\""), "{spans:?}");
        assert_eq!(spans[1], "lit:\"c\"");
    }
}

#[test]
fn elixir_character_literal_as_a_command_argument_opens_no_string() {
    assert!(render("assert ?' == hd(cs)\nsend ?\"\n", "elixir").is_empty());
}
