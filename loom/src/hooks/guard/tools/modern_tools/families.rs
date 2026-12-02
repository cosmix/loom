use crate::parser::shell_lex::{Command, Terminator};

#[derive(Clone, Copy)]
pub(super) enum Family {
    Grep,
    Find,
    Cat,
    Sed,
    Ls,
    Head,
    Tail,
}

impl Family {
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Grep => "grep",
            Self::Find => "find",
            Self::Cat => "cat",
            Self::Sed => "sed",
            Self::Ls => "ls",
            Self::Head => "head",
            Self::Tail => "tail",
        }
    }

    fn matches(self, commands: &[Command]) -> bool {
        let mut invocations = commands
            .iter()
            .filter(|command| command.invokes(self.key()));
        let Some(first) = invocations.next() else {
            return false;
        };
        match self {
            Self::Grep => !(operand_count(first) <= 1 && has_piped_grep(commands)),
            Self::Find => true,
            Self::Cat => operand_count(first) == 1 && first.redirects.is_empty(),
            Self::Sed => in_place(first) || invocations.any(in_place),
            Self::Ls => operand_count(first) > 0,
            Self::Head | Self::Tail => has_file_operand(first),
        }
    }
}

pub(super) fn first_match(commands: &[Command]) -> Option<Family> {
    [
        Family::Grep,
        Family::Find,
        Family::Cat,
        Family::Sed,
        Family::Ls,
        Family::Head,
        Family::Tail,
    ]
    .into_iter()
    .find(|family| family.matches(commands))
}

fn operand_count(command: &Command) -> usize {
    command
        .args()
        .iter()
        .filter(|word| !word.value.starts_with('-'))
        .count()
}

fn has_piped_grep(commands: &[Command]) -> bool {
    commands.iter().enumerate().any(|(index, command)| {
        let Some(word) = command.words.first() else {
            return false;
        };
        if !matches!(word.raw.as_str(), "grep" | "/usr/bin/grep" | "/bin/grep") {
            return false;
        }
        // A producer's nested substitutions can appear before its consumer.
        commands[..index]
            .iter()
            .rev()
            .find(|previous| previous.depth <= command.depth)
            .is_some_and(|previous| {
                previous.depth == command.depth && previous.terminator == Terminator::Pipe
            })
    })
}

fn in_place(command: &Command) -> bool {
    command
        .args()
        .iter()
        .any(|word| word.value.starts_with("-i") || word.value.starts_with("--in-place"))
}

fn has_file_operand(command: &Command) -> bool {
    let mut args = command.args().iter();
    while let Some(word) = args.next() {
        match word.value.as_str() {
            "-n" | "-c" | "--lines" | "--bytes" => {
                args.next();
            }
            flag if flag.starts_with('-') => (),
            _ => return true,
        }
    }
    false
}
