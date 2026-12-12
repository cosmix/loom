use super::{assertion_statements, Statement};
use regex::Regex;

fn statements(content: &str, language: &str) -> Vec<Statement> {
    let profile = crate::testrun::languages::all()
        .iter()
        .find(|p| p.name == language)
        .unwrap();
    assertion_statements(content, &Regex::new(profile.assertion).unwrap(), language)
}

#[test]
fn rust_single_line_and_byte_offsets() {
    let input = "é    assert_eq!(a, b);";
    let result = statements(input, "rust");
    assert_eq!(result[0].text, "assert_eq!(a, b);");
    assert_eq!(&input[result[0].start..result[0].end], "assert_eq!(a, b);");
    assert_eq!(result[0].start, "é    ".len());
}

#[test]
fn rust_reflow_and_trailing_comma_share_key() {
    let single = statements("assert_eq!(a, b);", "rust");
    let multi = statements("assert_eq!(\n a,\n b,\n);", "rust");
    assert_eq!(single[0].key, multi[0].key);
    assert_ne!(single[0].text, multi[0].text);
}

#[test]
fn semicolon_in_string_and_two_assertions() {
    let result = statements("assert_eq!(a, \";\"); assert!(b);", "rust");
    assert_eq!(
        result.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(),
        ["assert_eq!(a, \";\");", "assert!(b);"]
    );
}

#[test]
fn closing_bracket_below_zero_ends_statement() {
    let input = "let f = || assert!(x) }";
    let result = statements(input, "rust");
    assert_eq!(result[0].text, "assert!(x)");
    assert_eq!(&input[result[0].end..], "}");
}

#[test]
fn rust_lifetimes_do_not_open_strings() {
    let result = statements("fn f<'a>(x: &'a str) { assert!(x.is_empty()); }", "rust");
    assert_eq!(result[0].text, "assert!(x.is_empty());");
}

#[test]
fn comments_are_removed_from_code_and_key() {
    let first = statements("assert!(a); // note's", "rust");
    assert_eq!(first[0].text, "assert!(a);");
    let a = statements("assert!(a, // why\n b);", "rust");
    let b = statements("assert!(a, // another\n b);", "rust");
    assert_eq!(a[0].text, "assert!(a, b);");
    assert_eq!(a[0].key, b[0].key);
}

#[test]
fn javascript_newline_ends_at_zero_depth() {
    let source = "expect(a)\n  .toBe(1);";
    let result = statements(source, "javascript");
    assert_eq!(result[0].text, "expect(a)");
    assert_eq!(&source[result[0].end..], "\n  .toBe(1);");
    let nested = statements("expect(\n a,\n).toBe(1);", "javascript");
    assert_eq!(nested.len(), 1);
    assert_eq!(nested[0].text, "expect( a, ).toBe(1);");
}

#[test]
fn comment_apostrophe_does_not_swallow_next_line() {
    let result = statements("expect(a); // don't\nexpect(b);", "javascript");
    assert_eq!(result.len(), 2);
    assert_eq!(result[1].text, "expect(b);");
}

#[test]
fn python_brackets_and_separate_statements() {
    let result = statements("assert x == (1,\n 2)\nassert y == 2", "python");
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].text, "assert x == (1, 2)");
    assert_eq!(result[1].text, "assert y == 2");
}

#[test]
fn python_backslash_continuation_and_tuple_comma() {
    let result = statements("assert x == \\\n (1,)", "python");
    assert_eq!(result[0].text, "assert x == (1,)");
    assert_eq!(result[0].key, "assertx==(1,)");
    assert_ne!(
        result[0].key,
        statements("assert x == (1)", "python")[0].key
    );
}

#[test]
fn python_triple_quoted_strings_preserve_newlines() {
    for quote in ["\"\"\"", "'''"] {
        let input = format!("assert x == {quote}a\nb; # c{quote}\nassert y");
        let result = statements(&input, "python");
        assert_eq!(result.len(), 2);
        assert_eq!(
            result[0].text,
            format!("assert x == {quote}a\nb; # c{quote}")
        );
    }
}

#[test]
fn rust_string_preserves_newline() {
    let result = statements("assert_eq!(s, \"a\nb\");", "rust");
    assert_eq!(result[0].text, "assert_eq!(s, \"a\nb\");");
}

#[test]
fn single_quote_ends_at_line_break() {
    let result = statements("assert 'unfinished\nassert y", "python");
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].text, "assert 'unfinished");
}

