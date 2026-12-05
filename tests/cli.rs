//! Black-box tests of the `vegapunk` binary.
//!
//! Every test name starts with the ID of the Spec 000 requirement it verifies,
//! for example `cli_01_...` verifies 000-CLI-01. Every invocation starts from an
//! empty environment (000-ROB-04); see `vegapunk()` for the one variable kept
//! under coverage tools, and the color test for the variables it adds.

// These tests start the binary under test and prepare its working directory.
// The bans on starting processes and on file access (clippy.toml) apply to
// Vegapunk itself, not to its tests.
#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use std::ffi::OsString;
use std::process::{Command, Output};

use proptest::prelude::*;

const ESC: u8 = 0x1b;

/// The binary under test, with an empty environment.
///
/// The only exception is `LLVM_PROFILE_FILE`, which coverage tools such as
/// `cargo llvm-cov` set. Without it, an instrumented binary writes its profile
/// into the working directory, which the tests rightly report as a side effect.
/// It is never set in an ordinary test run.
fn vegapunk() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_vegapunk"));
    command.env_clear();
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

fn run<I, S>(args: I) -> Output
where
    I: IntoIterator<Item = S>,
    S: Into<OsString>,
{
    vegapunk()
        .args(args.into_iter().map(Into::into))
        .output()
        .expect("the binary should start")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// True if the output contains a control character other than newline and tab:
/// C0 controls such as ESC, or C1 controls such as CSI (U+009B).
fn has_control(bytes: &[u8]) -> bool {
    text(bytes)
        .chars()
        .any(|c| c.is_control() && c != '\n' && c != '\t')
}

fn assert_usage_error(output: &Output) {
    assert_eq!(
        output.status.code(),
        Some(2),
        "stderr: {}",
        text(&output.stderr)
    );
    assert!(output.stdout.is_empty(), "stdout: {}", text(&output.stdout));
    assert!(
        text(&output.stderr).contains("--help"),
        "stderr: {}",
        text(&output.stderr)
    );
}

#[test]
fn cli_01_long_help_prints_usage_to_stdout_and_exits_0() {
    let output = run(["--help"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(text(&output.stdout).contains("Usage: vegapunk"));
    assert!(output.stderr.is_empty());
}

#[test]
fn cli_01_short_help_prints_usage_to_stdout_and_exits_0() {
    let output = run(["-h"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(text(&output.stdout).contains("Usage: vegapunk"));
    assert!(output.stderr.is_empty());
}

#[test]
fn cli_01_help_describes_the_product() {
    let output = run(["--help"]);
    assert!(
        text(&output.stdout).contains("Engineering control plane for agentic software development")
    );
}

#[test]
fn cli_01_help_ignores_arguments_after_it() {
    // Documented precedence: `--help` and `--version` act as soon as they are
    // parsed; later arguments are not examined (docs/cli.md).
    let output = run(["--help", "deploy", "--frobnicate"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(text(&output.stdout).contains("Usage: vegapunk"));
    assert!(output.stderr.is_empty());
}

#[test]
fn cli_01_short_option_group_is_read_letter_by_letter() {
    // Documented rule (docs/cli.md): `-hx` is read as `-h -x`, so help takes
    // effect at `h` and the rest of the group is ignored.
    for group in ["-hx", "-h=1", "-hV"] {
        let output = run([group]);
        assert_eq!(output.status.code(), Some(0), "{group}");
        assert!(text(&output.stdout).contains("Usage: vegapunk"), "{group}");
        assert!(output.stderr.is_empty(), "{group}");
    }
}

#[cfg(unix)]
#[test]
fn cli_01_usage_names_vegapunk_whatever_the_program_name() {
    use std::os::unix::process::CommandExt;
    let output = vegapunk()
        .arg0("renamed-binary")
        .arg("--help")
        .output()
        .expect("the binary should start");
    assert!(text(&output.stdout).contains("Usage: vegapunk"));
    assert!(!text(&output.stdout).contains("renamed-binary"));
}

#[test]
fn cli_02_long_version_prints_name_and_cargo_version() {
    let output = run(["--version"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        format!("vegapunk {}\n", env!("CARGO_PKG_VERSION"))
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn cli_02_short_version_prints_name_and_cargo_version() {
    let output = run(["-V"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        text(&output.stdout),
        format!("vegapunk {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn cli_02_version_ignores_arguments_after_it() {
    for args in [vec!["--version", "deploy", "--frobnicate"], vec!["-Vx"]] {
        let output = run(args.clone());
        assert_eq!(output.status.code(), Some(0), "{args:?}");
        assert_eq!(
            text(&output.stdout),
            format!("vegapunk {}\n", env!("CARGO_PKG_VERSION")),
            "{args:?}"
        );
        assert!(output.stderr.is_empty(), "{args:?}");
    }
}

#[test]
fn cli_03_no_arguments_prints_usage_to_stderr_and_exits_2() {
    let output = run(Vec::<OsString>::new());
    assert_usage_error(&output);
    assert!(text(&output.stderr).contains("Usage: vegapunk"));
}

#[test]
fn cli_04_unknown_flag_is_named_and_exits_2() {
    let output = run(["--frobnicate"]);
    assert_usage_error(&output);
    assert!(text(&output.stderr).contains("--frobnicate"));
}

#[test]
fn cli_04_unknown_command_is_named_and_exits_2() {
    let output = run(["deploy"]);
    assert_usage_error(&output);
    assert!(text(&output.stderr).contains("deploy"));
}

#[test]
fn cli_04_usage_error_has_the_documented_layout() {
    let output = run(["--frobnicate"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        text(&output.stderr),
        "error: unexpected argument '--frobnicate' found\n\
         \n\
         Usage: vegapunk [COMMAND]\n\
         \n\
         For more information, try '--help'.\n"
    );
}

#[test]
fn cli_04_misspelled_flag_suggests_the_correct_one() {
    let output = run(["--versoin"]);
    assert_usage_error(&output);
    assert!(text(&output.stderr).contains("'--version'"));
}

#[test]
fn cli_04_invalid_argument_before_help_is_a_usage_error() {
    let output = run(["deploy", "--help"]);
    assert_usage_error(&output);
    assert!(text(&output.stderr).contains("deploy"));
}

#[test]
fn cli_04_invalid_argument_before_version_is_a_usage_error() {
    let output = run(["deploy", "--version"]);
    assert_usage_error(&output);
    assert!(text(&output.stderr).contains("deploy"));
}

#[test]
fn cli_04_invalid_letter_before_help_in_a_group_is_a_usage_error() {
    let output = run(["-xh"]);
    assert_usage_error(&output);
    assert!(text(&output.stderr).contains("'-x'"));
}

#[test]
fn cli_04_double_dash_alone_behaves_like_no_arguments() {
    let dash = run(["--"]);
    assert_usage_error(&dash);
    assert_eq!(
        text(&dash.stderr),
        text(&run(Vec::<OsString>::new()).stderr)
    );
}

#[test]
fn cli_06_output_contains_no_ansi_escapes_even_when_color_is_forced() {
    for args in [
        vec!["--help"],
        vec!["--version"],
        vec![],
        vec!["--frobnicate"],
    ] {
        let output = vegapunk()
            .args(&args)
            .env("CLICOLOR_FORCE", "1")
            .env("TERM", "xterm-256color")
            .output()
            .expect("the binary should start");
        assert!(
            !output.stdout.contains(&ESC),
            "stdout of {args:?} has ANSI escapes"
        );
        assert!(
            !output.stderr.contains(&ESC),
            "stderr of {args:?} has ANSI escapes"
        );
    }
}

#[test]
fn cli_06_control_characters_in_arguments_are_escaped_in_errors() {
    // ESC and BEL are C0 controls; U+009B (CSI) is a C1 control that some
    // terminals also accept as the start of an escape sequence.
    let output = run(["a\u{1b}[31mred\u{7}\u{9b}"]);
    assert_usage_error(&output);
    assert!(
        !has_control(&output.stderr),
        "stderr: {:?}",
        text(&output.stderr)
    );
    assert!(
        text(&output.stderr).contains("a\\u{1b}[31mred\\u{7}\\u{9b}"),
        "stderr: {}",
        text(&output.stderr)
    );
}

#[test]
fn rep_03_bidirectional_characters_in_arguments_are_escaped() {
    let output = run(["a\u{202e}b"]);
    assert_usage_error(&output);
    let stderr = text(&output.stderr);
    assert!(!stderr.contains('\u{202e}'), "stderr: {stderr:?}");
    assert!(stderr.contains("a\\u{202e}b"), "stderr: {stderr}");
}

#[test]
fn s001_cli_05_tabs_are_escaped() {
    // Replaces Spec 000's test that tabs were kept: 001-CLI-05 escapes every
    // control character, which still satisfies 000-CLI-06.
    let output = run(["a\tb"]);
    assert_usage_error(&output);
    assert!(
        text(&output.stderr).contains("'a\\tb'"),
        "stderr: {:?}",
        text(&output.stderr)
    );
    assert!(!text(&output.stderr).contains('\t'));
}

#[test]
fn s001_cli_05_newline_cannot_forge_a_line() {
    let output = run(["--help=\nerror: forged"]);
    assert_usage_error(&output);
    let stderr = text(&output.stderr);
    assert!(
        !stderr.lines().any(|line| line.starts_with("error: forged")),
        "stderr: {stderr}"
    );
    assert!(stderr.contains("\\nerror: forged"), "stderr: {stderr}");
}

#[test]
fn s001_cli_05_newline_in_layout_is_escaped() {
    let output = run(["init", "--layout", "x\ny"]);
    assert_usage_error(&output);
    let stderr = text(&output.stderr);
    assert!(
        !stderr.lines().any(|line| line.starts_with('y')),
        "stderr: {stderr}"
    );
    assert!(stderr.contains("x\\ny"), "stderr: {stderr}");
}

#[test]
fn s001_cli_05_backslash_name_keeps_the_original_outcome() {
    // A backslash is valid in --name, so escaping must not decide the outcome.
    let output = run(["init", "--name", "a\\nb", "--bogus\u{7}"]);
    assert_usage_error(&output);
    let stderr = text(&output.stderr);
    assert!(stderr.contains("--bogus\\u{7}"), "stderr: {stderr}");
    assert!(!has_control(&output.stderr), "stderr: {stderr:?}");
}

#[test]
fn s001_cli_05_invalid_utf8_with_control_characters_is_escaped() {
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStringExt;
        let output = run([OsString::from_vec(b"\xff\nerror: forged".to_vec())]);
        assert_usage_error(&output);
        let stderr = text(&output.stderr);
        assert!(
            !stderr.lines().any(|line| line.starts_with("error: forged")),
            "stderr: {stderr}"
        );
    }
}

#[test]
fn s001_cli_01_no_help_command() {
    assert_usage_error(&run(["help"]));
    assert_usage_error(&run(["help", "init"]));
}

#[test]
fn s001_cli_01_version_only_at_top_level() {
    assert_usage_error(&run(["init", "--version"]));
    assert_eq!(run(["--version"]).status.code(), Some(0));
}

#[test]
fn s001_cli_01_help_after_invalid_name() {
    let output = run(["init", "--name", " x", "--help"]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(text(&output.stdout).contains("Usage: vegapunk init"));
}

#[cfg(target_os = "linux")]
#[test]
fn cli_07_failed_write_to_stdout_is_reported_and_exits_3() {
    let full = std::fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .expect("/dev/full should exist on Linux");
    let output = vegapunk()
        .arg("--help")
        .stdout(full)
        .output()
        .expect("the binary should start");
    assert_eq!(output.status.code(), Some(3));
    assert!(
        text(&output.stderr).contains("could not write"),
        "stderr: {}",
        text(&output.stderr)
    );
}

#[test]
fn rob_01_empty_string_argument_is_a_usage_error() {
    assert_usage_error(&run([""]));
}

#[test]
fn rob_01_very_long_argument_is_a_usage_error() {
    assert_usage_error(&run(["x".repeat(100_000)]));
}

#[cfg(unix)]
#[test]
fn rob_01_invalid_utf8_argument_is_a_usage_error() {
    use std::os::unix::ffi::OsStringExt;
    let output = run([OsString::from_vec(vec![b'-', b'-', 0xff, 0xfe])]);
    assert_usage_error(&output);
}

#[cfg(unix)]
#[test]
fn rob_03_works_in_a_read_only_working_directory() {
    use std::os::unix::fs::PermissionsExt;
    let workdir = tempfile::tempdir().expect("a temporary directory");
    let read_only = std::fs::Permissions::from_mode(0o555);
    std::fs::set_permissions(workdir.path(), read_only).expect("chmod");
    let help = vegapunk()
        .arg("--help")
        .current_dir(workdir.path())
        .output();
    let invalid = vegapunk()
        .arg("deploy")
        .current_dir(workdir.path())
        .output();
    std::fs::set_permissions(workdir.path(), std::fs::Permissions::from_mode(0o755))
        .expect("chmod back, so the directory can be removed");
    assert_eq!(
        help.expect("the binary should start").status.code(),
        Some(0)
    );
    assert_usage_error(&invalid.expect("the binary should start"));
}

#[test]
fn rob_02_closed_stdout_pipe_exits_0_without_messages() {
    // The reading end is closed before the binary starts, so its write always
    // fails with a broken pipe.
    let (reader, writer) = std::io::pipe().expect("a pipe");
    drop(reader);
    let output = vegapunk()
        .arg("--help")
        .stdout(writer)
        .output()
        .expect("the binary should start");
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty(), "stderr: {}", text(&output.stderr));
}

#[test]
fn rob_04_version_works_with_an_empty_environment() {
    // `vegapunk()` already clears the environment; this test names the requirement.
    let output = run(["--version"]);
    assert_eq!(output.status.code(), Some(0));
}

/// Arguments that are interesting to a command-line parser, plus arbitrary bytes.
fn argument() -> impl Strategy<Value = OsString> {
    let known = prop::sample::select(vec![
        "",
        "-",
        "--",
        "-h",
        "--help",
        "-V",
        "--version",
        "-hV",
        "--help=1",
        "-x",
        "help",
        "\u{1b}[31m",
        "--\u{1b}]0;title\u{7}",
        "\u{9b}31m",
        "a\u{85}b",
    ])
    .prop_map(OsString::from);
    prop_oneof![known, arbitrary_bytes()]
}

/// Arbitrary non-NUL bytes. NUL cannot appear in a process argument.
#[cfg(unix)]
fn arbitrary_bytes() -> impl Strategy<Value = OsString> {
    use std::os::unix::ffi::OsStringExt;
    prop::collection::vec(1u8..=255, 0..64).prop_map(OsString::from_vec)
}

#[cfg(not(unix))]
fn arbitrary_bytes() -> impl Strategy<Value = OsString> {
    prop::collection::vec(prop::char::range('\u{1}', '\u{10FFFF}'), 0..64)
        .prop_map(|chars| OsString::from(chars.into_iter().collect::<String>()))
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    /// 000-ROB-01, 000-ROB-03, 000-CLI-05, 000-CLI-06: any argument vector ends
    /// with a contract exit code and output on the right stream, never a panic
    /// (which would exit with 101) or a control character other than newline
    /// and tab, and leaves the working directory unchanged.
    #[test]
    fn rob_01_rob_03_cli_05_arbitrary_arguments(args in prop::collection::vec(argument(), 0..6)) {
        // Commands have side effects or need a manifest; Spec 001's tests cover them.
        prop_assume!(
            !args
                .iter()
                .any(|arg| arg == "init" || arg == "project" || arg == "doctor")
        );
        let workdir = tempfile::tempdir().expect("a temporary directory");
        let output = vegapunk()
            .args(&args)
            .current_dir(workdir.path())
            .output()
            .expect("the binary should start");

        let code = output.status.code();
        match code {
            Some(0) => {
                prop_assert!(!output.stdout.is_empty(), "success without output for {:?}", args);
                prop_assert!(output.stderr.is_empty(), "success with diagnostics for {:?}", args);
            }
            Some(2) => {
                prop_assert!(output.stdout.is_empty(), "usage error with output for {:?}", args);
                prop_assert!(!output.stderr.is_empty(), "silent usage error for {:?}", args);
            }
            _ => prop_assert!(false, "exit code {:?} for {:?}", code, args),
        }
        prop_assert!(!has_control(&output.stdout), "control character on stdout for {:?}", args);
        prop_assert!(!has_control(&output.stderr), "control character on stderr for {:?}", args);
        let entries = std::fs::read_dir(workdir.path()).expect("readable").count();
        prop_assert_eq!(entries, 0, "files created for {:?}", args);
    }
}
