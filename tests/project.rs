//! Black-box tests of `vegapunk init`, `vegapunk project`, and `vegapunk
//! config` (Specs 001 and 002).
//!
//! Every test name starts with the ID of the requirement it verifies, for
//! example `prj_04_...` verifies 001-PRJ-04; `s001_cli_...` verifies
//! 001-CLI-.. requirements; `cmd_05_...` verifies 002-CMD-05, and
//! `s002_ini_...` verifies 002-INI-.. requirements. Fixtures are built in temporary directories, never
//! committed (plan D-12). Every invocation starts from an empty environment.

// These tests build directory trees and start the binary under test; the bans
// on file access and processes (clippy.toml) apply to Vegapunk itself.
#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt;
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
         Repository: nothing found\n\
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
fn s001_cli_01_help_lists_both_commands() {
    let dir = tempfile::tempdir().unwrap();
    let help = run_in(dir.path(), &["--help"]);
    assert_eq!(help.status.code(), Some(0));
    let stdout = text(&help.stdout);
    assert!(stdout.contains("\n  init "), "{stdout}");
    assert!(stdout.contains("\n  project "), "{stdout}");
    let project_help = run_in(dir.path(), &["project", "--help"]);
    assert_eq!(project_help.status.code(), Some(0));
    assert!(text(&project_help.stdout).contains("--json"));
    let init_help = run_in(dir.path(), &["init", "--help"]);
    assert_eq!(init_help.status.code(), Some(0));
    let stdout = text(&init_help.stdout);
    for option in [
        "--name <NAME>",
        "--layout <LAYOUT>",
        "--exclude <PATH>",
        "--json",
        "single",
        "monorepo",
    ] {
        assert!(stdout.contains(option), "{option}: {stdout}");
    }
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
        assert!(stdout.contains("\n  could not read: secret\n"), "{stdout}");
        assert!(stdout.contains("\nDetection: incomplete\n"), "{stdout}");
    }
}

#[cfg(target_os = "linux")]
#[test]
fn fs_02_non_utf8_names_are_shown_lossily_in_byte_order() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let dir = project_dir(&[]);
    // Both names show as "x\u{fffd}"; byte order puts 0xfe, with Go, first.
    for (name, marker) in [
        (b"x\xff".as_slice(), "Cargo.toml"),
        (b"x\xfe".as_slice(), "go.mod"),
    ] {
        let component = dir.path().join(OsStr::from_bytes(name));
        fs::create_dir(&component).unwrap();
        fs::write(component.join(marker), "").unwrap();
    }
    let output = run_in(dir.path(), &["project", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("valid JSON");
    assert_eq!(
        value.pointer("/components/0/path"),
        Some(&"x\u{fffd}".into())
    );
    assert_eq!(
        value.pointer("/components/0/technologies/0/name"),
        Some(&"Go".into())
    );
    assert_eq!(
        value.pointer("/components/1/technologies/0/name"),
        Some(&"Rust".into())
    );
}

#[cfg(target_os = "linux")]
#[test]
fn ini_02_non_utf8_directory_name_needs_name() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;
    let parent = tempfile::tempdir().unwrap();
    let dir = parent.path().join(OsStr::from_bytes(b"a\xffb"));
    fs::create_dir(&dir).unwrap();
    let output = run_in(&dir, &["init"]);
    assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
    assert!(
        text(&output.stderr).contains("it is not valid UTF-8"),
        "{}",
        text(&output.stderr)
    );
    assert!(!dir.join(".vegapunk").exists());
}

/// A directory named `name` inside a temporary directory, so that the
/// default project name is predictable.
fn named_dir(name: &str) -> (tempfile::TempDir, PathBuf) {
    let parent = tempfile::tempdir().expect("a temporary directory");
    let dir = parent.path().join(name);
    fs::create_dir(&dir).expect("a directory");
    (parent, dir)
}

fn manifest_of(dir: &Path) -> String {
    fs::read_to_string(dir.join(".vegapunk/project.toml")).expect("a manifest")
}

fn rendered(name: &str, layout: Option<vegapunk::manifest::Layout>) -> String {
    vegapunk::manifest::render(&vegapunk::manifest::Manifest {
        name: name.to_owned(),
        layout,
        exclude: Vec::new(),
    })
}

fn assert_success(output: &Output) {
    assert_eq!(
        output.status.code(),
        Some(0),
        "stdout: {}\nstderr: {}",
        text(&output.stdout),
        text(&output.stderr)
    );
    assert!(output.stderr.is_empty(), "stderr: {}", text(&output.stderr));
}

fn assert_usage_error_without_changes(output: &Output, dir: &Path, before: &[(PathBuf, Vec<u8>)]) {
    assert_eq!(
        output.status.code(),
        Some(2),
        "stderr: {}",
        text(&output.stderr)
    );
    assert!(output.stdout.is_empty(), "stdout: {}", text(&output.stdout));
    assert_eq!(snapshot(dir), before);
}

#[test]
fn ini_01_empty_directory() {
    let (_parent, dir) = named_dir("acme");
    let output = run_in(&dir, &["init"]);
    assert_success(&output);
    assert_eq!(manifest_of(&dir), rendered("acme", None));
    let stdout = text(&output.stdout);
    assert!(
        stdout.starts_with("Created .vegapunk/project.toml\n\nProject:   acme\n"),
        "{stdout}"
    );
    assert!(
        stdout.contains("\nLayout:    undecided: no projects found yet, nothing to decide\n"),
        "{stdout}"
    );
    assert!(stdout.contains("\nComponents: none detected\n"), "{stdout}");

    let (_parent, dir) = named_dir("acme");
    tree(&dir, &[("Dockerfile", "FROM scratch\n")]);
    let output = run_in(&dir, &["init"]);
    assert_success(&output);
    assert_eq!(manifest_of(&dir), rendered("acme", None));
    assert!(
        text(&output.stdout).contains("\n  .   Containers   Dockerfile\n"),
        "{}",
        text(&output.stdout)
    );
}

#[test]
fn ini_02_invalid_directory_name_needs_name() {
    let (_parent, dir) = named_dir(" lead");
    let before = snapshot(&dir);
    let output = run_in(&dir, &["init"]);
    assert_usage_error_without_changes(&output, &dir, &before);
    let stderr = text(&output.stderr);
    assert!(
        stderr.starts_with(
            "error: cannot use ' lead' as the project name: it starts or ends with whitespace\n"
        ),
        "{stderr}"
    );
    assert!(stderr.contains("--name"), "{stderr}");
    assert_success(&run_in(&dir, &["init", "--name", "lead"]));
    assert_eq!(manifest_of(&dir), rendered("lead", None));
}

#[test]
fn ini_02_special_characters_in_name_round_trip() {
    let dir = tempfile::tempdir().unwrap();
    let name = "Acme \"Platform\" #1 \\ 'x'";
    assert_success(&run_in(dir.path(), &["init", "--name", name]));
    let output = run_in(dir.path(), &["project", "--json"]);
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
    assert_eq!(value.pointer("/project/name"), Some(&name.into()));
}

#[test]
fn ini_03_single_rust_project() {
    let (_parent, dir) = named_dir("acme");
    tree(
        &dir,
        &[
            ("Cargo.toml", "[package]\nname = \"acme\"\n"),
            ("src/main.rs", ""),
        ],
    );
    let output = run_in(&dir, &["init"]);
    assert_success(&output);
    assert_eq!(manifest_of(&dir), rendered("acme", None));
    let stdout = text(&output.stdout);
    assert!(
        stdout.contains("\nLayout:    single, detected from Cargo.toml\n"),
        "{stdout}"
    );
    assert!(stdout.contains("\n  .   Rust   Cargo.toml\n"), "{stdout}");
}

const PNPM: &[(&str, &str)] = &[
    ("package.json", "{\"private\": true}"),
    ("pnpm-workspace.yaml", "packages:\n  - packages/*\n"),
    ("packages/a/package.json", "{}"),
    ("packages/b/package.json", "{}"),
];

