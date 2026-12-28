//! Programs handed a key or an env file they use without showing it, and the
//! command a launcher among them runs.

use crate::fs::sensitive::is_plain_word;
use crate::parser::shell_lex::Word;

/// Options whose value is a key, certificate or env file handed to a client or
/// launcher, as `--env-file` is to a program: it is used and the agent does not
/// see it. `ssh-keygen` is absent: it derives from the private key it is given.
struct Client {
    programs: &'static [&'static str],
    /// Options taking the file in the next word, or after `=` when long.
    flags: &'static [&'static str],
    /// Like `flags`, only when the subcommand `run` is given.
    run_flags: &'static [&'static str],
    /// Options whose value is no file, so that it is no operand either.
    valued: &'static [&'static str],
    /// The short option also takes the key glued on (`-iKEY`).
    glued: Option<&'static str>,
    /// `-o IdentityFile=KEY`, apart or glued.
    identity: bool,
    /// Subcommands: one word of each group must be given.
    needs: &'static [&'static [&'static str]],
    /// Options that print what was loaded, also with a value attached.
    voided_by: &'static [&'static str],
    /// The first operand, other than `run`, starts a command of its own.
    launches: bool,
}

const CLIENT: Client = Client {
    programs: &[],
    flags: &[],
    run_flags: &[],
    valued: &[],
    glued: None,
    identity: false,
    needs: &[],
    voided_by: &[],
    launches: false,
};

const CLIENTS: &[Client] = &[
    Client {
        programs: &["ssh", "scp", "sftp"],
        flags: &["-i"],
        glued: Some("-i"),
        identity: true,
        ..CLIENT
    },
    Client {
        programs: &["curl"],
        flags: &["--key", "--cert", "-E", "--cacert"],
        glued: Some("-E"),
        ..CLIENT
    },
    Client {
        programs: &["dotenv", "dotenv-cli"],
        flags: &["-e"],
        // python-dotenv: `dotenv -f .env run -- python app.py`.
        run_flags: &["-f", "--file"],
        valued: &["-v", "-c", "-q", "--quote", "--export"],
        voided_by: &["-p", "--print"],
        launches: true,
        ..CLIENT
    },
    Client {
        programs: &["dotenvx"],
        flags: &["-f"],
        valued: &["-e", "--env", "-l", "--log-level", "--convention"],
        needs: &[&["run"]],
        launches: true,
        ..CLIENT
    },
    Client {
        programs: &["env-cmd"],
        flags: &["-f", "--file"],
        valued: &["-e", "--environments"],
        launches: true,
        ..CLIENT
    },
    Client {
        programs: &["rclone"],
        flags: &["--config"],
        voided_by: &["dump", "show"],
        ..CLIENT
    },
    Client {
        programs: &["s3cmd"],
        flags: &["-c", "--config"],
        voided_by: &["--dump-config"],
        ..CLIENT
    },
    Client {
        programs: &["age"],
        flags: &["-i", "--identity"],
        ..CLIENT
    },
    Client {
        programs: &["kubectl"],
        flags: &["--from-env-file"],
        needs: &[&["create"], &["secret", "configmap", "cm"]],
        ..CLIENT
    },
    Client {
        programs: &["kubectl"],
        flags: &["-f", "--filename"],
        glued: Some("-f"),
        needs: &[&["apply", "create", "replace", "delete"]],
        voided_by: &["-o", "--output", "--dry-run"],
        ..CLIENT
    },
    Client {
        programs: &["helm"],
        flags: &["-f", "--values"],
        glued: Some("-f"),
        ..CLIENT
    },
    Client {
        programs: &["gcloud"],
        flags: &["--key-file"],
        ..CLIENT
    },
];

/// Programs that take nothing but a key or profile to use and print none.
const KEY_USERS: &[&str] = &["ssh-add", "openvpn"];

