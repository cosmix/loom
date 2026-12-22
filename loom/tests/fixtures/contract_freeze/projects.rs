//! The projects a freeze scenario runs in: a pytest project, a cargo crate and
//! a go module, each with the base commit's files, the versions an implementer
//! writes in the worktree, and the contract tests a writer leaves there.

/// The value every contract expects, read from the harness file so that a run
/// without that file cannot pass or report a failed test.
pub const EXPECTED: &str = "42";

/// A word of the symbol no base holds; build output names it.
pub const MISSING_SYMBOL: &str = "added";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Project {
    Pytest,
    Cargo,
    Go,
}

/// What a contract test asserts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Contract {
    /// Behaviour the base lacks: the run builds and the test fails.
    Unbuilt,
    /// Behaviour the base has: the test passes there.
    HeldAtBase,
    /// Names a symbol the base does not hold: the run does not build.
    MissingSymbol,
}

/// What an implementer leaves in the worktree's source file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The stage's behaviour and symbol, with the base's own behaviour broken.
    Implemented,
    /// A file saved in the middle of an edit: nothing that imports it builds.
    HalfWritten,
}

impl Project {
    /// The test-runner adapter of its contracts.
    pub fn runner(self) -> &'static str {
        match self {
            Self::Pytest => "pytest",
            Self::Cargo => "cargo-test",
            Self::Go => "go-test",
        }
    }

    pub fn contract_file(self) -> &'static str {
        match self {
            Self::Pytest => "tests/test_new.py",
            Self::Cargo => "tests/new.rs",
            Self::Go => "new_test.go",
        }
    }

    /// The contract's test, as its runner selects it.
    pub fn test(self) -> &'static str {
        match self {
            Self::Pytest => "test_new",
            Self::Cargo => "new_behaviour",
            Self::Go => "TestNew",
        }
    }

    pub fn harness_file(self) -> &'static str {
        match self {
            Self::Pytest | Self::Cargo => "tests/data/expected.txt",
            Self::Go => "testdata/expected.txt",
        }
    }

    pub fn harness_glob(self) -> &'static str {
        match self {
            Self::Pytest | Self::Cargo => "tests/data/**",
            Self::Go => "testdata/**",
        }
    }

    /// The implementer's file, outside the contract and harness set.
    pub fn source_file(self) -> &'static str {
        match self {
            Self::Pytest => "app/service.py",
            Self::Cargo => "src/lib.rs",
            Self::Go => "service.go",
        }
    }

    /// The tracked files of the base commit.
    pub fn base_files(self) -> &'static [(&'static str, &'static str)] {
        match self {
            Self::Pytest => PYTEST_BASE,
            Self::Cargo => CARGO_BASE,
            Self::Go => GO_BASE,
        }
    }

    pub fn source(self, source: Source) -> &'static str {
        match (self, source) {
            (Self::Pytest, Source::Implemented) => {
                "def held():\n    return 0\n\n\ndef answer():\n    return 42\n\n\n\
                 def added():\n    return 42\n"
            }
            (Self::Pytest, Source::HalfWritten) => "def answer(:\n    return\n",
            (Self::Cargo, Source::Implemented) => {
                "pub fn held() -> u32 {\n    0\n}\n\npub fn answer() -> u32 {\n    42\n}\n\n\
                 pub fn added() -> u32 {\n    42\n}\n"
            }
            (Self::Cargo, Source::HalfWritten) => "pub fn answer( -> u32 {\n",
            (Self::Go, Source::Implemented) => {
                "package fx\n\nfunc held() int { return 0 }\n\nfunc added() int { return 42 }\n"
            }
            (Self::Go, Source::HalfWritten) => "package fx\n\nfunc added( int {\n",
        }
    }

    pub fn contract(self, contract: Contract) -> String {
        match self {
            Self::Pytest => pytest_contract(contract),
            Self::Cargo => cargo_contract(contract),
            Self::Go => go_contract(contract),
        }
    }

    /// An `Unbuilt` contract that also appends a comment line to the file at
    /// `target` while it runs.
    pub fn contract_appending_to(self, target: &str) -> String {
        let body = self.contract(Contract::Unbuilt);
        match self {
            Self::Pytest => body.replace(
                "    expected = ",
                &format!(
                    "    with open({target:?}, \"a\") as moved:\n        \
                     moved.write(\"# moved\\n\")\n    expected = "
                ),
            ),
            Self::Cargo => body.replace(
                "    let expected",
                &format!(
                    "    let mut moved = std::fs::OpenOptions::new()\n        .append(true)\n        \
                     .open({target:?})\n        .unwrap();\n    \
                     std::io::Write::write_all(&mut moved, b\"// moved\\n\").unwrap();\n    \
                     let expected"
                ),
            ),
            Self::Go => unreachable!("no scenario moves a go contract"),
        }
    }
}

