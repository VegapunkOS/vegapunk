//! Black-box tests of `vegapunk init` and `vegapunk project` (Spec 001).
//!
//! Every test name starts with the ID of the Spec 001 requirement it verifies,
//! for example `prj_04_...` verifies 001-PRJ-04; `s001_cli_...` verifies
//! 001-CLI-.. requirements. Fixtures are built in temporary directories, never
//! committed (plan D-12). Every invocation starts from an empty environment.

// These tests build directory trees and start the binary under test; the bans
// on file access and processes (clippy.toml) apply to Vegapunk itself.
#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use proptest::prelude::*;

/// The binary under test, run in `dir` with an empty environment. Only
/// `LLVM_PROFILE_FILE` is kept, for coverage tools (see `tests/cli.rs`).
fn vegapunk_in(dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_vegapunk"));
    command.env_clear().current_dir(dir);
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

fn run_in(dir: &Path, args: &[&str]) -> Output {
    vegapunk_in(dir)
        .args(args)
        .output()
        .expect("the binary should start")
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// Creates each file with its contents, and the directories it needs.
fn tree(root: &Path, files: &[(&str, &str)]) {
    for (path, contents) in files {
        let path = root.join(path);
        fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
        fs::write(path, contents).expect("a file");
    }
}

/// Every path below `root` with its contents (empty for directories), sorted.
fn snapshot(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut entries = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).expect("readable") {
            let path = entry.expect("an entry").path();
            let metadata = fs::symlink_metadata(&path).expect("metadata");
            let relative = path.strip_prefix(root).expect("below root").to_path_buf();
            if metadata.is_dir() {
                pending.push(path);
                entries.push((relative, Vec::new()));
            } else if metadata.is_file() {
                entries.push((relative, fs::read(&path).unwrap_or_default()));
            } else {
                entries.push((relative, b"(special)".to_vec()));
            }
        }
    }
    entries.sort();
    entries
}

const MANIFEST: &str = "schema = 0\n\n[project]\nname = \"acme\"\n";

fn project_dir(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a temporary directory");
    tree(dir.path(), &[(".vegapunk/project.toml", MANIFEST)]);
    tree(dir.path(), files);
    dir
}

fn assert_runtime_error(output: &Output) {
    assert_eq!(
        output.status.code(),
        Some(3),
        "stdout: {}\nstderr: {}",
        text(&output.stdout),
        text(&output.stderr)
    );
    assert!(output.stdout.is_empty(), "stdout: {}", text(&output.stdout));
    assert!(
        text(&output.stderr).starts_with("error: "),
        "stderr: {}",
        text(&output.stderr)
    );
}