/// Programs whose bare words are subcommands, targets, test or resource names.
/// `make kubeconfig` writes a file its next run would otherwise trip over.
const TAKES_NAMES: &[&str] = &[
    "ansible",
    "ansible-playbook",
    "apt",
    "aws",
    "az",
    "brew",
    "bun",
    "bunx",
    "bundle",
    "cargo",
    "composer",
    "deno",
    "docker",
    "dotnet",
    "gcloud",
    "gh",
    "glab",
    "gmake",
    "go",
    "gradle",
    "gradlew",
    "helm",
    "heroku",
    "jest",
    "just",
    "kind",
    "kubectl",
    "loom",
    "make",
    "mix",
    "mvn",
    "npm",
    "npx",
    "nx",
    "op",
    "php",
    "pnpm",
    "podman",
    "poetry",
    "pulumi",
    "pytest",
    "rails",
    "rake",
    "rspec",
    "task",
    "terraform",
    "tofu",
    "tox",
    "turbo",
    "uv",
    "vault",
    "vercel",
    "vitest",
    "wrangler",
    "yarn",
];

/// Subcommands of those that copy or upload the files they are given.
const COPIES: &[&str] = &["cat", "cp", "gist", "mv", "sync", "upload"];

/// Archivers whose `-x` and `--exclude` take every word up to the next option.
const ARCHIVERS: &[&str] = &["zip", "unzip"];

/// Where a client's own words end.
struct Own {
    end: usize,
    /// The first word of the launched command.
    launched: Option<usize>,
}

/// The words of a command once the keys it is handed and the names it leaves
/// out are gone, and the command it launches, which is judged by itself.
pub(super) struct Handed {
    pub(super) kept: Vec<Word>,
    pub(super) launched: Vec<Word>,
}

pub(super) fn handed(program: &str, args: &[Word]) -> Handed {
    if KEY_USERS.contains(&program) {
        return Handed {
            kept: Vec::new(),
            launched: Vec::new(),
        };
    }
    let Some((client, from, own)) = client(program, args) else {
        return Handed {
            kept: without_names(program, without_keys(program, None, args)),
            launched: Vec::new(),
        };
    };
    let mut kept = args[..from].to_vec();
    kept.extend(without_keys(program, Some(client), &args[from..own.end]));
    let mut kept = without_names(program, kept);
    let launched = match own.launched {
        Some(at) => args[at..].to_vec(),
        None => {
            kept.extend_from_slice(&args[own.end..]);
            Vec::new()
        }
    };
    Handed { kept, launched }
}

/// `args` without the ordinary words a program of [`TAKES_NAMES`] is given.
fn without_names(program: &str, mut args: Vec<Word>) -> Vec<Word> {
    let copies = args
        .iter()
        .any(|word| COPIES.contains(&word.value.as_str()));
    if TAKES_NAMES.contains(&program) && !copies {
        args.retain(|word| !is_plain_word(&word.value));
    }
    args
}

fn without_keys(program: &str, client: Option<&Client>, args: &[Word]) -> Vec<Word> {
    let archiver = ARCHIVERS.contains(&program);
    let runs = args.iter().any(|word| word.value == "run");
    let mut kept = Vec::new();
    let mut words = args.iter().peekable();
    while let Some(word) = words.next() {
        let value = word.value.as_str();
        let next = words.peek().map(|word| word.value.as_str());
        if archiver && matches!(value, "-x" | "--exclude") {
            while words.next_if(|word| !word.value.starts_with('-')).is_some() {}
        } else if client.is_some_and(|c| c.takes_key(value, runs))
            || (program == "rsync" && matches!(value, "-e" | "--rsh") && next.is_some_and(is_ssh))
            || (client.is_some_and(|c| c.identity)
                && value == "-o"
                && next.is_some_and(is_identity))
        {
            words.next();
        } else if !(client.is_some_and(|c| c.holds_key(value, runs))
            || (program == "rsync" && value.strip_prefix("--rsh=").is_some_and(is_ssh)))
        {
            kept.push(word.clone());
        }
    }
    kept
}