#[test]
fn ini_03_pnpm_monorepo() {
    let (_parent, dir) = named_dir("acme");
    tree(&dir, PNPM);
    let output = run_in(&dir, &["init", "--json"]);
    assert_success(&output);
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
    assert_eq!(value.pointer("/layout/value"), Some(&"monorepo".into()));
    assert_eq!(value.pointer("/layout/source"), Some(&"detection".into()));
    assert_eq!(
        value.pointer("/layout/evidence"),
        Some(&serde_json::json!(["pnpm-workspace.yaml"]))
    );
    let paths: Vec<&str> = value
        .pointer("/components")
        .and_then(serde_json::Value::as_array)
        .expect("components")
        .iter()
        .filter_map(|component| {
            component
                .pointer("/path")
                .and_then(serde_json::Value::as_str)
        })
        .collect();
    assert_eq!(paths, [".", "packages/a", "packages/b"]);
    for index in 0..3 {
        assert_eq!(
            value.pointer(&format!("/components/{index}/technologies/0/name")),
            Some(&"Node.js".into())
        );
    }
    assert_eq!(manifest_of(&dir), rendered("acme", None));

    let (_parent, dir) = named_dir("acme");
    tree(&dir, PNPM.get(..2).expect("two files"));
    let before = snapshot(&dir);
    let output = run_in(&dir, &["init"]);
    assert_usage_error_without_changes(&output, &dir, &before);
    assert!(
        text(&output.stderr).contains("A workspace file is present (pnpm-workspace.yaml)"),
        "{}",
        text(&output.stderr)
    );
}

#[test]
fn ini_03_ambiguous_then_answered() {
    let (_parent, dir) = named_dir("acme");
    tree(
        &dir,
        &[("pyproject.toml", ""), ("frontend/package.json", "{}")],
    );
    let before = snapshot(&dir);
    let output = run_in(&dir, &["init"]);
    assert_usage_error_without_changes(&output, &dir, &before);
    assert_eq!(
        text(&output.stderr),
        "error: cannot tell whether this directory is one project or a monorepo\n\
         Projects were found in more than one directory, and no workspace file declares them:\n\
         \x20 .          Python    pyproject.toml\n\
         \x20 frontend   Node.js   frontend/package.json\n\
         Answer with one of:\n\
         \x20 vegapunk init --layout monorepo\n\
         \x20 vegapunk init --layout single\n\
         Or exclude directories that are not part of the project, such as test fixtures:\n\
         \x20 vegapunk init --exclude <directory>\n\
         Or answer one question at a time:\n\
         \x20 vegapunk init --interactive\n"
    );
    let output = run_in(&dir, &["init", "--layout", "monorepo"]);
    assert_success(&output);
    assert_eq!(
        manifest_of(&dir),
        rendered("acme", Some(vegapunk::manifest::Layout::Monorepo))
    );
    assert!(
        text(&output.stdout)
            .contains("\nLayout:    monorepo, recorded in .vegapunk/project.toml\n")
    );
}

#[test]
fn ini_03_suggestions_repeat_name_and_json() {
    let dir = tempfile::tempdir().unwrap();
    tree(dir.path(), &[("a/go.mod", ""), ("b/go.mod", "")]);
    let output = run_in(dir.path(), &["init", "--json", "--name=-x"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    assert!(
        text(&output.stderr).contains("\n  vegapunk init --layout single --name='-x' --json\n"),
        "{}",
        text(&output.stderr)
    );
    // The suggested command, as a shell would pass it.
    assert_success(&run_in(
        dir.path(),
        &["init", "--layout", "single", "--name=-x", "--json"],
    ));
    assert_eq!(
        manifest_of(dir.path()),
        rendered("-x", Some(vegapunk::manifest::Layout::Single))
    );
}

#[test]
fn ini_04_second_init_changes_nothing() {
    let (_parent, dir) = named_dir("acme");
    tree(&dir, &[("Cargo.toml", "")]);
    assert_success(&run_in(&dir, &["init"]));
    let before = snapshot(&dir);
    let output = run_in(&dir, &["init", "--layout", "monorepo"]);
    assert_runtime_error(&output);
    assert!(text(&output.stderr).contains(".vegapunk already exists"));
    assert_eq!(snapshot(&dir), before);
}

#[test]
fn ini_07_json_prints_only_json() {
    let (_parent, dir) = named_dir("acme");
    tree(&dir, &[("Cargo.toml", "")]);
    let output = run_in(&dir, &["init", "--json"]);
    assert_success(&output);
    assert!(!text(&output.stdout).contains("Created"));
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("only JSON");
    assert_eq!(value.pointer("/project/name"), Some(&"acme".into()));
}

#[test]
fn prj_01_project_matches_init_report() {
    let (_parent, dir) = named_dir("acme");
    tree(&dir, PNPM);
    let init = run_in(&dir, &["init"]);
    assert_success(&init);
    let before = snapshot(&dir);
    let project = run_in(&dir, &["project"]);
    assert_success(&project);
    assert_eq!(
        text(&init.stdout).strip_prefix("Created .vegapunk/project.toml\n\n"),
        Some(text(&project.stdout).as_str())
    );
    assert_eq!(snapshot(&dir), before);

    let (_parent, dir) = named_dir("acme");
    tree(&dir, PNPM);
    let init = run_in(&dir, &["init", "--json"]);
    let before = snapshot(&dir);
    let project = run_in(&dir, &["project", "--json"]);
    assert_success(&init);
    assert_success(&project);
    assert_eq!(text(&init.stdout), text(&project.stdout));
    assert_eq!(snapshot(&dir), before);
}

#[test]
fn man_06_det_06_creation_order() {
    let files: &[(&str, &str)] = &[
        ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
        ("crates/a/Cargo.toml", ""),
        ("crates/b/Cargo.toml", ""),
        ("web/package.json", "{}"),
        ("web/tsconfig.json", "{}"),
        ("infra/main.tf", ""),
        ("infra/vars.tf", ""),
    ];
    let reversed: Vec<(&str, &str)> = files.iter().rev().copied().collect();
    let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    tree(a.path(), files);
    tree(b.path(), &reversed);
    let run_all = |dir: &Path| {
        [
            run_in(dir, &["init", "--name", "acme"]),
            run_in(dir, &["project"]),
            run_in(dir, &["project", "--json"]),
        ]
    };
    let (first, second) = (run_all(a.path()), run_all(b.path()));
    for (one, other) in first.iter().zip(&second) {
        assert_success(one);
        assert_eq!(one.stdout, other.stdout);
    }
    assert_eq!(manifest_of(a.path()), manifest_of(b.path()));
}

#[test]
fn det_05_entry_limit() {
    let dir = tempfile::tempdir().unwrap();
    tree(dir.path(), &[("Cargo.toml", "")]);
    let many = dir.path().join("many");
    fs::create_dir(&many).unwrap();
    for number in 0..100_001 {
        fs::File::create(many.join(number.to_string())).unwrap();
    }
    let output = run_in(dir.path(), &["init"]);
    assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
    assert!(!dir.path().join(".vegapunk").exists());
    assert!(
        text(&output.stderr).contains("\n  stopped at 100,000 entries in: many\n"),
        "{}",
        text(&output.stderr)
    );

    let output = run_in(dir.path(), &["init", "--layout", "single"]);
    assert_success(&output);
    assert!(
        text(&output.stdout)
            .contains("\nDetection: incomplete\n  stopped at 100,000 entries in: many\n")
    );
    let output = run_in(dir.path(), &["project"]);
    assert_success(&output);
    assert!(text(&output.stdout).contains("\nDetection: incomplete\n"));
}

#[test]
fn ini_06_read_only_directory_fails_with_3_and_leaves_nothing() {
    let (_parent, dir) = named_dir("acme");
    tree(&dir, &[("Cargo.toml", "")]);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    let writable = fs::create_dir(dir.join("probe")).is_ok();
    let before = snapshot(&dir);
    let output = run_in(&dir, &["init"]);
    let after = snapshot(&dir);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    if writable {
        eprintln!("skipped: permissions do not stop this user (root?)");
        return;
    }
    assert_runtime_error(&output);
    assert!(
        text(&output.stderr).contains("could not create .vegapunk"),
        "{}",
        text(&output.stderr)
    );
    assert_eq!(after, before);
}

/// True if file permissions stop this user, as they do for anyone but root.
/// Checked before a test runs, so that a wrong success cannot pass for root.
fn permissions_apply() -> bool {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let probe = dir.path().join("probe");
    fs::create_dir(&probe).expect("a directory");
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o333)).expect("chmod");
    let blocked = fs::read_dir(&probe).is_err();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o755)).expect("chmod back");
    blocked
}

