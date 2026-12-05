//! Errors and the exit-code contract.
//!
//! [`Status`] is the only place where process exit codes are defined. The
//! contract is documented in `docs/cli.md` and recorded in ADR-003.

use std::fmt;
use std::io;

use crate::files::Refusal;
use crate::interview::{MAX_ANSWER_BYTES, Topic};
use crate::manifest::{self, Invalid, NameProblem};

/// How a Vegapunk invocation ended. Each variant maps to one exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The command did what was asked. Exit code 0.
    Success,
    /// The command ran correctly, but its result is negative, as when
    /// `vegapunk doctor` finds a problem (ADR-003, 005-DR-03). Exit code 1.
    Negative,
    /// The invocation was invalid; retrying it unchanged will not help. Exit code 2.
    Usage,
    /// Vegapunk could not complete the operation, for example because of an I/O error. Exit code 3.
    Runtime,
}

impl Status {
    /// The numeric process exit code for this status.
    #[must_use]
    pub const fn code(self) -> u8 {
        match self {
            Self::Success => 0,
            Self::Negative => 1,
            Self::Usage => 2,
            Self::Runtime => 3,
        }
    }
}

impl From<Status> for std::process::ExitCode {
    fn from(status: Status) -> Self {
        Self::from(status.code())
    }
}

/// Everything that can make a Vegapunk invocation fail.
#[derive(Debug)]
pub enum Error {
    /// The command line could not be parsed.
    Usage(clap::Error),
    /// The command's output could not be written to standard output.
    Output(io::Error),
    /// A filesystem operation failed.
    Io {
        /// What Vegapunk was doing, as a verb: "list", "read", "create".
        action: &'static str,
        /// What it was doing it to, for people to read.
        path: String,
        /// The cause.
        source: io::Error,
    },
    /// The project name from `--name` or the directory breaks 001-MAN-03 (001-INI-02).
    InvalidName {
        /// The name, escaped for display.
        shown: String,
        /// What is wrong with it.
        problem: NameProblem,
    },
    /// An excluded directory given on the command line breaks 002-CFG-02.
    InvalidExclude {
        /// The path, escaped for display.
        shown: String,
        /// What is wrong with it.
        problem: &'static str,
    },
    /// The manifest would be larger than Vegapunk reads (002-CFG-04).
    TooLarge {
        /// Its size, in bytes.
        bytes: usize,
    },
    /// Detection cannot decide the layout and `--layout` was not given
    /// (001-INI-03). Holds the full message, from `report::undecided`.
    LayoutUndecided(String),
    /// `init` found something named `.vegapunk` (001-INI-04).
    AlreadyExists,
    /// There is no manifest in the project directory (001-PRJ-04).
    NoManifest {
        /// Whether `.vegapunk` exists without it (002-PRJ-03).
        directory: bool,
    },
    /// Something is at the temporary file's path (002-CMD-05).
    StaleTemporary,
    /// The manifest differs from the form Vegapunk writes (002-CMD-04).
    NotCanonical,
    /// A change `config` will not make, with the edit to make by hand
    /// (002-CMD-04, 002-CMD-06).
    ByHand {
        /// Why `config` will not make it.
        cause: Box<Error>,
        /// The same change, by hand.
        edit: String,
    },
    /// The manifest cannot be replaced without changing its links, owner, or
    /// group (002-CMD-06).
    Unreplaceable(Refusal),
    /// A failure after the manifest was replaced (002-CMD-08).
    AfterChange {
        /// What failed.
        cause: Box<Error>,
        /// Whether the change was flushed to disk.
        durable: bool,
    },
    /// The manifest breaks 001-MAN-01 to 001-MAN-04 (001-PRJ-05).
    InvalidManifest(Invalid),
    /// `.vegapunk` is not a directory, or the manifest is not a regular file (001-FS-01).
    WrongFileType {
        /// `.vegapunk` or `.vegapunk/project.toml`.
        path: &'static str,
        /// "a directory" or "a regular file".
        expected: &'static str,
        /// What was found, such as "a symbolic link".
        found: &'static str,
    },
    /// Standard input ended before the interview's question was answered
    /// (004-INT-06).
    InputEnded(Topic),
    /// A question of the interview got its last invalid answer (004-INT-06).
    NoValidAnswer(Topic),
    /// An answer to the interview is longer than it reads (004-INT-06).
    AnswerTooLong,
    /// The project directory was moved or replaced during the interview
    /// (004-INT-07).
    Moved,
    /// A failure, after which clean-up could not remove everything (001-INI-06).
    LeftBehind {
        /// The failure that started the clean-up.
        cause: Box<Error>,
        /// What is left, for people to read.
        left: Vec<String>,
    },
}

