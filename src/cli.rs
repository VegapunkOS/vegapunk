//! Command-line interface: argument parsing and dispatch.

use std::ffi::OsString;
use std::io::{self, Write};

use clap::Command;
use clap::error::ErrorKind;

use crate::error::{Error, Status};

/// The command-line definition. Vegapunk has no commands yet, only `--help`
/// and `--version`.
fn command() -> Command {
    Command::new("vegapunk")
        .bin_name("vegapunk")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Vegapunk OS\nEngineering control plane for agentic software development")
        .arg_required_else_help(true)
}

/// Runs one invocation of `vegapunk`.
///
/// `args` includes the program name, as returned by [`std::env::args_os`].
/// Requested output goes to `stdout`; diagnostics go to `stderr`.
pub fn run<I, T>(args: I, stdout: &mut dyn Write, stderr: &mut dyn Write) -> Status
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    match execute(args, stdout) {
        Ok(()) => Status::Success,
        Err(error) => {
            // If standard error cannot be written either, nothing else can
            // report the failure; the exit code still does.
            let _ = write!(stderr, "{error}").and_then(|()| stderr.flush());
            error.status()
        }
    }
}

fn execute<I, T>(args: I, stdout: &mut dyn Write) -> Result<(), Error>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    match command().try_get_matches_from(args) {
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) =>
        {
            write_output(stdout, &error.render().to_string())
        }
        Err(error) => Err(Error::Usage(error)),
        // Unreachable today: `arg_required_else_help` rejects every invocation
        // without user arguments, and no other arguments exist. It stays a
        // usage error so that a future change cannot turn it into a silent success.
        Ok(_) => Err(Error::Usage(
            command().error(ErrorKind::MissingSubcommand, "no command was given"),
        )),
    }
}

/// Writes requested output. A reader that stops reading early, as in
/// `vegapunk --help | head -1`, is not an error.
fn write_output(stdout: &mut dyn Write, text: &str) -> Result<(), Error> {
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => Err(Error::Output(error)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;

    /// A writer whose every operation fails with the given error kind.
    struct Failing(io::ErrorKind);

    impl Write for Failing {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(self.0.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(self.0.into())
        }
    }

    /// A writer that accepts data but fails when flushed, as a buffered
    /// standard output does when the final write fails.
    struct FailsOnFlush;

    impl Write for FailsOnFlush {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::StorageFull.into())
        }
    }

    fn invoke(args: &[&str]) -> (Status, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let argv = std::iter::once("vegapunk").chain(args.iter().copied());
        let status = run(argv, &mut out, &mut err);
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
        (status, text(out), text(err))
    }

    #[test]
    fn cli_01_help_goes_to_stdout() {
        let (status, out, err) = invoke(&["--help"]);
        assert_eq!(status, Status::Success);
        assert!(out.contains("Usage: vegapunk"));
        assert!(err.is_empty());
    }

    #[test]
    fn cli_04_usage_errors_go_to_stderr_only() {
        let (status, out, err) = invoke(&["--frobnicate"]);
        assert_eq!(status, Status::Usage);
        assert!(out.is_empty());
        assert!(err.contains("--frobnicate"));
    }

    #[test]
    fn cli_07_failed_output_write_is_reported_as_a_runtime_error() {
        let mut err = Vec::new();
        let status = run(
            ["vegapunk", "--help"],
            &mut Failing(io::ErrorKind::StorageFull),
            &mut err,
        );
        assert_eq!(status, Status::Runtime);
        assert!(
            String::from_utf8(err)
                .unwrap()
                .starts_with("error: could not write output:")
        );
    }

    #[test]
    fn cli_07_failed_output_flush_is_reported_as_a_runtime_error() {
        let mut err = Vec::new();
        let status = run(["vegapunk", "--version"], &mut FailsOnFlush, &mut err);
        assert_eq!(status, Status::Runtime);
        assert!(!err.is_empty());
    }

    #[test]
    fn rob_02_closed_pipe_ends_quietly_with_success() {
        let mut err = Vec::new();
        let status = run(
            ["vegapunk", "--help"],
            &mut Failing(io::ErrorKind::BrokenPipe),
            &mut err,
        );
        assert_eq!(status, Status::Success);
        assert!(err.is_empty());
    }

    #[test]
    fn rob_02_failed_stderr_write_still_returns_the_error_status() {
        let mut out = Vec::new();
        let status = run(
            ["vegapunk", "--frobnicate"],
            &mut out,
            &mut Failing(io::ErrorKind::BrokenPipe),
        );
        assert_eq!(status, Status::Usage);
    }
}