/// Where the name of the program a package runner runs is among `args`.
fn run_by(runner: &str, args: &[Word]) -> Option<usize> {
    let mut operands = args
        .iter()
        .enumerate()
        .filter(|(_, word)| !word.value.starts_with('-'));
    let (first, word) = operands.next()?;
    let subcommand = word.value.as_str();
    let mut next = || operands.next().map(|(at, _)| at);
    match runner {
        "npx" | "bunx" | "pnpx" => Some(first),
        "pnpm" if matches!(subcommand, "exec" | "dlx") => next(),
        "npm" if subcommand == "exec" => next(),
        "yarn" if matches!(subcommand, "exec" | "dlx") => next(),
        "yarn" => Some(first),
        _ => None,
    }
}

/// The client `program` is, or runs, when its own words qualify it, with where
/// those words start and end.
fn client(program: &str, args: &[Word]) -> Option<(&'static Client, usize, Own)> {
    let (program, from) = match run_by(program, args) {
        Some(at) => (args[at].value.as_str(), at + 1),
        None => (program, 0),
    };
    let mut clients = CLIENTS.iter().filter(|c| c.programs.contains(&program));
    clients.find_map(|client| {
        let own = client.own(args, from);
        let words = &args[from..own.end];
        let given = |names: &[&str]| words.iter().any(|w| names.contains(&w.value.as_str()));
        let voided = words
            .iter()
            .any(|w| client.voided_by.iter().any(|flag| gives(&w.value, flag)));
        let qualified = client.needs.iter().all(|group| given(group)) && !voided;
        qualified.then_some((client, from, own))
    })
}

/// Whether `word` is `flag`, alone or with its value attached (`--output=yaml`,
/// `-oyaml`).
fn gives(word: &str, flag: &str) -> bool {
    let attached = |rest: &str| {
        rest.is_empty()
            || rest.starts_with('=')
            || (flag.starts_with('-') && !flag.starts_with("--"))
    };
    word.strip_prefix(flag).is_some_and(attached)
}

impl Client {
    /// Options may follow operands, except for a launcher, whose own words end
    /// at the command it runs. `--` ends them for every client.
    fn own(&self, args: &[Word], from: usize) -> Own {
        let mut ran = false;
        let mut at = from;
        while let Some(value) = args.get(at).map(|word| word.value.as_str()) {
            if value == "--" {
                let launched = (self.launches && at + 1 < args.len()).then_some(at + 1);
                return Own { end: at, launched };
            }
            if value.starts_with('-') {
                let takes = [self.flags, self.run_flags, self.valued]
                    .iter()
                    .any(|options| options.contains(&value));
                let next = args.get(at + 1);
                if takes && next.is_some_and(|word| !word.value.starts_with('-')) {
                    at += 1;
                }
            } else if self.launches && (ran || value != "run") {
                return Own {
                    end: at,
                    launched: Some(at),
                };
            } else {
                ran = true;
            }
            at += 1;
        }
        Own {
            end: args.len(),
            launched: None,
        }
    }

    /// Whether the option `value` takes a key in the next word.
    fn takes_key(&self, value: &str, runs: bool) -> bool {
        self.flags.contains(&value) || (runs && self.run_flags.contains(&value))
    }

    /// Whether the one word `value` is an option together with its key.
    fn holds_key(&self, value: &str, runs: bool) -> bool {
        let long = value
            .split_once('=')
            .is_some_and(|(flag, _)| flag.starts_with("--") && self.takes_key(flag, runs));
        let glued = self
            .glued
            .and_then(|flag| value.strip_prefix(flag))
            .is_some_and(|key| !key.is_empty());
        let identity = self.identity && value.strip_prefix("-o").is_some_and(is_identity);
        long || glued || identity
    }
}

fn is_identity(setting: &str) -> bool {
    setting
        .split_once('=')
        .is_some_and(|(name, _)| name.eq_ignore_ascii_case("IdentityFile"))
}

/// An `rsync` remote shell that is `ssh`, whose own options name the key.
fn is_ssh(shell: &str) -> bool {
    shell.split_whitespace().next() == Some("ssh")
}