impl Error {
    /// The exit status this error ends the process with.
    #[must_use]
    pub const fn status(&self) -> Status {
        match self {
            Self::Usage(_)
            | Self::InvalidName { .. }
            | Self::InvalidExclude { .. }
            | Self::TooLarge { .. }
            | Self::LayoutUndecided(_)
            | Self::InputEnded(_)
            | Self::NoValidAnswer(_)
            | Self::AnswerTooLong => Status::Usage,
            Self::Output(_)
            | Self::Io { .. }
            | Self::AlreadyExists
            | Self::NoManifest { .. }
            | Self::StaleTemporary
            | Self::NotCanonical
            | Self::ByHand { .. }
            | Self::Unreplaceable(_)
            | Self::AfterChange { .. }
            | Self::InvalidManifest(_)
            | Self::WrongFileType { .. }
            | Self::Moved
            | Self::LeftBehind { .. } => Status::Runtime,
        }
    }
}

/// Renders the complete diagnostic shown to the user, ending with a newline.
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            // clap renders the offending input, a suggestion when one exists,
            // and a pointer to `--help`. The input is untrusted, so control
            // characters in it are escaped (000-CLI-06).
            Self::Usage(error) => f.write_str(&escape_controls(&error.render().to_string())),
            Self::Output(error) => writeln!(f, "error: could not write output: {error}"),
            Self::Io {
                action,
                path,
                source,
            } => writeln!(f, "error: could not {action} {path}: {source}"),
            Self::InvalidName { shown, problem } => write!(
                f,
                "error: cannot use '{shown}' as the project name: {}\n\
                 Choose a name with --name, for example: vegapunk init --name my-project\n",
                problem.describe()
            ),
            Self::InvalidExclude { shown, problem } => {
                writeln!(f, "error: cannot exclude '{shown}': {problem}")
            }
            Self::TooLarge { bytes } => write!(
                f,
                "error: the manifest would be {bytes} bytes, more than the limit of {}\n\
                 Exclude fewer directories, or shorter paths.\n",
                manifest::MAX_BYTES
            ),
            Self::LayoutUndecided(message) => f.write_str(message),
            Self::AlreadyExists => f.write_str(
                "error: .vegapunk already exists, so init changed nothing\n\
                 If an earlier vegapunk init was interrupted, remove .vegapunk and run it again.\n",
            ),
            Self::NoManifest { directory: false } => f.write_str(
                "error: no Vegapunk project here: .vegapunk/project.toml was not found\n\
                 Run vegapunk init to create one.\n",
            ),
            Self::NoManifest { directory: true } => f.write_str(
                "error: no Vegapunk project here: .vegapunk exists, but .vegapunk/project.toml \
                 was not found\n\
                 If an earlier vegapunk init was interrupted, remove .vegapunk and run vegapunk \
                 init again.\n",
            ),
            Self::StaleTemporary => f.write_str(
                "error: .vegapunk/project.toml.tmp already exists, so vegapunk config changed \
                 nothing\n\
                 If an earlier vegapunk command was interrupted, remove it and run the command \
                 again.\n",
            ),
            Self::NotCanonical => writeln!(
                f,
                "error: {} differs from the form vegapunk writes, so vegapunk config will not \
                 rewrite it\nRewriting it would lose its comments or formatting.",
                manifest::PATH
            ),
            Self::ByHand { cause, edit } => writeln!(f, "{cause}Make the change by hand: {edit}"),
            Self::Unreplaceable(Refusal::Links) => writeln!(
                f,
                "error: {} has other hard links, and replacing it would separate them",
                manifest::PATH
            ),
            Self::Unreplaceable(Refusal::Owner) => writeln!(
                f,
                "error: {} belongs to another owner or group, and replacing it would change them",
                manifest::PATH
            ),
            Self::AfterChange { cause, durable } => write!(
                f,
                "{cause}The change to {} was made{}.\nRunning the same command again is safe.\n",
                manifest::PATH,
                if *durable {
                    ""
                } else {
                    ", but it may not survive a crash"
                }
            ),
            Self::InvalidManifest(Invalid {
                problem,
                position: Some(position),
            }) => writeln!(
                f,
                "error: invalid manifest {}:{}:{}: {problem}",
                manifest::PATH,
                position.line,
                position.column
            ),
            Self::InvalidManifest(Invalid {
                problem,
                position: None,
            }) => writeln!(f, "error: invalid manifest {}: {problem}", manifest::PATH),
            Self::WrongFileType {
                path,
                expected,
                found,
            } => writeln!(f, "error: {path} is {found}, not {expected}"),
            Self::InputEnded(topic) => writeln!(
                f,
                "error: standard input ended with no answer for {}",
                topic.describe()
            ),
            Self::NoValidAnswer(topic) => writeln!(
                f,
                "error: no valid answer for {} after {} attempts",
                topic.describe(),
                crate::interview::ATTEMPTS
            ),
            Self::Moved => f.write_str(
                "error: the project directory was moved or replaced while init was asking, \
                 so init created nothing\n",
            ),
            Self::AnswerTooLong => writeln!(
                f,
                "error: an answer is longer than {} bytes",
                crate::report::thousands(MAX_ANSWER_BYTES)
            ),
            Self::LeftBehind { cause, left } => writeln!(
                f,
                "{cause}error: could not clean up; left behind: {}",
                left.join(", ")
            ),
        }
    }
}