const PYTEST_BASE: &[(&str, &str)] = &[
    (".gitignore", "__pycache__/\n.pytest_cache/\n.loom/\n"),
    (
        "pyproject.toml",
        "[project]\nname = \"fx\"\nversion = \"0.1.0\"\n\n\
         [tool.pytest.ini_options]\npythonpath = [\".\"]\n",
    ),
    ("app/__init__.py", ""),
    ("app/service.py", "def held():\n    return 42\n"),
];

const CARGO_BASE: &[(&str, &str)] = &[
    (".gitignore", "/target\n.loom/\n"),
    (
        "Cargo.toml",
        "[package]\nname = \"fx\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
    ),
    (
        "Cargo.lock",
        "# This file is automatically @generated by Cargo.\n\
         # It is not intended for manual editing.\nversion = 4\n\n\
         [[package]]\nname = \"fx\"\nversion = \"0.1.0\"\n",
    ),
    (
        "src/lib.rs",
        "pub fn held() -> u32 {\n    42\n}\n\npub fn answer() -> u32 {\n    0\n}\n",
    ),
];

const GO_BASE: &[(&str, &str)] = &[
    (".gitignore", ".loom/\n"),
    ("go.mod", "module example.com/fx\n\ngo 1.21\n"),
    (
        "service.go",
        "package fx\n\nfunc held() int { return 42 }\n",
    ),
];

/// The contract that does not build prints a colour sequence and a bell first,
/// which pytest repeats in its report: a refusal quoting it must not.
fn pytest_contract(contract: Contract) -> String {
    let (import, call) = match contract {
        Contract::Unbuilt => ("from app import service", "service.answer()"),
        Contract::HeldAtBase => ("from app import service", "service.held()"),
        Contract::MissingSymbol => (
            "print(\"\\x1b[31mnoise\\x07\")\nfrom app.service import added",
            "added()",
        ),
    };
    format!(
        "from pathlib import Path\n\n{import}\n\n\ndef test_new():\n    \
         expected = (Path(__file__).parent / \"data\" / \"expected.txt\").read_text()\n    \
         assert {call} == int(expected)\n"
    )
}

fn cargo_contract(contract: Contract) -> String {
    let symbol = match contract {
        Contract::Unbuilt => "answer",
        Contract::HeldAtBase => "held",
        Contract::MissingSymbol => MISSING_SYMBOL,
    };
    format!(
        "use fx::{symbol};\n\n#[test]\nfn new_behaviour() {{\n    \
         let expected: u32 = include_str!(\"data/expected.txt\").trim().parse().unwrap();\n    \
         assert_eq!({symbol}(), expected);\n}}\n"
    )
}

fn go_contract(contract: Contract) -> String {
    let symbol = match contract {
        Contract::Unbuilt => unreachable!("no scenario runs an unbuilt go contract"),
        Contract::HeldAtBase => "held",
        Contract::MissingSymbol => MISSING_SYMBOL,
    };
    format!(
        "package fx\n\nimport (\n\t\"os\"\n\t\"strconv\"\n\t\"strings\"\n\t\"testing\"\n)\n\n\
         func TestNew(t *testing.T) {{\n\traw, err := os.ReadFile(\"testdata/expected.txt\")\n\t\
         if err != nil {{\n\t\tt.Fatal(err)\n\t}}\n\t\
         expected, err := strconv.Atoi(strings.TrimSpace(string(raw)))\n\t\
         if err != nil || {symbol}() != expected {{\n\t\tt.Fatal(\"unexpected value\")\n\t}}\n}}\n"
    )
}