#[test]
fn infix_statements_include_the_subject() {
    let x = statements("    x shouldBe 1", "kotlin");
    let y = statements("    y shouldBe 1", "kotlin");
    assert_eq!(x[0].text, "x shouldBe 1");
    assert_ne!(x[0].key, y[0].key);
    assert_eq!(
        statements("val r = f(); r shouldBe 1", "kotlin")[0].text,
        "r shouldBe 1"
    );
    assert_eq!(
        statements("x shouldEqual 2", "scala")[0].text,
        "x shouldEqual 2"
    );
}

#[test]
fn infix_starts_after_previous_statement_and_ignores_quoted_semicolons() {
    let result = statements("x shouldBe 1; y shouldBe \"a;b\"", "kotlin");
    assert_eq!(result.len(), 2);
    assert_eq!(result[0].text, "x shouldBe 1;");
    assert_eq!(result[1].text, "y shouldBe \"a;b\"");
    assert_eq!(
        statements("val x = \";\"; y shouldBe 1", "kotlin")[0].text,
        "y shouldBe 1"
    );
}

#[test]
fn unterminated_statement_ends_at_end_of_input() {
    let input = "assert!(hello";
    let result = statements(input, "rust");
    assert_eq!(result[0].end, input.len());
    assert_eq!(result[0].text, input);
}

#[test]
fn empty_and_nonmatching_content() {
    assert!(statements("", "rust").is_empty());
    assert!(statements("let x = 1;", "rust").is_empty());
}

#[test]
fn go_starts_at_match_not_line_start() {
    let result = statements("if bad { t.Errorf(\"no\") }", "go");
    assert_eq!(result[0].text, "t.Errorf(\"no\")");
}

#[test]
fn matches_inside_comments_and_strings_are_not_statements() {
    for input in ["// assert!(x);", "/* assert!(x); */", "\"assert!(x);\""] {
        assert_eq!(statements(input, "rust"), [], "{input}");
    }
}

#[test]
fn infix_after_a_closer_of_an_earlier_line_starts_past_the_closer() {
    let source = "val r = listOf(1, 2).map {\n    it * 2\n} shouldBe listOf(2, 4)\n";
    let result = statements(source, "kotlin");
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].text, "shouldBe listOf(2, 4)");
    let changed = statements(&source.replace("(2, 4)", "(2, 5)"), "kotlin");
    assert!(!changed[0].key.is_empty());
    assert_ne!(result[0].key, changed[0].key);
    // A bracket opened and closed inside the prefix leaves the start alone.
    assert_eq!(
        statements("f(a) shouldBe 1", "scala")[0].text,
        "f(a) shouldBe 1"
    );
}

#[test]
fn rust_char_literal_holding_a_quote_does_not_open_a_string() {
    let source = "assert_eq!(c, '\"');\nassert!(ok);\n";
    let result = statements(source, "rust");
    assert_eq!(
        result.iter().map(|s| s.text.as_str()).collect::<Vec<_>>(),
        ["assert_eq!(c, '\"');", "assert!(ok);"]
    );
    let escaped = statements("assert_eq!(c, '\\'');\nassert!(ok);", "rust");
    assert_eq!(escaped.len(), 2);
    assert_eq!(escaped[0].text, "assert_eq!(c, '\\'');");
    let unicode = statements("assert_eq!(c, '\\u{22}'); assert!(ok);", "rust");
    assert_eq!(unicode.len(), 2);
}

#[test]
fn rust_raw_strings_end_at_their_matching_hashes() {
    let backslash = statements("assert_eq!(p, r\"C:\\dir\\\");\nassert!(ok);", "rust");
    assert_eq!(backslash.len(), 2);
    assert_eq!(backslash[0].text, "assert_eq!(p, r\"C:\\dir\\\");");
    let hashed = statements("assert_eq!(s, r#\"a\"b;\"#);\nassert!(ok);", "rust");
    assert_eq!(hashed.len(), 2);
    assert_eq!(hashed[0].text, "assert_eq!(s, r#\"a\"b;\"#);");
    assert_eq!(
        statements("assert_eq!(r, 1);", "rust")[0].text,
        "assert_eq!(r, 1);"
    );
}

fn texts(content: &str, language: &str) -> Vec<String> {
    statements(content, language)
        .into_iter()
        .map(|statement| statement.text)
        .collect()
}