/// Escapes every control character except newline and tab, and every
/// bidirectional formatting character, so that input echoed in a diagnostic
/// cannot inject terminal escape sequences or reorder the text (003-REP-03).
fn escape_controls(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if crate::text::needs_escape(character) && character != '\n' && character != '\t' {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
    escaped
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Usage(error) => Some(error),
            Self::Output(error) | Self::Io { source: error, .. } => Some(error),
            Self::LeftBehind { cause, .. }
            | Self::AfterChange { cause, .. }
            | Self::ByHand { cause, .. } => Some(cause.as_ref()),
            Self::InvalidName { .. }
            | Self::InvalidExclude { .. }
            | Self::TooLarge { .. }
            | Self::LayoutUndecided(_)
            | Self::AlreadyExists
            | Self::NoManifest { .. }
            | Self::StaleTemporary
            | Self::NotCanonical
            | Self::Unreplaceable(_)
            | Self::InvalidManifest(_)
            | Self::WrongFileType { .. }
            | Self::InputEnded(_)
            | Self::NoValidAnswer(_)
            | Self::AnswerTooLong
            | Self::Moved => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_05_status_codes_match_the_documented_contract() {
        assert_eq!(Status::Success.code(), 0);
        assert_eq!(Status::Negative.code(), 1);
        assert_eq!(Status::Usage.code(), 2);
        assert_eq!(Status::Runtime.code(), 3);
    }

    #[test]
    fn cli_05_usage_errors_end_with_the_usage_status() {
        let error = Error::Usage(clap::Error::new(clap::error::ErrorKind::UnknownArgument));
        assert_eq!(error.status(), Status::Usage);
        let source = std::error::Error::source(&error).expect("a source");
        assert!(source.downcast_ref::<clap::Error>().is_some());
    }

    #[test]
    fn s002_prj_03_no_manifest_messages() {
        assert_eq!(
            Error::NoManifest { directory: false }.to_string(),
            "error: no Vegapunk project here: .vegapunk/project.toml was not found\n\
             Run vegapunk init to create one.\n"
        );
        assert_eq!(
            Error::NoManifest { directory: true }.to_string(),
            "error: no Vegapunk project here: .vegapunk exists, but .vegapunk/project.toml \
             was not found\n\
             If an earlier vegapunk init was interrupted, remove .vegapunk and run vegapunk \
             init again.\n"
        );
    }

    #[test]
    fn cmd_05_stale_temporary_message() {
        let error = Error::StaleTemporary;
        assert_eq!(error.status(), Status::Runtime);
        assert_eq!(
            error.to_string(),
            "error: .vegapunk/project.toml.tmp already exists, so vegapunk config changed nothing\n\
             If an earlier vegapunk command was interrupted, remove it and run the command again.\n"
        );
    }

    #[test]
    fn cmd_06_refusal_messages() {
        for (refusal, message) in [
            (
                Refusal::Links,
                "error: .vegapunk/project.toml has other hard links, \
                 and replacing it would separate them\n",
            ),
            (
                Refusal::Owner,
                "error: .vegapunk/project.toml belongs to another owner or group, \
                 and replacing it would change them\n",
            ),
        ] {
            let error = Error::Unreplaceable(refusal);
            assert_eq!(error.status(), Status::Runtime);
            assert_eq!(error.to_string(), message);
        }
    }

    #[test]
    fn cmd_08_after_change_messages() {
        let sync = || {
            Box::new(Error::Io {
                action: "sync",
                path: ".vegapunk".to_owned(),
                source: io::Error::other("no"),
            })
        };
        let error = Error::AfterChange {
            cause: sync(),
            durable: false,
        };
        assert_eq!(error.status(), Status::Runtime);
        assert_eq!(
            error.to_string(),
            "error: could not sync .vegapunk: no\n\
             The change to .vegapunk/project.toml was made, but it may not survive a crash.\n\
             Running the same command again is safe.\n"
        );
        let error = Error::AfterChange {
            cause: Box::new(Error::Output(io::Error::other("full"))),
            durable: true,
        };
        assert_eq!(
            error.to_string(),
            "error: could not write output: full\n\
             The change to .vegapunk/project.toml was made.\n\
             Running the same command again is safe.\n"
        );
        assert!(std::error::Error::source(&error).is_some());
    }

    #[test]
    fn cli_07_output_errors_end_with_the_runtime_status() {
        let error = Error::Output(io::Error::other("disk full"));
        assert_eq!(error.status(), Status::Runtime);
    }

    #[test]
    fn cli_07_output_error_message_names_the_failure_and_its_cause() {
        let error = Error::Output(io::Error::other("disk full"));
        assert_eq!(
            error.to_string(),
            "error: could not write output: disk full\n"
        );
    }

    #[test]
    fn det_05_io_error_names_the_action_and_the_path() {
        let error = Error::Io {
            action: "list",
            path: "the project directory".to_owned(),
            source: io::Error::other("permission denied"),
        };
        assert_eq!(error.status(), Status::Runtime);
        assert_eq!(
            error.to_string(),
            "error: could not list the project directory: permission denied\n"
        );
        let source = std::error::Error::source(&error).expect("a source");
        assert!(source.downcast_ref::<io::Error>().is_some());
    }

    #[test]
    fn ini_02_invalid_name_suggests_the_option() {
        let error = Error::InvalidName {
            shown: " x".to_owned(),
            problem: NameProblem::SurroundingWhitespace,
        };
        assert_eq!(error.status(), Status::Usage);
        assert_eq!(
            error.to_string(),
            "error: cannot use ' x' as the project name: it starts or ends with whitespace\n\
             Choose a name with --name, for example: vegapunk init --name my-project\n"
        );
    }

    #[test]
    fn ini_03_undecided_layout_is_a_usage_error() {
        let error = Error::LayoutUndecided("error: cannot tell\n".to_owned());
        assert_eq!(error.status(), Status::Usage);
        assert_eq!(error.to_string(), "error: cannot tell\n");
    }

    #[test]
    fn ini_04_already_exists_says_what_to_do() {
        assert_eq!(Error::AlreadyExists.status(), Status::Runtime);
        assert_eq!(
            Error::AlreadyExists.to_string(),
            "error: .vegapunk already exists, so init changed nothing\n\
             If an earlier vegapunk init was interrupted, remove .vegapunk and run it again.\n"
        );
    }

    #[test]
    fn prj_04_no_manifest_suggests_init() {
        for directory in [false, true] {
            assert_eq!(Error::NoManifest { directory }.status(), Status::Runtime);
        }
        assert_eq!(
            Error::NoManifest { directory: false }.to_string(),
            "error: no Vegapunk project here: .vegapunk/project.toml was not found\n\
             Run vegapunk init to create one.\n"
        );
    }

    #[test]
    fn prj_05_invalid_manifest_names_the_file_and_the_position() {
        let error = Error::InvalidManifest(Invalid {
            problem: "schema 1 is not supported; this version reads schema 0".to_owned(),
            position: Some(manifest::Position {
                line: 1,
                column: 10,
            }),
        });
        assert_eq!(error.status(), Status::Runtime);
        assert_eq!(
            error.to_string(),
            "error: invalid manifest .vegapunk/project.toml:1:10: \
             schema 1 is not supported; this version reads schema 0\n"
        );
        let error = Error::InvalidManifest(Invalid {
            problem: "the manifest is larger than 64 KiB".to_owned(),
            position: None,
        });
        assert_eq!(
            error.to_string(),
            "error: invalid manifest .vegapunk/project.toml: the manifest is larger than 64 KiB\n"
        );
    }

    #[test]
    fn fs_01_wrong_file_type_names_what_was_found() {
        let error = Error::WrongFileType {
            path: ".vegapunk",
            expected: "a directory",
            found: "a symbolic link",
        };
        assert_eq!(error.status(), Status::Runtime);
        assert_eq!(
            error.to_string(),
            "error: .vegapunk is a symbolic link, not a directory\n"
        );
    }

    #[test]
    fn ini_06_left_behind_names_the_cause_and_what_is_left() {
        let error = Error::LeftBehind {
            cause: Box::new(Error::Output(io::Error::other("disk full"))),
            left: vec![".vegapunk/project.toml".to_owned(), ".vegapunk".to_owned()],
        };
        assert_eq!(error.status(), Status::Runtime);
        assert_eq!(
            error.to_string(),
            "error: could not write output: disk full\n\
             error: could not clean up; left behind: .vegapunk/project.toml, .vegapunk\n"
        );
        assert!(std::error::Error::source(&error).is_some());
    }

    #[test]
    fn s001_cli_05_usage_errors_escape_controls_a_parse_left_raw() {
        // Arguments reach clap escaped (cli.rs); this is the second line of
        // defense for any usage error built from raw text.
        let raw = clap::Command::new("vegapunk").error(
            clap::error::ErrorKind::InvalidValue,
            "bad \u{1b}[31m value\u{9b}\nsecond\tline",
        );
        let shown = Error::Usage(raw).to_string();
        assert!(
            shown.contains("bad \\u{1b}[31m value\\u{9b}\nsecond\tline"),
            "{shown:?}"
        );
    }

    #[test]
    fn rep_03_usage_errors_escape_bidirectional_characters() {
        let raw = clap::Command::new("vegapunk").error(
            clap::error::ErrorKind::InvalidValue,
            "bad \u{202e}value\u{2066}\nsecond",
        );
        let shown = Error::Usage(raw).to_string();
        assert!(
            shown.contains("bad \\u{202e}value\\u{2066}\nsecond"),
            "{shown:?}"
        );
    }

    #[test]
    fn cli_07_output_error_exposes_its_io_source() {
        let error = Error::Output(io::Error::other("disk full"));
        let source = std::error::Error::source(&error).expect("a source");
        let io_error = source.downcast_ref::<io::Error>().expect("an io::Error");
        assert_eq!(io_error.to_string(), "disk full");
    }
}
