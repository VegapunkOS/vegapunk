//! Command-line interface: argument parsing and dispatch.

use std::ffi::{OsStr, OsString};
use std::io::{self, Write};
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::PathBuf;

use clap::error::ErrorKind;
use clap::{Arg, ArgAction, ArgMatches, Command};

use crate::error::{Error, Status};
use crate::files::Streams;
use crate::interview::Interview;
use crate::manifest::{Change, Layout};
use crate::project::{self, InitOptions};
use crate::report;
use crate::text::escape;

/// The command-line definition (docs/cli.md).
fn command() -> Command {
    Command::new("vegapunk")
        .bin_name("vegapunk")
        .version(env!("CARGO_PKG_VERSION"))
        .about("Vegapunk OS\nEngineering control plane for agentic software development")
        .arg_required_else_help(true)
        .disable_help_subcommand(true)
        .subcommand(
            Command::new("init")
                .about("Make the current directory a Vegapunk project")
                .arg(
                    Arg::new("name")
                        .long("name")
                        .value_name("NAME")
                        .value_parser(clap::value_parser!(OsString))
                        .help("The project name [default: the directory's name]"),
                )
                .arg(
                    Arg::new("layout")
                        .long("layout")
                        .value_name("LAYOUT")
                        .value_parser(["single", "monorepo"])
                        .help("Record the layout instead of detecting it"),
                )
                .arg(
                    Arg::new("exclude")
                        .long("exclude")
                        .value_name("PATH")
                        .action(ArgAction::Append)
                        .value_parser(clap::value_parser!(OsString))
                        .help("Do not detect inside this directory (repeatable)"),
                )
                .arg(
                    Arg::new("interactive")
                        .long("interactive")
                        .action(ArgAction::SetTrue)
                        .help("Ask what detection cannot settle; read the answers from standard input"),
                )
                .arg(json()),
        )
        .subcommand(
            Command::new("project")
                .about("Show the project in the current directory and what Vegapunk detects")
                .arg(json()),
        )
        .subcommand(
            Command::new("doctor")
                .about("Check whether Vegapunk can work with the project, and what to look at")
                .arg(json()),
        )
        .subcommand(
            Command::new("config")
                .about("Change a decision recorded in the project's manifest")
                .subcommand_required(true)
                .arg_required_else_help(true)
                .subcommand(
                    action("set", "Decide the layout", "layout").arg(
                        Arg::new("value")
                            .value_name("VALUE")
                            .required(true)
                            .value_parser(["single", "monorepo"])
                            .help("The layout"),
                    ),
                )
                .subcommand(action("unset", "Leave the layout undecided", "layout"))
                .subcommand(
                    action("add", "Exclude a directory from detection", "exclude").arg(path()),
                )
                .subcommand(action("remove", "Stop excluding a directory", "exclude").arg(path())),
        )
}

/// A `config` action whose first argument is the one key it changes.
fn action(name: &'static str, about: &'static str, key: &'static str) -> Command {
    Command::new(name)
        .about(about)
        .arg_required_else_help(true)
        .arg(
            Arg::new("key")
                .value_name("KEY")
                .required(true)
                .value_parser([key])
                .help("The decision to change"),
        )
}

/// The directory argument of `config add` and `config remove`.
fn path() -> Arg {
    Arg::new("path")
        .value_name("PATH")
        .required(true)
        .value_parser(clap::value_parser!(OsString))
        .help("A directory, relative to the project directory")
}

fn json() -> Arg {
    Arg::new("json")
        .long("json")
        .action(ArgAction::SetTrue)
        .help("Print the report as one JSON object")
}