#[test]
fn ini_06_failure_after_creating_the_directory_leaves_nothing() {
    // With umask 0777, `.vegapunk` is created without permissions, so writing
    // the temporary file inside it fails after the directory exists.
    let (_parent, dir) = named_dir("acme");
    tree(&dir, &[("Cargo.toml", "")]);
    let before = snapshot(&dir);
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg("umask 0777 && exec \"$0\" init")
        .arg(env!("CARGO_BIN_EXE_vegapunk"))
        .env_clear()
        .current_dir(&dir);
    if std::env::var_os("LLVM_PROFILE_FILE").is_some() {
        // Under coverage tools, the umask would make the profile unreadable.
        command.env("LLVM_PROFILE_FILE", "/dev/null");
    }
    if !permissions_apply() {
        eprintln!("skipped: permissions do not stop this user (root?)");
        return;
    }
    let output = command.output().expect("the shell should start");
    assert_runtime_error(&output);
    let stderr = text(&output.stderr);
    assert!(
        stderr.contains("could not create .vegapunk/project.toml.tmp"),
        "{stderr}"
    );
    assert!(!stderr.contains("left behind"), "{stderr}");
    assert_eq!(snapshot(&dir), before);
}

#[test]
fn ini_06_failed_sync_leaves_nothing() {
    // With umask 0444, `.vegapunk` is created without read permission, so the
    // manifest is written and renamed, but the directory cannot be opened to
    // sync it (plan D-04, step 4).
    let (_parent, dir) = named_dir("acme");
    tree(&dir, &[("Cargo.toml", "")]);
    let before = snapshot(&dir);
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg("umask 0444 && exec \"$0\" init")
        .arg(env!("CARGO_BIN_EXE_vegapunk"))
        .env_clear()
        .current_dir(&dir);
    if std::env::var_os("LLVM_PROFILE_FILE").is_some() {
        // Under coverage tools, the umask would make the profile unreadable.
        command.env("LLVM_PROFILE_FILE", "/dev/null");
    }
    if !permissions_apply() {
        eprintln!("skipped: permissions do not stop this user (root?)");
        return;
    }
    let output = command.output().expect("the shell should start");
    assert_runtime_error(&output);
    let stderr = text(&output.stderr);
    assert!(stderr.contains("could not sync .vegapunk"), "{stderr}");
    assert!(!stderr.contains("left behind"), "{stderr}");
    assert_eq!(snapshot(&dir), before);
}

#[cfg(target_os = "linux")]
#[test]
fn ini_06_full_stdout_leaves_nothing_behind() {
    let (_parent, dir) = named_dir("acme");
    tree(&dir, &[("Cargo.toml", "")]);
    let full = fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .expect("/dev/full");
    let output = vegapunk_in(&dir)
        .arg("init")
        .stdout(full)
        .output()
        .expect("the binary should start");
    assert_eq!(output.status.code(), Some(3), "{}", text(&output.stderr));
    assert!(!dir.join(".vegapunk").exists());
}

/// Arguments, and the files to create before running them.
type Case<'a> = (&'a [&'a str], &'a [(&'a str, &'a str)]);

#[test]
fn s001_cli_02_exit_codes_follow_the_contract() {
    // Each failure maps to ADR-003's codes: usage errors exit 2, runtime
    // errors exit 3, and no command of this spec exits 1.
    let usage: &[Case] = &[
        (&["init", "--layout", "both"], &[]),
        (&["init", "--name", " x"], &[]),
        (
            &["init"],
            &[("pyproject.toml", ""), ("web/package.json", "{}")],
        ),
        (&["project", "--bogus"], &[]),
    ];
    for (args, files) in usage {
        let dir = tempfile::tempdir().unwrap();
        tree(dir.path(), files);
        let output = run_in(dir.path(), args);
        assert_eq!(
            output.status.code(),
            Some(2),
            "{args:?}: {}",
            text(&output.stderr)
        );
    }
    let manifest = (".vegapunk/project.toml", MANIFEST);
    let runtime: &[Case] = &[
        (&["init"], &[manifest]),
        (&["project"], &[]),
        (&["project"], &[(".vegapunk/project.toml", "schema = 1\n")]),
        (&["project"], &[(".vegapunk", "a file")]),
    ];
    for (args, files) in runtime {
        let dir = tempfile::tempdir().unwrap();
        tree(dir.path(), files);
        let output = run_in(dir.path(), args);
        assert_runtime_error(&output);
    }
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(
        run_in(dir.path(), &["init", "--name", "acme"])
            .status
            .code(),
        Some(0)
    );
    assert_eq!(run_in(dir.path(), &["project"]).status.code(), Some(0));
}

#[test]
fn det_07_detection_runs_nothing_and_writes_nothing() {
    // Markers that would leave a trace if Vegapunk ran them.
    let dir = tempfile::tempdir().unwrap();
    let trace = "#!/bin/sh\ntouch \"$(dirname \"$0\")/executed\"\n";
    tree(
        dir.path(),
        &[
            ("setup.py", trace),
            ("build.gradle", trace),
            ("CMakeLists.txt", trace),
            (
                "package.json",
                "{\"scripts\": {\"preinstall\": \"touch executed\"}}",
            ),
            ("tools/Makefile", "all:\n\ttouch executed\n"),
        ],
    );
    for script in ["setup.py", "build.gradle", "CMakeLists.txt"] {
        fs::set_permissions(dir.path().join(script), fs::Permissions::from_mode(0o755)).unwrap();
    }
    let before = snapshot(dir.path());
    assert_success_quietly(&run_in(
        dir.path(),
        &["init", "--name", "acme", "--layout", "single"],
    ));
    assert_success_quietly(&run_in(dir.path(), &["project", "--json"]));
    let mut after = snapshot(dir.path());
    after.retain(|(path, _)| !path.starts_with(".vegapunk"));
    assert_eq!(after, before);
    assert!(!dir.path().join("executed").exists());
    assert!(!dir.path().join("tools/executed").exists());
}

fn assert_success_quietly(output: &Output) {
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert!(output.stderr.is_empty(), "{}", text(&output.stderr));
}

