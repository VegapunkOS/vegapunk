//! Errors and the exit-code contract.
//!
//! [`Status`] is the only place where process exit codes are defined. The
//! contract is documented in `docs/cli.md` and recorded in ADR-003.

use std::fmt;
use std::io;

/// How a Vegapunk invocation ended. Each variant maps to one exit code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// The command did what was asked. Exit code 0.
    Success,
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
}

impl Error {
    /// The exit status this error ends the process with.
    #[must_use]
    pub const fn status(&self) -> Status {
        match self {
            Self::Usage(_) => Status::Usage,
            Self::Output(_) | Self::Io { .. } => Status::Runtime,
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
        }
    }
}

/// Escapes every control character except newline and tab, so that input
/// echoed in a diagnostic cannot inject terminal escape sequences.
fn escape_controls(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_control() && character != '\n' && character != '\t' {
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
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cli_05_status_codes_match_the_documented_contract() {
        assert_eq!(Status::Success.code(), 0);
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
    fn cli_07_output_error_exposes_its_io_source() {
        let error = Error::Output(io::Error::other("disk full"));
        let source = std::error::Error::source(&error).expect("a source");
        let io_error = source.downcast_ref::<io::Error>().expect("an io::Error");
        assert_eq!(io_error.to_string(), "disk full");
    }
}