/// Runs one invocation of `vegapunk`.
///
/// `args` includes the program name, as returned by [`std::env::args_os`].
/// Requested output goes to `stdout`; diagnostics go to `stderr`.
/// `interview_streams` opens standard input and standard error for
/// `init --interactive` only (ADR-007).
/// `current_dir` is the result of reading the current directory; a failure
/// matters only to a command that needs it, so `--help` still works in a
/// deleted directory.
pub fn run<I, T>(
    args: I,
    current_dir: io::Result<PathBuf>,
    interview_streams: &mut dyn FnMut() -> Result<Streams, Error>,
    stdout: &mut dyn Write,
    stderr: &mut dyn Write,
) -> Status
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    match execute(args, current_dir, interview_streams, stdout) {
        Ok(status) => status,
        Err(error) => {
            // If standard error cannot be written either, nothing else can
            // report the failure; the exit code still does.
            let _ = write!(stderr, "{error}").and_then(|()| stderr.flush());
            error.status()
        }
    }
}

fn execute<I, T>(
    args: I,
    current_dir: io::Result<PathBuf>,
    interview_streams: &mut dyn FnMut() -> Result<Streams, Error>,
    stdout: &mut dyn Write,
) -> Result<Status, Error>
where
    I: IntoIterator<Item = T>,
    T: Into<OsString> + Clone,
{
    let args: Vec<OsString> = args.into_iter().map(Into::into).collect();
    match command().try_get_matches_from(&args) {
        Err(error)
            if matches!(
                error.kind(),
                ErrorKind::DisplayHelp | ErrorKind::DisplayVersion
            ) =>
        {
            report::write(stdout, &error.render().to_string()).map(|()| Status::Success)
        }
        Err(error) => Err(Error::Usage(escaped_diagnostic(error, &args))),
        Ok(matches) => dispatch(&matches, current_dir, interview_streams, stdout),
    }
}

/// The error to show for a failed parse (001-CLI-05).
///
/// The parse of the arguments as given decides the outcome. Its rendered text
/// cannot be escaped afterwards, because clap's own line breaks look like
/// those of the arguments. So the arguments are parsed again with every
/// control character escaped, and that text is shown if it reports the same
/// kind of error; without control characters, it is the same parse. Otherwise
/// a message of our own names the error kind and lists the escaped arguments.
fn escaped_diagnostic(error: clap::Error, args: &[OsString]) -> clap::Error {
    let escaped: Vec<OsString> = args.iter().map(|arg| escape_arg(arg)).collect();
    match command().try_get_matches_from(&escaped) {
        Err(again) if again.kind() == error.kind() => again,
        _ => {
            let shown: Vec<String> = escaped
                .iter()
                .skip(1)
                .map(|arg| arg.to_string_lossy().into_owned())
                .collect();
            command().error(
                error.kind(),
                format!("invalid arguments: {}", shown.join(" ")),
            )
        }
    }
}

/// Escapes every control character in an argument, keeping bytes that are
/// not valid UTF-8 as they are.
fn escape_arg(arg: &OsStr) -> OsString {
    let mut bytes = Vec::with_capacity(arg.len());
    for chunk in arg.as_bytes().utf8_chunks() {
        bytes.extend_from_slice(escape(chunk.valid()).as_bytes());
        bytes.extend_from_slice(chunk.invalid());
    }
    OsString::from_vec(bytes)
}