#[test]
fn man_05_detected_facts_are_never_written() {
    for files in [
        PNPM,
        &[("Cargo.toml", "[package]\n"), ("Dockerfile", "")][..],
    ] {
        let (_parent, dir) = named_dir("acme");
        tree(&dir, files);
        let output = run_in(&dir, &["init"]);
        assert_success(&output);
        let manifest = manifest_of(&dir);
        assert_eq!(manifest, rendered("acme", None));
        for observation in [
            "layout",
            "Rust",
            "Node.js",
            "pnpm",
            "Containers",
            "Cargo.toml",
        ] {
            assert!(
                !manifest.contains(observation),
                "{observation} in:\n{manifest}"
            );
        }
    }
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

const HEADER: &str =
    "# Vegapunk project manifest. Format: docs/project.md in the Vegapunk repository.\n";

/// Tree `T` of Spec 002: a root project and a fixture project below it,
/// with no workspace file, so the layout is ambiguous.
fn ambiguous_tree(dir: &Path) {
    tree(
        dir,
        &[
            ("Cargo.toml", "[package]\nname = \"acme\"\n"),
            ("tests/fixtures/app/package.json", "{}"),
        ],
    );
}

#[test]
fn s002_ini_01_exclusion_decides_the_layout() {
    let (_parent, dir) = named_dir("acme");
    ambiguous_tree(&dir);
    let output = run_in(&dir, &["init", "--exclude", "tests/fixtures"]);
    assert_success(&output);
    assert_eq!(
        manifest_of(&dir),
        format!(
            "{HEADER}schema = 0\n\n[project]\nname = \"acme\"\n\n\
             [detection]\nexclude = [\"tests/fixtures\"]\n"
        )
    );
    let stdout = text(&output.stdout);
    assert!(
        stdout.contains(
            "\nLayout:    single, detected from Cargo.toml\nExcluded:  \"tests/fixtures\"\n"
        ),
        "{stdout}"
    );
    assert!(!stdout.contains("tests/fixtures/app"), "{stdout}");
}

#[test]
fn s002_ini_01_repeated_path_is_recorded_once() {
    let (_parent, dir) = named_dir("acme");
    let output = run_in(
        &dir,
        &["init", "--exclude", "b", "--exclude=a", "--exclude", "b"],
    );
    assert_success(&output);
    assert!(
        manifest_of(&dir).ends_with("\n[detection]\nexclude = [\"a\", \"b\"]\n"),
        "{}",
        manifest_of(&dir)
    );
}

#[test]
fn s002_ini_01_invalid_paths_are_usage_errors() {
    let long = "a".repeat(256);
    for (path, reason) in [
        ("../x", "it has a . or .. component"),
        ("/abs", "it starts with /"),
        ("a//b", "it has an empty component"),
        ("a/", "it ends with /"),
        ("./a", "it has a . or .. component"),
        ("a/./b", "it has a . or .. component"),
        ("", "it is empty"),
        (long.as_str(), "it is longer than 255 characters"),
        ("a\tb", "it contains a control character"),
    ] {
        let (_parent, dir) = named_dir("acme");
        let before = snapshot(&dir);
        let output = run_in(&dir, &["init", &format!("--exclude={path}")]);
        assert_usage_error_without_changes(&output, &dir, &before);
        let stderr = text(&output.stderr);
        let shown = path.replace('\t', "\\t");
        assert_eq!(
            stderr,
            format!("error: cannot exclude '{shown}': {reason}\n"),
            "{path:?}"
        );
    }
    let (_parent, dir) = named_dir("acme");
    let before = snapshot(&dir);
    let output = vegapunk_in(&dir)
        .arg("init")
        .arg("--exclude")
        .arg(OsStr::from_bytes(b"f\xffo"))
        .output()
        .expect("the binary should start");
    assert_usage_error_without_changes(&output, &dir, &before);
    assert_eq!(
        text(&output.stderr),
        "error: cannot exclude 'f\u{fffd}o': it is not valid UTF-8\n"
    );
    let (_parent, dir) = named_dir("acme");
    assert_success(&run_in(&dir, &["init", "--exclude", &"é".repeat(255)]));
}

#[test]
fn s002_ini_01_path_starting_with_a_dash() {
    let (_parent, dir) = named_dir("acme");
    assert_success(&run_in(&dir, &["init", "--exclude=-x"]));
    assert!(manifest_of(&dir).ends_with("exclude = [\"-x\"]\n"));
}

#[test]
fn s002_ini_02_suggestions_quote_every_option() {
    let (_parent, dir) = named_dir("acme");
    ambiguous_tree(&dir);
    let before = snapshot(&dir);
    let output = run_in(&dir, &["init", "--name", "my app", "--exclude", "it's"]);
    assert_usage_error_without_changes(&output, &dir, &before);
    let stderr = text(&output.stderr);
    let options = "--name='my app' --exclude='it'\\''s'";
    assert!(
        stderr.ends_with(&format!(
            "Answer with one of:\n\
             \x20 vegapunk init --layout monorepo {options}\n\
             \x20 vegapunk init --layout single {options}\n\
             Or exclude directories that are not part of the project, such as test fixtures:\n\
             \x20 vegapunk init --exclude <directory> {options}\n\
             By their names, these may be examples or test fixtures: tests/fixtures/app\n\
             Or answer one question at a time:\n\
             \x20 vegapunk init --interactive {options}\n"
        )),
        "{stderr}"
    );
    // The suggested command, as a shell passes it.
    let output = vegapunk_in(&dir)
        .args([
            "init",
            "--layout",
            "single",
            "--name=my app",
            "--exclude=it's",
        ])
        .output()
        .expect("the binary should start");
    assert_success(&output);
    assert!(manifest_of(&dir).ends_with("exclude = [\"it's\"]\n"));
}

#[test]
fn s002_ini_03_order_of_checks() {
    let cases: [(&[&str], &str); 4] = [
        (&["--name= x", "--exclude=../x"], "as the project name"),
        (&["--exclude=b//", "--exclude=../x"], "cannot exclude 'b//'"),
        (&["--exclude=../x"], "cannot exclude '../x'"),
        (&["--exclude=a"], ""),
    ];
    for (args, expected) in cases {
        let (_parent, dir) = named_dir("acme");
        tree(&dir, &[(".vegapunk/keep", "")]);
        let output = run_in(&dir, &[&["init"], args].concat());
        let stderr = text(&output.stderr);
        if expected.is_empty() {
            // A valid path reaches the existing `.vegapunk`.
            assert_eq!(output.status.code(), Some(3), "{stderr}");
        } else {
            assert_eq!(output.status.code(), Some(2), "{stderr}");
            assert!(stderr.contains(expected), "{args:?}: {stderr}");
        }
    }
}

/// Paths that make `acme`'s manifest exactly `bytes` long.
fn paths_for_size(bytes: usize) -> Vec<String> {
    let mut paths: Vec<String> = (0..252)
        .map(|index| format!("{index:03}{}", "a".repeat(252)))
        .collect();
    let base = vegapunk::manifest::render(&vegapunk::manifest::Manifest {
        name: "acme".to_owned(),
        layout: None,
        exclude: paths.clone(),
    })
    .len();
    let filler = bytes - base - 4;
    paths.push(format!("zzz{}", "b".repeat(filler - 3)));
    paths
}

#[test]
fn cfg_04_init_size_boundary() {
    let limit = vegapunk::manifest::MAX_BYTES;
    let (_parent, dir) = named_dir("acme");
    let args = |paths: Vec<String>| -> Vec<String> {
        let mut args = vec!["init".to_owned()];
        args.extend(paths.into_iter().map(|path| format!("--exclude={path}")));
        args
    };
    let over = run_in(
        &dir,
        &args(paths_for_size(limit + 1))
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
    assert_eq!(over.status.code(), Some(2));
    assert_eq!(
        text(&over.stderr),
        format!(
            "error: the manifest would be {} bytes, more than the limit of 65536\n\
             Exclude fewer directories, or shorter paths.\n",
            limit + 1
        )
    );
    assert!(!dir.join(".vegapunk").exists());
    let at_limit = run_in(
        &dir,
        &args(paths_for_size(limit))
            .iter()
            .map(String::as_str)
            .collect::<Vec<_>>(),
    );
    assert_success(&at_limit);
    assert_eq!(manifest_of(&dir).len(), limit);
    assert_success(&run_in(&dir, &["project"]));
}

#[test]
fn s002_prj_01_init_json_excluded() {
    for (args, expected) in [
        (
            &["init", "--json", "--exclude=b", "--exclude=a"][..],
            "[\n      \"a\",\n      \"b\"\n    ]",
        ),
        (&["init", "--json"][..], "[]"),
    ] {
        let (_parent, dir) = named_dir("acme");
        for output in [run_in(&dir, args), run_in(&dir, &["project", "--json"])] {
            assert_success(&output);
            let stdout = text(&output.stdout);
            assert!(
                stdout.contains(&format!(
                    "\n  \"detection\": {{\n    \"excluded\": {expected},\n    \"complete\": true,"
                )),
                "{stdout}"
            );
        }
    }
}

#[test]
fn s002_prj_03_project_with_vegapunk_but_no_manifest() {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir(dir.path().join(".vegapunk")).unwrap();
    let output = run_in(dir.path(), &["project"]);
    assert_runtime_error(&output);
    assert_eq!(
        text(&output.stderr),
        "error: no Vegapunk project here: .vegapunk exists, but .vegapunk/project.toml \
         was not found\n\
         If an earlier vegapunk init was interrupted, remove .vegapunk and run vegapunk \
         init again.\n"
    );
}

// `vegapunk config` (Spec 002).

use std::os::unix::fs::MetadataExt;
use vegapunk::manifest::Layout;

const MANIFEST_PATH: &str = ".vegapunk/project.toml";
const TEMPORARY: &str = ".vegapunk/project.toml.tmp";

/// A directory named `acme`, made a project by `vegapunk init`.
fn initialized() -> (tempfile::TempDir, PathBuf) {
    let (parent, dir) = named_dir("acme");
    assert_success(&run_in(&dir, &["init"]));
    (parent, dir)
}

fn decided(layout: Option<Layout>, exclude: &[&str]) -> String {
    vegapunk::manifest::render(&vegapunk::manifest::Manifest {
        name: "acme".to_owned(),
        layout,
        exclude: exclude.iter().map(|path| (*path).to_owned()).collect(),
    })
}

/// What shows that a file was not touched: its bytes, its modification time,
/// and its inode, which a rename would change.
fn fingerprint(path: &Path) -> (Vec<u8>, std::time::SystemTime, u64) {
    let metadata = fs::symlink_metadata(path).expect("metadata");
    (
        fs::read(path).unwrap_or_default(),
        metadata.modified().expect("a modification time"),
        metadata.ino(),
    )
}

/// `vegapunk` under `/bin/sh` with a umask, for permission tests.
fn with_umask(dir: &Path, umask: &str, args: &str) -> Output {
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(format!("umask {umask} && exec \"$0\" {args}"))
        .arg(env!("CARGO_BIN_EXE_vegapunk"))
        .env_clear()
        .current_dir(dir);
    if std::env::var_os("LLVM_PROFILE_FILE").is_some() {
        command.env("LLVM_PROFILE_FILE", "/dev/null");
    }
    command.output().expect("the shell should start")
}

/// Arguments, the success line's change, and the decisions afterwards.
type Step<'a> = (&'a [&'a str], &'a str, Option<Layout>, &'a [&'a str]);

#[test]
fn cmd_01_round_trip_of_every_change() {
    let (_parent, dir) = initialized();
    let first = manifest_of(&dir);
    assert_eq!(first, decided(None, &[]));
    let steps: [Step; 6] = [
        (
            &["config", "set", "layout", "monorepo"],
            "layout = \"monorepo\"",
            Some(Layout::Monorepo),
            &[],
        ),
        (
            &["config", "add", "exclude", "examples"],
            "\"examples\" excluded",
            Some(Layout::Monorepo),
            &["examples"],
        ),
        (
            &["config", "add", "exclude", "docs"],
            "\"docs\" excluded",
            Some(Layout::Monorepo),
            &["docs", "examples"],
        ),
        (
            &["config", "remove", "exclude", "examples"],
            "\"examples\" no longer excluded",
            Some(Layout::Monorepo),
            &["docs"],
        ),
        (
            &["config", "remove", "exclude", "docs"],
            "\"docs\" no longer excluded",
            Some(Layout::Monorepo),
            &[],
        ),
        (&["config", "unset", "layout"], "layout removed", None, &[]),
    ];
    for (args, done, layout, exclude) in steps {
        let output = run_in(&dir, args);
        assert_success(&output);
        assert_eq!(
            text(&output.stdout),
            format!("Updated .vegapunk/project.toml: {done}\n")
        );
        assert_eq!(manifest_of(&dir), decided(layout, exclude), "{args:?}");
        assert!(!dir.join(TEMPORARY).exists());
        let report = run_in(&dir, &["project", "--json"]);
        assert_success(&report);
        let value: serde_json::Value = serde_json::from_slice(&report.stdout).expect("JSON");
        let expected_layout = layout.map_or(serde_json::Value::Null, |layout| {
            serde_json::Value::from(layout.as_str())
        });
        assert_eq!(value.pointer("/layout/value"), Some(&expected_layout));
        assert_eq!(
            value.pointer("/detection/excluded"),
            Some(&serde_json::Value::from(exclude.to_vec()))
        );
    }
    assert_eq!(manifest_of(&dir), first);
}

#[test]
fn cmd_03_change_in_effect_writes_nothing() {
    let (_parent, dir) = initialized();
    assert_success(&run_in(&dir, &["config", "set", "layout", "single"]));
    assert_success(&run_in(&dir, &["config", "add", "exclude", "x"]));
    let manifest = dir.join(MANIFEST_PATH);
    let cases: [(&[&str], &str); 3] = [
        (
            &["config", "set", "layout", "single"],
            "layout is already \"single\"",
        ),
        (
            &["config", "add", "exclude", "x"],
            "\"x\" is already excluded",
        ),
        (
            &["config", "remove", "exclude", "y"],
            "\"y\" is not excluded",
        ),
    ];
    let canonical = manifest_of(&dir);
    for form in ["canonical", "with a comment", "with a temporary file"] {
        fs::write(&manifest, &canonical).unwrap();
        if form == "with a comment" {
            fs::write(&manifest, format!("{canonical}# note\n")).unwrap();
        }
        if form == "with a temporary file" {
            fs::write(dir.join(TEMPORARY), "someone's").unwrap();
        }
        for (args, in_effect) in cases {
            let before = fingerprint(&manifest);
            let output = run_in(&dir, args);
            assert_success(&output);
            assert_eq!(text(&output.stdout), format!("No change: {in_effect}\n"));
            assert_eq!(fingerprint(&manifest), before, "{form}: {args:?}");
        }
    }
    assert_eq!(fs::read(dir.join(TEMPORARY)).unwrap(), b"someone's");
    // Clearing a layout that is not set.
    let (_parent, fresh) = initialized();
    let before = fingerprint(&fresh.join(MANIFEST_PATH));
    let output = run_in(&fresh, &["config", "unset", "layout"]);
    assert_success(&output);
    assert_eq!(text(&output.stdout), "No change: layout is not set\n");
    assert_eq!(fingerprint(&fresh.join(MANIFEST_PATH)), before);
}

#[test]
fn cmd_04_non_canonical_is_refused() {
    let refusal = "error: .vegapunk/project.toml differs from the form vegapunk writes, \
                   so vegapunk config will not rewrite it\n\
                   Rewriting it would lose its comments or formatting.\n\
                   Make the change by hand: in the project table, set layout = \"single\"\n";
    for contents in [
        format!("{}# note\n", decided(None, &[])),
        "schema = 0\nproject = { name = \"acme\" }\n".to_owned(),
    ] {
        let (_parent, dir) = named_dir("acme");
        tree(&dir, &[(MANIFEST_PATH, &contents)]);
        let before = snapshot(&dir);
        let output = run_in(&dir, &["config", "set", "layout", "single"]);
        assert_runtime_error(&output);
        assert_eq!(text(&output.stderr), refusal);
        assert_eq!(snapshot(&dir), before);
    }
}

#[test]
fn cmd_04_missing_final_newline_is_not_canonical() {
    let (_parent, dir) = named_dir("acme");
    tree(&dir, &[(MANIFEST_PATH, decided(None, &[]).trim_end())]);
    let before = snapshot(&dir);
    let output = run_in(&dir, &["config", "add", "exclude", "docs"]);
    assert_runtime_error(&output);
    assert!(
        text(&output.stderr).ends_with(
            "Make the change by hand: in the detection table, add \"docs\" to the exclude \
             array (create them if missing)\n"
        ),
        "{}",
        text(&output.stderr)
    );
    assert_eq!(snapshot(&dir), before);
}

#[test]
fn cmd_02_manifest_problems() {
    let canonical = decided(None, &[]);
    let missing = "error: no Vegapunk project here: .vegapunk/project.toml was not found\n";
    let stale = "error: .vegapunk/project.toml.tmp already exists, so vegapunk config changed \
                 nothing\n";
    let cases: [(&str, &str); 8] = [
        ("no .vegapunk", missing),
        (
            ".vegapunk without a manifest",
            "error: no Vegapunk project here: .vegapunk exists",
        ),
        (
            "invalid manifest",
            "error: invalid manifest .vegapunk/project.toml:2:",
        ),
        (
            "symbolic-link manifest",
            "error: .vegapunk/project.toml is a symbolic link",
        ),
        (".vegapunk is a file", "error: .vegapunk is a regular file"),
        ("a file at the temporary path", stale),
        ("a directory at the temporary path", stale),
        ("a dangling link at the temporary path", stale),
    ];
    for (case, message) in cases {
        let (_parent, dir) = named_dir("acme");
        let vegapunk = dir.join(".vegapunk");
        match case {
            "no .vegapunk" => {}
            ".vegapunk without a manifest" => fs::create_dir(&vegapunk).unwrap(),
            "invalid manifest" => tree(&dir, &[(MANIFEST_PATH, "schema = 0\n[project\n")]),
            "symbolic-link manifest" => {
                tree(&dir, &[("real.toml", &canonical)]);
                fs::create_dir(&vegapunk).unwrap();
                symlink(dir.join("real.toml"), dir.join(MANIFEST_PATH)).unwrap();
            }
            ".vegapunk is a file" => fs::write(&vegapunk, "").unwrap(),
            "a file at the temporary path" => {
                tree(&dir, &[(MANIFEST_PATH, &canonical), (TEMPORARY, "x")]);
            }
            "a directory at the temporary path" => {
                tree(
                    &dir,
                    &[
                        (MANIFEST_PATH, &canonical),
                        (".vegapunk/project.toml.tmp/x", ""),
                    ],
                );
            }
            _ => {
                tree(&dir, &[(MANIFEST_PATH, &canonical)]);
                symlink(dir.join("nowhere"), dir.join(TEMPORARY)).unwrap();
            }
        }
        let before = snapshot(&dir);
        let output = run_in(&dir, &["config", "set", "layout", "single"]);
        assert_runtime_error(&output);
        assert!(
            text(&output.stderr).starts_with(message),
            "{case}: {}",
            text(&output.stderr)
        );
        assert_eq!(snapshot(&dir), before, "{case}");
    }
}

#[test]
fn s002_cli_01_usage_errors() {
    let (_parent, dir) = initialized();
    let before = snapshot(&dir);
    for args in [
        &["config"][..],
        &["config", "set"],
        &["config", "set", "layout"],
        &["config", "set", "layout", "both"],
        &["config", "set", "colour", "x"],
        &["config", "unset", "exclude"],
        &["config", "add", "exclude"],
        &["config", "add", "layout", "x"],
        &["config", "add", "exclude", "-x"],
        &["config", "remove", "exclude", "a/../b"],
        &["config", "rename", "layout"],
    ] {
        let output = run_in(&dir, args);
        assert_usage_error_without_changes(&output, &dir, &before);
        assert!(!output.stderr.is_empty(), "{args:?}");
    }
    let bare = run_in(&dir, &["config"]);
    assert!(text(&bare.stderr).contains("Usage: vegapunk config <COMMAND>"));
    let output = run_in(&dir, &["config", "add", "exclude", "--", "-x"]);
    assert_success(&output);
    assert_eq!(
        text(&output.stdout),
        "Updated .vegapunk/project.toml: \"-x\" excluded\n"
    );
}

#[test]
fn s002_cli_01_help_lists_config() {
    let dir = tempfile::tempdir().unwrap();
    let help = run_in(dir.path(), &["--help"]);
    assert!(
        text(&help.stdout).contains("\n  config "),
        "{}",
        text(&help.stdout)
    );
    let config = run_in(dir.path(), &["config", "--help"]);
    assert_eq!(config.status.code(), Some(0));
    for action in ["set", "unset", "add", "remove"] {
        assert!(
            text(&config.stdout).contains(&format!("\n  {action} ")),
            "{action}: {}",
            text(&config.stdout)
        );
        let help = run_in(dir.path(), &["config", action, "--help"]);
        assert_eq!(help.status.code(), Some(0), "{action}");
        assert!(
            text(&help.stdout).contains(&format!("Usage: vegapunk config {action} ")),
            "{}",
            text(&help.stdout)
        );
    }
}

#[test]
fn cmd_09_path_before_manifest() {
    let dir = tempfile::tempdir().unwrap();
    let output = run_in(dir.path(), &["config", "add", "exclude", "../x"]);
    assert_eq!(output.status.code(), Some(2));
    assert_eq!(
        text(&output.stderr),
        "error: cannot exclude '../x': it has a . or .. component\n"
    );
    assert!(snapshot(dir.path()).is_empty());
}

#[test]
fn s002_det_02_exclusions_with_no_effect() {
    let files: &[(&str, &str)] = &[
        ("Cargo.toml", "[workspace]\nmembers = [\"a\"]\n"),
        ("a/go.mod", ""),
        ("b/package.json", "{}"),
        ("node_modules/x/package.json", "{}"),
    ];
    let detection = |exclude: &[&str]| {
        let (_parent, dir) = named_dir("acme");
        tree(&dir, files);
        tree(&dir, &[(MANIFEST_PATH, &decided(None, exclude))]);
        let output = run_in(&dir, &["project", "--json"]);
        assert_success(&output);
        let mut value: serde_json::Value = serde_json::from_slice(&output.stdout).expect("JSON");
        if let Some(detection) = value.get_mut("detection").and_then(|d| d.as_object_mut()) {
            detection.remove("excluded");
        }
        value
    };
    assert_eq!(
        detection(&["missing", "a/go.mod", "node_modules", "Cargo.toml"]),
        detection(&[])
    );
}

#[test]
fn cfg_04_config_size_boundary() {
    let limit = vegapunk::manifest::MAX_BYTES;
    let mut paths = paths_for_size(limit);
    let last = paths.pop().unwrap_or_default();
    let (_parent, dir) = named_dir("acme");
    let mut args = vec!["init".to_owned()];
    args.extend(paths.iter().map(|path| format!("--exclude={path}")));
    assert_success(&run_in(
        &dir,
        &args.iter().map(String::as_str).collect::<Vec<_>>(),
    ));
    let output = run_in(&dir, &["config", "add", "exclude", &last]);
    assert_success(&output);
    assert_eq!(manifest_of(&dir).len(), limit);
    let before = snapshot(&dir);
    let output = run_in(&dir, &["config", "add", "exclude", "z"]);
    assert_usage_error_without_changes(&output, &dir, &before);
    assert_eq!(
        text(&output.stderr),
        format!(
            "error: the manifest would be {} bytes, more than the limit of 65536\n\
             Exclude fewer directories, or shorter paths.\n",
            limit + 5
        )
    );
}

#[test]
fn cmd_05_mode_is_kept() {
    for mode in [0o600, 0o640] {
        let (_parent, dir) = initialized();
        let manifest = dir.join(MANIFEST_PATH);
        fs::set_permissions(&manifest, fs::Permissions::from_mode(mode)).unwrap();
        let output = with_umask(&dir, "022", "config set layout single");
        assert_success(&output);
        assert_eq!(manifest_of(&dir), decided(Some(Layout::Single), &[]));
        let after = fs::metadata(&manifest).unwrap().permissions().mode() & 0o777;
        assert_eq!(after, mode, "{mode:o}");
    }
}

/// The groups of this user other than `current`, from `id -G`.
fn other_groups(current: u32) -> Vec<u32> {
    let output = Command::new("id").arg("-G").output().expect("id runs");
    text(&output.stdout)
        .split_whitespace()
        .filter_map(|group| group.parse().ok())
        .filter(|group| *group != current)
        .collect()
}

#[test]
fn cmd_06_hard_link_and_group_change_are_refused() {
    let edit = "Make the change by hand: in the project table, set layout = \"single\"\n";
    let (_parent, dir) = initialized();
    let manifest = dir.join(MANIFEST_PATH);
    fs::hard_link(&manifest, dir.join("alias.toml")).unwrap();
    let before = snapshot(&dir);
    let output = run_in(&dir, &["config", "set", "layout", "single"]);
    assert_runtime_error(&output);
    assert_eq!(
        text(&output.stderr),
        format!(
            "error: .vegapunk/project.toml has other hard links, and replacing it would \
             separate them\n{edit}"
        )
    );
    assert_eq!(snapshot(&dir), before);

    let (_parent, dir) = initialized();
    let manifest = dir.join(MANIFEST_PATH);
    let current = fs::metadata(&manifest).unwrap().gid();
    let Some(group) = other_groups(current)
        .into_iter()
        .find(|group| std::os::unix::fs::chown(&manifest, None, Some(*group)).is_ok())
    else {
        eprintln!("skipped: this user has no other group to give the manifest");
        return;
    };
    assert_eq!(fs::metadata(&manifest).unwrap().gid(), group);
    let before = snapshot(&dir);
    let output = run_in(&dir, &["config", "set", "layout", "single"]);
    assert_runtime_error(&output);
    assert_eq!(
        text(&output.stderr),
        format!(
            "error: .vegapunk/project.toml belongs to another owner or group, and replacing it \
             would change them\n{edit}"
        )
    );
    assert_eq!(snapshot(&dir), before);
    assert!(!dir.join(TEMPORARY).exists());
}

#[test]
fn cmd_08_failed_directory_sync() {
    if !permissions_apply() {
        eprintln!("skipped: permissions do not stop this user (root?)");
        return;
    }
    let (_parent, dir) = initialized();
    let vegapunk = dir.join(".vegapunk");
    fs::set_permissions(&vegapunk, fs::Permissions::from_mode(0o333)).unwrap();
    let output = run_in(&dir, &["config", "set", "layout", "single"]);
    fs::set_permissions(&vegapunk, fs::Permissions::from_mode(0o755)).unwrap();
    assert_runtime_error(&output);
    let stderr = text(&output.stderr);
    assert!(
        stderr.starts_with("error: could not sync .vegapunk: "),
        "{stderr}"
    );
    assert!(
        stderr.ends_with(
            "The change to .vegapunk/project.toml was made, but it may not survive a crash.\n\
             Running the same command again is safe.\n"
        ),
        "{stderr}"
    );
    assert_eq!(manifest_of(&dir), decided(Some(Layout::Single), &[]));
    let again = run_in(&dir, &["config", "set", "layout", "single"]);
    assert_success(&again);
    assert_eq!(
        text(&again.stdout),
        "No change: layout is already \"single\"\n"
    );
}

#[cfg(target_os = "linux")]
#[test]
fn cmd_08_full_stdout_keeps_the_change() {
    let (_parent, dir) = initialized();
    let full = fs::OpenOptions::new()
        .write(true)
        .open("/dev/full")
        .expect("/dev/full");
    let output = vegapunk_in(&dir)
        .args(["config", "set", "layout", "single"])
        .stdout(full)
        .output()
        .expect("the binary should start");
    assert_eq!(output.status.code(), Some(3));
    let stderr = text(&output.stderr);
    assert!(
        stderr.starts_with("error: could not write output: "),
        "{stderr}"
    );
    assert!(
        stderr.ends_with(
            "The change to .vegapunk/project.toml was made.\n\
             Running the same command again is safe.\n"
        ),
        "{stderr}"
    );
    assert_eq!(manifest_of(&dir), decided(Some(Layout::Single), &[]));
}

#[test]
fn cmd_08_failure_before_rename() {
    if !permissions_apply() {
        eprintln!("skipped: permissions do not stop this user (root?)");
        return;
    }
    let (_parent, dir) = initialized();
    let vegapunk = dir.join(".vegapunk");
    let before = manifest_of(&dir);
    fs::set_permissions(&vegapunk, fs::Permissions::from_mode(0o555)).unwrap();
    let output = run_in(&dir, &["config", "set", "layout", "single"]);
    fs::set_permissions(&vegapunk, fs::Permissions::from_mode(0o755)).unwrap();
    assert_runtime_error(&output);
    assert!(
        text(&output.stderr).starts_with("error: could not create .vegapunk/project.toml.tmp: "),
        "{}",
        text(&output.stderr)
    );
    assert_eq!(manifest_of(&dir), before);
    assert!(fs::symlink_metadata(dir.join(TEMPORARY)).is_err());
}

#[test]
fn s002_prj_02_project_advice() {
    let (_parent, dir) = named_dir("acme");
    ambiguous_tree(&dir);
    tree(&dir, &[(MANIFEST_PATH, &decided(None, &[]))]);
    let output = run_in(&dir, &["project"]);
    assert_success(&output);
    assert!(
        text(&output.stdout).contains(
            "\x20          To decide, run one of:\n\
             \x20            vegapunk config set layout monorepo\n\
             \x20            vegapunk config set layout single\n\
             \x20          Or exclude directories that are not part of the project:\n\
             \x20            vegapunk config add exclude <directory>\n"
        ),
        "{}",
        text(&output.stdout)
    );
    // The advice works: after it, the layout is decided.
    assert_success(&run_in(
        &dir,
        &["config", "add", "exclude", "tests/fixtures"],
    ));
    assert!(
        text(&run_in(&dir, &["project"]).stdout)
            .contains("\nLayout:    single, detected from Cargo.toml\n")
    );
}

#[test]
fn s002_fs_01_linked_vegapunk_is_refused() {
    let (_parent, real) = initialized();
    let (_other, dir) = named_dir("acme");
    symlink(real.join(".vegapunk"), dir.join(".vegapunk")).unwrap();
    let before = snapshot(&real);
    let output = run_in(&dir, &["config", "set", "layout", "single"]);
    assert_runtime_error(&output);
    assert!(
        text(&output.stderr).starts_with("error: .vegapunk is a symbolic link"),
        "{}",
        text(&output.stderr)
    );
    assert_eq!(snapshot(&real), before);
}

#[test]
fn cmd_07_success_lines_quote_paths() {
    let (_parent, dir) = initialized();
    let output = run_in(&dir, &["config", "add", "exclude", "a\"b, c"]);
    assert_success(&output);
    assert_eq!(
        text(&output.stdout),
        "Updated .vegapunk/project.toml: \"a\\\"b, c\" excluded\n"
    );
    assert!(text(&run_in(&dir, &["project"]).stdout).contains("\nExcluded:  \"a\\\"b, c\"\n"));
}

#[test]
fn cmd_09_order_of_config_checks() {
    let limit = vegapunk::manifest::MAX_BYTES;
    // Too large comes before the form: a comment keeps the manifest readable.
    let (_parent, dir) = named_dir("acme");
    // 252 long paths: 127 bytes under the limit.
    let mut paths = paths_for_size(limit);
    paths.pop();
    let canonical = vegapunk::manifest::render(&vegapunk::manifest::Manifest {
        name: "acme".to_owned(),
        layout: None,
        exclude: paths,
    });
    tree(&dir, &[(MANIFEST_PATH, &format!("{canonical}# c\n"))]);
    let output = run_in(&dir, &["config", "add", "exclude", &"y".repeat(250)]);
    assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
    assert!(text(&output.stderr).starts_with("error: the manifest would be "));
    // The form comes before links.
    let (_parent, dir) = initialized();
    let manifest = dir.join(MANIFEST_PATH);
    fs::write(&manifest, format!("{}# c\n", manifest_of(&dir))).unwrap();
    fs::hard_link(&manifest, dir.join("alias.toml")).unwrap();
    let output = run_in(&dir, &["config", "set", "layout", "single"]);
    assert_runtime_error(&output);
    assert!(
        text(&output.stderr).contains("differs from the form"),
        "{}",
        text(&output.stderr)
    );
    // Links come before the temporary file.
    let (_parent, dir) = initialized();
    fs::hard_link(dir.join(MANIFEST_PATH), dir.join("alias.toml")).unwrap();
    tree(&dir, &[(TEMPORARY, "x")]);
    let output = run_in(&dir, &["config", "set", "layout", "single"]);
    assert_runtime_error(&output);
    assert!(
        text(&output.stderr).starts_with("error: .vegapunk/project.toml has other hard links"),
        "{}",
        text(&output.stderr)
    );
    assert_eq!(fs::read(dir.join(TEMPORARY)).unwrap(), b"x");
}

#[test]
fn s002_ini_03_size_before_existing_vegapunk() {
    let (_parent, dir) = named_dir("acme");
    tree(&dir, &[(".vegapunk/keep", "")]);
    let mut args = vec!["init".to_owned()];
    args.extend(
        paths_for_size(vegapunk::manifest::MAX_BYTES + 1)
            .into_iter()
            .map(|path| format!("--exclude={path}")),
    );
    let output = run_in(&dir, &args.iter().map(String::as_str).collect::<Vec<_>>());
    assert_eq!(output.status.code(), Some(2));
    assert!(text(&output.stderr).starts_with("error: the manifest would be "));
}

#[test]
fn s002_det_02_root_declaration_still_counts() {
    let (_parent, dir) = named_dir("acme");
    tree(
        &dir,
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n"),
            ("a/Cargo.toml", "[package]\n"),
            ("b/Cargo.toml", "[package]\n"),
        ],
    );
    assert_success(&run_in(&dir, &["init"]));
    assert!(text(&run_in(&dir, &["project"]).stdout).contains("\nLayout:    monorepo, detected"));
    assert_success(&run_in(&dir, &["config", "add", "exclude", "a"]));
    assert_success(&run_in(&dir, &["config", "add", "exclude", "b"]));
    let stdout = text(&run_in(&dir, &["project"]).stdout);
    assert!(
        stdout.contains(
            "\nLayout:    undecided: a workspace file is present, but projects were found in \
             fewer than two directories\n"
        ),
        "{stdout}"
    );
}