#[test]
fn block_comment_inside_a_statement_does_not_change_its_key() {
    let why = statements("assert_eq!(a, /* why */ b);", "rust");
    let because = statements("assert_eq!(a, /* because */ b);", "rust");
    let plain = statements("assert_eq!(a, b);", "rust");
    assert_eq!((why.len(), because.len()), (1, 1));
    assert_eq!(why[0].key, because[0].key);
    assert_eq!(why[0].key, plain[0].key);
}

#[test]
fn closer_inside_a_block_comment_does_not_end_the_statement() {
    let source = "assert_eq!(\n    compute(1, 2), /* case 1) */\n    3,\n);";
    let result = statements(source, "rust");
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].key, "assert_eq!(compute(1,2),3);");
    assert_eq!(result[0].end, source.len());
    let changed = statements(&source.replace("3,", "4,"), "rust");
    assert_ne!(result[0].key, changed[0].key);
}

#[test]
fn opener_inside_a_block_comment_does_not_extend_the_statement() {
    let result = texts("assert!(x /* ( */);\nassert!(y);", "rust");
    assert_eq!(result.len(), 2);
    assert_eq!(result[1], "assert!(y);");
}

#[test]
fn apostrophe_in_a_block_comment_opens_no_string() {
    let source = "expect(f(a /* don't */)).toBe(1);";
    let result = statements(source, "javascript");
    assert_eq!(result.len(), 1);
    assert_eq!(result[0].end, source.len());
    assert_eq!(result[0].key, "expect(f(a)).toBe(1);");
}

#[test]
fn regex_literal_brackets_and_quotes_are_not_code() {
    let result = texts(
        "expect(s).toMatch(/\\(/);\nexpect(s).toMatch(/\"/);",
        "javascript",
    );
    assert_eq!(
        result,
        ["expect(s).toMatch(/\\(/);", "expect(s).toMatch(/\"/);"]
    );
}

#[test]
fn assert_in_a_python_docstring_is_not_a_statement() {
    let source = "\"\"\"We assert that x holds.\"\"\"\nassert x == 1\n";
    assert_eq!(texts(source, "python"), ["assert x == 1"]);
}

#[test]
fn commented_out_assertions_are_not_statements() {
    let cases = [
        ("// assert!(x);", "rust"),
        ("/* assert!(x); */", "rust"),
        ("# assert x == 1", "python"),
        ("// t.Errorf(\"bad\")", "go"),
        ("// expect(a).toBe(1);", "javascript"),
        ("/* expect(a).toBe(1); */", "javascript"),
    ];
    for (input, language) in cases {
        assert_eq!(statements(input, language), [], "{language}: {input}");
    }
}

#[test]
fn kotlin_triple_quoted_string_stays_verbatim() {
    let source = "assertEquals(\"\"\"5\" (\"\"\", s)\nassertEquals(1, n)";
    assert_eq!(
        texts(source, "kotlin"),
        ["assertEquals(\"\"\"5\" (\"\"\", s)", "assertEquals(1, n)"]
    );
}

#[test]
fn quote_like_syntax_of_each_language_ends_where_it_should() {
    let cases = [
        ("EXPECT_EQ(n, 1'000);\nEXPECT_EQ(m, 2);", "cpp"),
        ("assert(s == 'sym)\nassert(t == 'other)", "scala"),
        (
            "Assert.Equal(@\"C:\\dir\\\", p);\nAssert.True(ok);",
            "csharp",
        ),
        ("t.Errorf(`C:\\`, p)\nt.Errorf(\"x\")", "go"),
        ("assert!(s, \"(\");\nassert!(t);", "rust"),
    ];
    for (source, language) in cases {
        let lines: Vec<&str> = source.lines().collect();
        assert_eq!(texts(source, language), lines, "{language}");
    }
}

#[test]
fn ruby_block_comment_holds_no_statement() {
    let source = "=begin\nassert x\n=end\nassert y\n";
    assert_eq!(texts(source, "ruby"), ["assert y"]);
}

#[test]
fn infix_statement_starts_after_a_leading_comment() {
    assert_eq!(texts("/* c */ x shouldBe 1", "kotlin"), ["x shouldBe 1"]);
    assert_eq!(
        texts("/* one\n two */ x shouldBe 1", "scala"),
        ["x shouldBe 1"]
    );
}

#[test]
fn infix_statement_keeps_a_literal_subject() {
    let source = "\"ab\".length shouldBe 2";
    assert_eq!(texts(source, "kotlin"), [source]);
}

#[test]
fn skipped_match_in_a_literal_does_not_cut_the_statement_around_it() {
    let source = "\"shouldBe x\" + tail shouldBe expected";
    assert_eq!(texts(source, "kotlin"), [source]);
}