fn dispatch(
    matches: &ArgMatches,
    current_dir: io::Result<PathBuf>,
    interview_streams: &mut dyn FnMut() -> Result<Streams, Error>,
    stdout: &mut dyn Write,
) -> Result<Status, Error> {
    let root = || {
        current_dir.map_err(|source| Error::Io {
            action: "read",
            path: "the current directory".to_owned(),
            source,
        })
    };
    match matches.subcommand() {
        Some(("init", arguments)) => {
            let options = InitOptions {
                name: arguments.get_one::<OsString>("name").cloned(),
                layout: match arguments.get_one::<String>("layout").map(String::as_str) {
                    Some("single") => Some(Layout::Single),
                    Some("monorepo") => Some(Layout::Monorepo),
                    _ => None,
                },
                exclude: arguments
                    .get_many::<OsString>("exclude")
                    .map(|paths| paths.cloned().collect())
                    .unwrap_or_default(),
                json: arguments.get_flag("json"),
                interactive: arguments.get_flag("interactive"),
            };
            if options.interactive {
                // Standard input is opened and read only on request
                // (004-INT-01).
                let root = root()?;
                let (mut input, mut output) = interview_streams()?;
                let mut questions = Interview::new(&mut *input, &mut *output);
                project::init_interactive(&root, &options, stdout, &mut questions)
            } else {
                project::init(&root()?, &options, stdout)
            }
            .map(|()| Status::Success)
        }
        Some(("project", arguments)) => {
            project::show(&root()?, arguments.get_flag("json"), stdout).map(|()| Status::Success)
        }
        Some(("doctor", arguments)) => {
            // A closed output wins over the checks (005-DR-03).
            match project::doctor(&root()?, arguments.get_flag("json"), stdout)? {
                project::Outcome::Problems => Ok(Status::Negative),
                project::Outcome::Healthy | project::Outcome::Closed => Ok(Status::Success),
            }
        }
        Some(("config", arguments)) => {
            // The arguments are checked before the current directory is read
            // (002-CMD-09).
            let change = change(arguments)?;
            project::config(&root()?, &change, stdout).map(|()| Status::Success)
        }
        // Unreachable: `arg_required_else_help` rejects an invocation without
        // a command, and clap rejects unknown ones. It stays a usage error so
        // that a future change cannot turn it into a silent success.
        _ => Err(Error::Usage(
            command().error(ErrorKind::MissingSubcommand, "no command was given"),
        )),
    }
}

/// The change a `config` invocation asks for (002-CMD-01).
fn change(matches: &ArgMatches) -> Result<Change, Error> {
    let path = |arguments: &ArgMatches| {
        arguments
            .get_one::<OsString>("path")
            .map_or_else(|| Err(missing()), |path| project::exclude_path(path))
    };
    match matches.subcommand() {
        Some(("set", arguments)) => {
            match arguments.get_one::<String>("value").map(String::as_str) {
                Some("single") => Ok(Change::SetLayout(Layout::Single)),
                Some("monorepo") => Ok(Change::SetLayout(Layout::Monorepo)),
                _ => Err(missing()),
            }
        }
        Some(("unset", _)) => Ok(Change::UnsetLayout),
        Some(("add", arguments)) => Ok(Change::AddExclude(path(arguments)?)),
        Some(("remove", arguments)) => Ok(Change::RemoveExclude(path(arguments)?)),
        _ => Err(missing()),
    }
}