#[test]
fn cmd_02_invalid_paths_are_usage_errors() {
    let (_parent, dir) = initialized();
    let before = snapshot(&dir);
    let long = "a".repeat(256);
    for (path, reason) in [
        ("../x", "it has a . or .. component"),
        ("/abs", "it starts with /"),
        ("a//b", "it has an empty component"),
        ("a/", "it ends with /"),
        ("./a", "it has a . or .. component"),
        ("a/./b", "it has a . or .. component"),
        ("", "it is empty"),
        (long.as_str(), "it is longer than 255 characters"),
        ("a\tb", "it contains a control character"),
    ] {
        for action in ["add", "remove"] {
            let output = run_in(&dir, &["config", action, "exclude", "--", path]);
            assert_usage_error_without_changes(&output, &dir, &before);
            let shown = path.replace('\t', "\\t");
            assert_eq!(
                text(&output.stderr),
                format!("error: cannot exclude '{shown}': {reason}\n"),
                "{action} {path:?}"
            );
        }
    }
    let output = vegapunk_in(&dir)
        .args(["config", "add", "exclude"])
        .arg(OsStr::from_bytes(b"f\xffo"))
        .output()
        .expect("the binary should start");
    assert_usage_error_without_changes(&output, &dir, &before);
    assert_eq!(
        text(&output.stderr),
        "error: cannot exclude 'f\u{fffd}o': it is not valid UTF-8\n"
    );
    assert_success(&run_in(
        &dir,
        &["config", "add", "exclude", &"é".repeat(255)],
    ));
}