/// Runs the command and kills it if it has not ended within `limit`.
fn run_with_timeout(mut command: Command, limit: Duration) -> Output {
    let mut child = command
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the binary should start");
    let start = Instant::now();
    let timed_out = loop {
        if child.try_wait().expect("waitable").is_some() {
            break false;
        }
        if start.elapsed() > limit {
            child.kill().expect("killable");
            break true;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    assert!(!timed_out, "the command did not end within {limit:?}");
    child.wait_with_output().expect("output")
}

#[test]
fn prj_01_reports_and_changes_nothing() {
    let dir = project_dir(&[("Cargo.toml", "[package]\n"), ("src/main.rs", "")]);
    let before = snapshot(dir.path());
    let output = run_in(dir.path(), &["project"]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(output.stderr.is_empty());
    assert_eq!(
        text(&output.stdout),
        "Project:   acme\n\
         Manifest:  .vegapunk/project.toml (schema 0)\n\
         Layout:    single, detected from Cargo.toml\n\
         \n\
         Components:\n\
         \x20 .   Rust   Cargo.toml\n\
         \n\
         Detection: complete\n"
    );
    assert_eq!(snapshot(dir.path()), before);
}

#[test]
fn prj_02_decision_in_the_manifest_wins() {
    let dir = project_dir(&[("a/Cargo.toml", ""), ("b/Cargo.toml", "")]);
    fs::write(
        dir.path().join(".vegapunk/project.toml"),
        format!("{MANIFEST}layout = \"monorepo\"\n"),
    )
    .unwrap();
    let output = run_in(dir.path(), &["project"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(
        text(&output.stdout)
            .contains("\nLayout:    monorepo, recorded in .vegapunk/project.toml\n")
    );
}

#[test]
fn prj_03_json_is_one_object() {
    let dir = project_dir(&[("package.json", "{}")]);
    let output = run_in(dir.path(), &["project", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
    assert_eq!(value.pointer("/project/name"), Some(&"acme".into()));
    assert_eq!(value.pointer("/layout/value"), Some(&"single".into()));
}

#[test]
fn prj_04_no_manifest_suggests_init() {
    let dir = tempfile::tempdir().unwrap();
    let output = run_in(dir.path(), &["project"]);
    assert_runtime_error(&output);
    assert!(text(&output.stderr).contains("vegapunk init"));
    assert!(snapshot(dir.path()).is_empty());
}

#[test]
fn prj_05_invalid_manifests() {
    let cases: &[(&str, &[u8], &str)] = &[
        ("invalid TOML", b"schema = 0\n[project\n", "project.toml:2:"),
        (
            "unknown key",
            b"schema = 0\n[project]\nname = \"a\"\nSECRET-KEY = 1\n",
            "SECRET-KEY",
        ),
        (
            "schema 1",
            b"schema = 1\n[project]\nname = \"a\"\n",
            "schema 1 is not supported",
        ),
        (
            "bad name",
            b"schema = 0\n[project]\nname = \" a\"\n",
            "project.name",
        ),
    ];
    for (case, contents, expected) in cases {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        fs::write(dir.path().join(".vegapunk/project.toml"), contents).unwrap();
        let output = run_in(dir.path(), &["project"]);
        assert_runtime_error(&output);
        let stderr = text(&output.stderr);
        assert!(stderr.contains(expected), "{case}: {stderr}");
        assert!(
            stderr.contains(".vegapunk/project.toml"),
            "{case}: {stderr}"
        );
        assert!(
            !stderr.contains("= 1\n") && !stderr.contains("[project\n"),
            "{case}: {stderr}"
        );
    }

    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join(".vegapunk")).unwrap();
    fs::write(
        dir.path().join(".vegapunk/project.toml"),
        vec![b'#'; 64 * 1024 + 1],
    )
    .unwrap();
    let output = run_in(dir.path(), &["project"]);
    assert_runtime_error(&output);
    assert!(text(&output.stderr).contains("larger than 64 KiB"));
}

#[test]
fn prj_05_wrong_file_types_are_refused_without_waiting() {
    let outside = tempfile::tempdir().unwrap();
    tree(outside.path(), &[("project.toml", MANIFEST)]);

    let link = tempfile::tempdir().unwrap();
    fs::create_dir(link.path().join(".vegapunk")).unwrap();
    symlink(
        outside.path().join("project.toml"),
        link.path().join(".vegapunk/project.toml"),
    )
    .unwrap();

    let directory = tempfile::tempdir().unwrap();
    fs::create_dir_all(directory.path().join(".vegapunk/project.toml")).unwrap();

    let fifo = tempfile::tempdir().unwrap();
    fs::create_dir(fifo.path().join(".vegapunk")).unwrap();
    let made = Command::new("mkfifo")
        .arg(fifo.path().join(".vegapunk/project.toml"))
        .status()
        .unwrap();
    assert!(made.success());

    let file = tempfile::tempdir().unwrap();
    fs::write(file.path().join(".vegapunk"), MANIFEST).unwrap();

    for (dir, expected) in [
        (
            &link,
            ".vegapunk/project.toml is a symbolic link, not a regular file",
        ),
        (
            &directory,
            ".vegapunk/project.toml is a directory, not a regular file",
        ),
        (
            &fifo,
            ".vegapunk/project.toml is a FIFO, not a regular file",
        ),
        (&file, ".vegapunk is a regular file, not a directory"),
    ] {
        let mut command = vegapunk_in(dir.path());
        command.arg("project");
        let output = run_with_timeout(command, Duration::from_secs(10));
        assert_runtime_error(&output);
        assert!(
            text(&output.stderr).contains(expected),
            "{}",
            text(&output.stderr)
        );
    }
}

#[test]
fn s001_cli_01_help_lists_the_project_command() {
    let dir = tempfile::tempdir().unwrap();
    let help = run_in(dir.path(), &["--help"]);
    assert_eq!(help.status.code(), Some(0));
    assert!(
        text(&help.stdout).contains("\n  project "),
        "{}",
        text(&help.stdout)
    );
    let command_help = run_in(dir.path(), &["project", "--help"]);
    assert_eq!(command_help.status.code(), Some(0));
    assert!(text(&command_help.stdout).contains("--json"));
}

#[test]
fn s001_cli_03_json_changes_stdout_only() {
    let dir = tempfile::tempdir().unwrap();
    let plain = run_in(dir.path(), &["project"]);
    let json = run_in(dir.path(), &["project", "--json"]);
    assert_runtime_error(&json);
    assert_eq!(json.stderr, plain.stderr);
}

#[test]
fn fs_01_det_01_hostile_trees() {
    let outside = tempfile::tempdir().unwrap();
    tree(outside.path(), &[("go.mod", "")]);
    let dir = project_dir(&[
        ("Cargo.toml", ""),
        ("a\u{1b}b/package.json", "{}"),
        ("secret/pom.xml", ""),
    ]);
    symlink(outside.path(), dir.path().join("linked")).unwrap();
    symlink(dir.path(), dir.path().join("loop")).unwrap();
    let secret = dir.path().join("secret");
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();
    let readable = fs::read_dir(&secret).is_ok();
    let plain = run_in(dir.path(), &["project"]);
    let json = run_in(dir.path(), &["project", "--json"]);
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o755)).unwrap();

    assert_eq!(plain.status.code(), Some(0), "{}", text(&plain.stderr));
    let stdout = text(&plain.stdout);
    assert!(!stdout.contains("Go"), "a link was followed: {stdout}");
    assert!(stdout.contains("a\\u{1b}b"), "{stdout}");
    assert!(!stdout.contains('\u{1b}'), "{stdout:?}");
    let json = text(&json.stdout);
    assert!(json.contains("a\\u001bb"), "{json}");
    if readable {
        eprintln!("skipped the unreadable-directory part: permissions do not stop this user");
    } else {
        assert!(stdout.contains("\n  could not list: secret\n"), "{stdout}");
        assert!(stdout.contains("\nDetection: incomplete\n"), "{stdout}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn fs_02_non_utf8_names_are_shown_lossily_in_byte_order() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let dir = project_dir(&[]);
    for name in [b"x\xff".as_slice(), b"x\xfe".as_slice()] {
        let component = dir.path().join(OsStr::from_bytes(name));
        fs::create_dir(&component).unwrap();
        fs::write(component.join("Cargo.toml"), "").unwrap();
    }
    let output = run_in(dir.path(), &["project", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("valid JSON");
    assert_eq!(
        value.pointer("/components/0/path"),
        Some(&"x\u{fffd}".into())
    );
    assert_eq!(
        value.pointer("/components/1/path"),
        Some(&"x\u{fffd}".into())
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    /// 001-FS-03: no manifest content causes a panic; the result is a report
    /// or a runtime error.
    #[test]
    fn fs_03_arbitrary_manifest_bytes(bytes in prop::collection::vec(any::<u8>(), 0..512)) {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        fs::write(dir.path().join(".vegapunk/project.toml"), &bytes).unwrap();
        let output = run_in(dir.path(), &["project"]);
        let code = output.status.code();
        prop_assert!(code == Some(0) || code == Some(3), "exit code {:?}", code);
    }
}
