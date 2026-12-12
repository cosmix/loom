//! Contracts: the test-integrity statement scanner reads test files through the
//! shared lexer, so comments and literals never open, close or re-key an
//! assertion statement, and an assertion commented out is a lost statement.

use loom::verify::integrity::lost_statements;

/// `(path, before, after)`: edits that keep every assertion statement.
const NOISE: &[(&str, &str, &str)] = &[
    (
        "src/calc_tests.rs",
        "#[test]\nfn adds() {\n    assert_eq!(a, b /* why */);\n}\n",
        "#[test]\nfn adds() {\n    assert_eq!(a, b /* because */);\n}\n",
    ),
    (
        "src/calc_tests.rs",
        "#[test]\nfn adds() {\n    // assert_eq!(compute(1, 1), 3);\n    assert_eq!(compute(1, 2), 3);\n}\n",
        "#[test]\nfn adds() {\n    assert_eq!(compute(1, 2), 3);\n}\n",
    ),
    (
        "src/calc_tests.rs",
        "#[test]\nfn adds() {\n    assert_eq!(\n        compute(1, 2), /* case 1) */\n        3\n    );\n}\n",
        "#[test]\nfn adds() {\n    assert_eq!(\n        compute(1, 2), /* case 1) */\n        3\n    );\n}\n\n#[test]\nfn doubles() {\n    let n = compute(2, 2);\n}\n",
    ),
    (
        "web/calc.test.ts",
        "it(\"parses\", () => {\n  expect(s).toMatch(/\\(/);\n});\n",
        "it(\"parses\", () => {\n  expect(s).toMatch(/\\(/);\n  const t = s.trim();\n});\n\nit(\"trims\", () => {\n  const u = t;\n});\n",
    ),
    (
        "web/calc.test.ts",
        "it(\"quotes\", () => {\n  expect(s).toMatch(/\"/);\n  expect(s).toBe(q);\n});\n",
        "it(\"quotes\", () => {\n  expect(s).toMatch(/\"/);\n  expect(s).toBe(q);\n  const r = q;\n});\n",
    ),
    (
        "tests/test_calc.py",
        "def test_value():\n    \"\"\"We assert that x holds.\"\"\"\n    x = 1\n    assert x == 1\n",
        "def test_value():\n    \"\"\"We assert that x stays one.\"\"\"\n    x = 1\n    assert x == 1\n",
    ),
    (
        "src/test/kotlin/CalcTest.kt",
        "@Test\nfun parses() {\n    assertEquals(\"\"\"5\" (\"\"\", s)\n}\n",
        "@Test\nfun parses() {\n    assertEquals(\"\"\"5\" (\"\"\", s)\n    val t = s.trim()\n}\n",
    ),
    (
        "tests/calc_test.cpp",
        "TEST(Calc, Thousand) {\n  EXPECT_EQ(n, 1'000);\n}\n",
        "TEST(Calc, Thousand) {\n  EXPECT_EQ(n, 1'000);\n  int m = n;\n}\n",
    ),
    (
        "pkg/calc_test.go",
        "func TestCalc(t *testing.T) {\n\tif n != 1 {\n\t\tt.Errorf(\"got %d\", n /* why */)\n\t}\n}\n",
        "func TestCalc(t *testing.T) {\n\tif n != 1 {\n\t\tt.Errorf(\"got %d\", n /* because */)\n\t}\n}\n",
    ),
    (
        "src/test/scala/CalcSpec.scala",
        "test(\"symbols\") {\n  assert(s == 'sym)\n  assert(t == 'other)\n}\n",
        "test(\"symbols\") {\n  assert(s == 'sym)\n  val u = t\n  assert(t == 'other)\n}\n",
    ),
];