/// Unreachable: clap requires every action and argument and limits their
/// values. It stays a usage error so that a future change cannot turn it into
/// a silent success.
fn missing() -> Error {
    Error::Usage(command().error(ErrorKind::MissingSubcommand, "no complete change was given"))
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

    /// For invocations that never open the interview's streams.
    fn no_streams() -> Result<Streams, Error> {
        Ok((Box::new(&b""[..]), Box::new(Vec::new())))
    }

    #[allow(clippy::disallowed_methods)]
    fn fs_project(root: &std::path::Path) {
        std::fs::write(root.join("Cargo.toml"), "[package]\n").unwrap();
    }

    fn invoke(args: &[&str]) -> (Status, String, String) {
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let argv = std::iter::once("vegapunk").chain(args.iter().copied());
        let status = run(
            argv,
            Ok(PathBuf::from(".")),
            &mut no_streams,
            &mut out,
            &mut err,
        );
        let text = |bytes: Vec<u8>| String::from_utf8(bytes).unwrap();
        (status, text(out), text(err))
    }

    /// The words a POSIX shell makes of `line`, which may use single quotes
    /// and nothing else of shell syntax; `None` for anything else.
    fn shell_words(line: &str) -> Option<Vec<String>> {
        let mut words = Vec::new();
        let mut word: Option<String> = None;
        let mut quoted = false;
        for character in line.chars() {
            match character {
                '\'' => {
                    quoted = !quoted;
                    word.get_or_insert_with(String::new);
                }
                _ if quoted => word.get_or_insert_with(String::new).push(character),
                ' ' => words.extend(word.take()),
                '"' | '\\' | '$' | '`' | '|' | '&' | ';' | '<' | '>' | '(' | ')' | '*' | '?'
                | '[' | ']' | '#' | '~' | '{' | '}' | '!' | '\t' => return None,
                _ => word.get_or_insert_with(String::new).push(character),
            }
        }
        if quoted {
            return None;
        }
        words.extend(word);
        Some(words)
    }

    #[test]
    fn agt_01_shell_words() {
        assert_eq!(
            shell_words("vegapunk init --exclude 'a b' --name=it''s"),
            Some(
                ["vegapunk", "init", "--exclude", "a b", "--name=its"]
                    .map(String::from)
                    .to_vec()
            )
        );
        assert_eq!(
            shell_words("vegapunk ''"),
            Some(vec!["vegapunk".into(), String::new()])
        );
        for line in [
            "vegapunk <dir>",
            "vegapunk \"a\"",
            "vegapunk 'open",
            "a | b",
            "a $X",
        ] {
            assert_eq!(shell_words(line), None, "{line}");
        }
    }

    #[test]
    fn agt_01_skill_front_matter_and_commands() {
        let skill = include_str!("../skills/vegapunk/SKILL.md");
        let mut lines = skill.lines();
        assert_eq!(lines.next(), Some("---"));
        let front: Vec<&str> = lines.by_ref().take_while(|line| *line != "---").collect();
        assert!(front.contains(&"name: vegapunk"), "{front:?}");
        let description = front
            .iter()
            .find_map(|line| line.strip_prefix("description: "))
            .expect("a one-line description");
        assert!(!description.trim().is_empty());
        assert!(description.chars().count() <= 1024);
        // Exactly the two keys, once each, and a description that plain YAML
        // reads as one string.
        assert_eq!(front.len(), 2, "{front:?}");
        assert!(front.iter().any(|line| line.starts_with("description: ")));
        // A plain YAML scalar that YAML reads as a string, not a flow
        // collection, an alias, a number, or a boolean.
        assert!(!description.contains(": ") && !description.contains(" #"));
        assert!(!description.starts_with([
            '"', '\'', '&', '*', '!', '|', '>', '%', '@', '`', '[', ']', '{', '}', ',', '#', '-',
            '?', ':'
        ]));
        assert!(description.chars().any(char::is_alphabetic));
        assert!(description.contains(' '), "a sentence, not a YAML keyword");

        let mut fenced = false;
        let mut commands = Vec::new();
        for line in lines.map(str::trim_start) {
            if line.starts_with("```") {
                fenced = !fenced;
            } else if fenced {
                // A console prompt does not hide an example from the test.
                let line = line.strip_prefix("$ ").unwrap_or(line);
                if line.split_whitespace().next() == Some("vegapunk") {
                    commands.push(line);
                }
            }
        }
        assert!(!fenced, "a fenced block is not closed");
        assert!(commands.len() >= 3, "{commands:?}");
        for line in commands {
            let words = shell_words(line);
            assert!(words.is_some(), "shell syntax in {line}");
            let words = words.unwrap_or_default();
            assert!(!words.iter().any(|word| word == "--interactive"), "{line}");
            assert!(
                command().try_get_matches_from(&words).is_ok(),
                "the parser refuses {line}"
            );
        }
    }

    #[test]
    fn dr_01_doctor_is_parsed() {
        for args in [
            &["vegapunk", "doctor"][..],
            &["vegapunk", "doctor", "--json"],
        ] {
            let matches = command().try_get_matches_from(args).unwrap();
            assert!(matches.subcommand_matches("doctor").is_some(), "{args:?}");
        }
        assert!(
            command()
                .try_get_matches_from(["vegapunk", "doctor", "--fix"])
                .is_err()
        );
    }

    #[test]
    fn dr_03_problems_exit_with_1() {
        let dir = tempfile::tempdir().unwrap();
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let doctor = |out: &mut Vec<u8>, err: &mut Vec<u8>| {
            run(
                ["vegapunk", "doctor"],
                Ok(dir.path().to_path_buf()),
                &mut no_streams,
                out,
                err,
            )
        };
        // No manifest: a problem.
        assert_eq!(doctor(&mut out, &mut err), Status::Negative);
        assert!(err.is_empty());
        fs_project(dir.path());
        let status = run(
            ["vegapunk", "init"],
            Ok(dir.path().to_path_buf()),
            &mut no_streams,
            &mut out,
            &mut err,
        );
        assert_eq!(status, Status::Success);
        // Warnings only: no CI, README, and so on.
        assert_eq!(doctor(&mut out, &mut err), Status::Success);
    }

    #[test]
    fn int_01_option_is_parsed() {
        for args in [
            &["vegapunk", "init", "--interactive"][..],
            &[
                "vegapunk",
                "init",
                "--interactive",
                "--name",
                "x",
                "--layout",
                "single",
                "--exclude",
                "a",
                "--json",
            ],
        ] {
            let matches = command().try_get_matches_from(args).unwrap();
            let init = matches.subcommand_matches("init").unwrap();
            assert!(init.get_flag("interactive"), "{args:?}");
        }
        let matches = command()
            .try_get_matches_from(["vegapunk", "init"])
            .unwrap();
        assert!(
            !matches
                .subcommand_matches("init")
                .unwrap()
                .get_flag("interactive")
        );
    }

    #[test]
    fn int_01_without_the_option_input_is_not_read() {
        let dir = tempfile::tempdir().unwrap();
        let mut opened = false;
        let mut streams = || -> Result<Streams, Error> {
            opened = true;
            Ok((Box::new(&b""[..]), Box::new(Vec::new())))
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run(
            ["vegapunk", "init", "--name", "x"],
            Ok(dir.path().to_path_buf()),
            &mut streams,
            &mut out,
            &mut err,
        );
        assert_eq!(status, Status::Success);
        assert!(!opened, "init opened standard input without --interactive");
    }

    #[test]
    fn int_06_failed_streams_are_runtime_errors() {
        let dir = tempfile::tempdir().unwrap();
        fs_project(dir.path());
        let mut streams = || -> Result<Streams, Error> {
            Err(Error::Io {
                action: "open",
                path: "standard input".to_owned(),
                source: io::Error::other("too many open files"),
            })
        };
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run(
            ["vegapunk", "init", "--interactive"],
            Ok(dir.path().to_path_buf()),
            &mut streams,
            &mut out,
            &mut err,
        );
        assert_eq!(status, Status::Runtime);
        assert_eq!(
            String::from_utf8(err).unwrap(),
            "error: could not open standard input: too many open files\n"
        );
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
            Ok(PathBuf::from(".")),
            &mut no_streams,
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
        let status = run(
            ["vegapunk", "--version"],
            Ok(PathBuf::from(".")),
            &mut no_streams,
            &mut FailsOnFlush,
            &mut err,
        );
        assert_eq!(status, Status::Runtime);
        assert!(!err.is_empty());
    }

    #[test]
    fn prj_01_missing_current_directory_is_a_runtime_error() {
        let gone = || Err(io::Error::from(io::ErrorKind::NotFound));
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run(
            ["vegapunk", "project"],
            gone(),
            &mut no_streams,
            &mut out,
            &mut err,
        );
        assert_eq!(status, Status::Runtime);
        assert!(out.is_empty());
        assert!(
            String::from_utf8(err)
                .unwrap()
                .starts_with("error: could not read the current directory:")
        );
        let (mut out, mut err) = (Vec::new(), Vec::new());
        let status = run(
            ["vegapunk", "--help"],
            gone(),
            &mut no_streams,
            &mut out,
            &mut err,
        );
        assert_eq!(status, Status::Success);
        assert!(!out.is_empty());
    }

    #[test]
    fn rob_02_closed_pipe_ends_quietly_with_success() {
        let mut err = Vec::new();
        let status = run(
            ["vegapunk", "--help"],
            Ok(PathBuf::from(".")),
            &mut no_streams,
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
            Ok(PathBuf::from(".")),
            &mut no_streams,
            &mut out,
            &mut Failing(io::ErrorKind::BrokenPipe),
        );
        assert_eq!(status, Status::Usage);
    }
}