#[cfg(target_os = "macos")]
#[test]
fn cmd_08_unreadable_replacement_is_not_published() {
    // An inherited ACL makes every new file in `.vegapunk` unreadable, while
    // the existing manifest stays readable.
    let (_parent, dir) = initialized();
    let vegapunk = dir.join(".vegapunk");
    let acl = |args: &[&str]| {
        let status = Command::new("/bin/chmod")
            .args(args)
            .arg(&vegapunk)
            .status()
            .expect("chmod runs");
        assert!(status.success(), "{args:?}");
    };
    acl(&["+a", "everyone deny read,file_inherit,only_inherit"]);
    let before = manifest_of(&dir);
    let output = run_in(&dir, &["config", "set", "layout", "single"]);
    let left = fs::symlink_metadata(dir.join(TEMPORARY)).is_ok();
    acl(&["-N"]);
    assert_runtime_error(&output);
    assert!(
        text(&output.stderr).starts_with("error: could not read back .vegapunk/project.toml.tmp: "),
        "{}",
        text(&output.stderr)
    );
    assert_eq!(manifest_of(&dir), before);
    assert!(!left);
}

#[test]
fn cmd_08_failed_write_removes_the_temporary_file() {
    // With a file-size limit of 0 and SIGXFSZ ignored, writing the temporary
    // file fails with an ordinary error.
    let (_parent, dir) = initialized();
    let before = manifest_of(&dir);
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg("trap '' XFSZ && ulimit -f 0 && exec \"$0\" config set layout single")
        .arg(env!("CARGO_BIN_EXE_vegapunk"))
        .env_clear()
        .current_dir(&dir);
    if std::env::var_os("LLVM_PROFILE_FILE").is_some() {
        command.env("LLVM_PROFILE_FILE", "/dev/null");
    }
    let output = command.output().expect("the shell should start");
    assert_runtime_error(&output);
    let stderr = text(&output.stderr);
    assert!(
        stderr.starts_with("error: could not write .vegapunk/project.toml.tmp: "),
        "{stderr}"
    );
    assert!(!stderr.contains("was made"), "{stderr}");
    assert_eq!(manifest_of(&dir), before);
    assert!(fs::symlink_metadata(dir.join(TEMPORARY)).is_err());
}

#[test]
fn cmd_03_change_in_effect_opens_nothing_for_writing() {
    // With `.vegapunk` and the manifest read-only, any attempt to write fails.
    if !permissions_apply() {
        eprintln!("skipped: permissions do not stop this user (root?)");
        return;
    }
    let (_parent, dir) = initialized();
    fs::write(
        dir.join(MANIFEST_PATH),
        format!("{}# note\n", manifest_of(&dir)),
    )
    .unwrap();
    let vegapunk = dir.join(".vegapunk");
    fs::set_permissions(dir.join(MANIFEST_PATH), fs::Permissions::from_mode(0o444)).unwrap();
    fs::set_permissions(&vegapunk, fs::Permissions::from_mode(0o555)).unwrap();
    let outputs: Vec<Output> = [
        &["config", "unset", "layout"][..],
        &["config", "remove", "exclude", "x"],
    ]
    .iter()
    .map(|args| run_in(&dir, args))
    .collect();
    fs::set_permissions(&vegapunk, fs::Permissions::from_mode(0o755)).unwrap();
    for output in outputs {
        assert_success(&output);
        assert!(text(&output.stdout).starts_with("No change: "));
    }
}