/// `(path, before, after, lost)`: `lost` is the one base statement listed,
/// compared with all whitespace removed.
const WEAKENED: &[(&str, &str, &str, &str)] = &[
    (
        "src/calc_tests.rs",
        "#[test]\nfn adds() {\n    assert_eq!(a, b);\n}\n",
        "#[test]\nfn adds() {\n    // assert_eq!(a, b);\n}\n",
        "assert_eq!(a,b);",
    ),
    (
        "src/calc_tests.rs",
        "#[test]\nfn adds() {\n    assert_eq!(a, b);\n}\n",
        "#[test]\nfn adds() {\n    /* assert_eq!(a, b); */\n}\n",
        "assert_eq!(a,b);",
    ),
    (
        "src/calc_tests.rs",
        "#[test]\nfn adds() {\n    assert_eq!(\n        compute(1, 2), /* case 1) */\n        3\n    );\n}\n",
        "#[test]\nfn adds() {\n    assert_eq!(\n        compute(1, 2), /* case 1) */\n        4\n    );\n}\n",
        "assert_eq!(compute(1,2),3);",
    ),
    (
        "tests/test_calc.py",
        "def test_value():\n    x = 1\n    assert x == 1\n",
        "def test_value():\n    x = 1\n    # assert x == 1\n",
        "assertx==1",
    ),
    (
        "web/calc.test.ts",
        "it(\"adds\", () => {\n  expect(a).toBe(1);\n});\n",
        "it(\"adds\", () => {\n  // expect(a).toBe(1);\n});\n",
        "expect(a).toBe(1);",
    ),
    (
        "pkg/calc_test.go",
        "func TestCalc(t *testing.T) {\n\tif n != 1 {\n\t\tt.Errorf(\"bad\")\n\t}\n}\n",
        "func TestCalc(t *testing.T) {\n\tif n != 1 {\n\t\t// t.Errorf(\"bad\")\n\t}\n}\n",
        "t.Errorf(\"bad\")",
    ),
];

/// `(path, before, after)`: only a comment word changes, so nothing is lost.
const CONTROLS: &[(&str, &str, &str)] = &[
    (
        "src/calc_tests.rs",
        "#[test]\nfn adds() {\n    /* sum */\n    assert_eq!(a, b);\n}\n",
        "#[test]\nfn adds() {\n    /* total */\n    assert_eq!(a, b);\n}\n",
    ),
    (
        "tests/test_calc.py",
        "def test_value():\n    # check x\n    assert x == 1\n",
        "def test_value():\n    # verify x\n    assert x == 1\n",
    ),
    (
        "web/calc.test.ts",
        "it(\"adds\", () => {\n  // sum\n  expect(a).toBe(1);\n});\n",
        "it(\"adds\", () => {\n  // total\n  expect(a).toBe(1);\n});\n",
    ),
    (
        "pkg/calc_test.go",
        "func TestCalc(t *testing.T) {\n\t// sum\n\tif n != 1 {\n\t\tt.Errorf(\"bad\")\n\t}\n}\n",
        "func TestCalc(t *testing.T) {\n\t// total\n\tif n != 1 {\n\t\tt.Errorf(\"bad\")\n\t}\n}\n",
    ),
];

fn compact(text: &str) -> String {
    text.chars().filter(|ch| !ch.is_whitespace()).collect()
}

fn unexpected_losses(cases: &[(&str, &str, &str)]) -> Vec<String> {
    cases
        .iter()
        .filter_map(|(path, before, after)| {
            let lost = lost_statements(path, before, after);
            (!lost.is_empty()).then(|| format!("{path}: {before:?} -> {after:?} lost {lost:?}"))
        })
        .collect()
}

#[test]
fn assertion_scan_ignores_comment_and_literal_noise() {
    let failures = unexpected_losses(NOISE);
    assert!(
        failures.is_empty(),
        "comments and literals must not change an assertion statement: {failures:#?}"
    );
}

#[test]
fn assertion_scan_lists_weakened_and_commented_out_assertions() {
    let mut failures = Vec::new();
    for (path, before, after, expected) in WEAKENED {
        let lost = lost_statements(path, before, after);
        let listed: Vec<String> = lost.iter().map(|text| compact(text)).collect();
        if listed != [*expected] {
            failures.push(format!(
                "{path}: {before:?} -> {after:?} lost {lost:?}, expected {expected:?}"
            ));
        }
    }
    failures.extend(unexpected_losses(CONTROLS));
    assert!(
        failures.is_empty(),
        "a commented-out or changed assertion must be listed, a comment edit must not: {failures:#?}"
    );
}
