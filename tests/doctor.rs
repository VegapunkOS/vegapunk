//! Black-box tests of `vegapunk doctor` (Spec 005).
//!
//! Every test name starts with the ID of the requirement it verifies, for
//! example `chk_04_...` verifies 005-CHK-04. Fixtures are built in temporary
//! directories, never committed. Every invocation starts from an empty
//! environment, and every child has a time limit.

// These tests build directory trees and start the binary under test; the bans
// on file access and processes (clippy.toml) apply to Vegapunk itself.
#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use std::fs;
use std::io::Read;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

/// How long a child may run before the test kills it and fails.
const LIMIT: Duration = Duration::from_secs(5);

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

/// Runs the binary in `dir`, reading both outputs while it runs, and kills
/// it after the time limit.
fn run_in(dir: &Path, args: &[&str]) -> Output {
    let mut child = vegapunk_in(dir)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the binary should start");
    let drain = |mut pipe: Box<dyn Read + Send>| {
        std::thread::spawn(move || {
            let mut bytes = Vec::new();
            pipe.read_to_end(&mut bytes).map(|_| bytes)
        })
    };
    let stdout = drain(Box::new(child.stdout.take().expect("a stdout pipe")));
    let stderr = drain(Box::new(child.stderr.take().expect("a stderr pipe")));
    let start = Instant::now();
    let timed_out = loop {
        if child.try_wait().expect("waitable").is_some() {
            break false;
        }
        if start.elapsed() > LIMIT {
            child.kill().expect("killable");
            break true;
        }
        std::thread::sleep(Duration::from_millis(10));
    };
    let status = child.wait().expect("reaped");
    assert!(!timed_out, "vegapunk {args:?} did not end within {LIMIT:?}");
    let collect = |reader: std::thread::JoinHandle<std::io::Result<Vec<u8>>>| {
        reader
            .join()
            .expect("a reader thread")
            .expect("readable output")
    };
    Output {
        status,
        stdout: collect(stdout),
        stderr: collect(stderr),
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

/// A directory named `name` inside a new temporary directory.
fn named_dir(name: &str) -> (tempfile::TempDir, PathBuf) {
    let parent = tempfile::tempdir().expect("a temporary directory");
    let dir = parent.path().join(name);
    fs::create_dir(&dir).expect("a directory");
    (parent, dir)
}

/// Creates each file, with its directories.
fn tree(dir: &Path, files: &[(&str, &str)]) {
    for (path, contents) in files {
        let path = dir.join(path);
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).expect("directories");
        }
        fs::write(path, contents).expect("a file");
    }
}

/// `H`: a healthy project in `acme`, before `init`.
fn healthy_tree() -> (tempfile::TempDir, PathBuf) {
    let (parent, dir) = named_dir("acme");
    tree(
        &dir,
        &[
            ("Cargo.toml", "[package]\n"),
            (".git/HEAD", "ref: refs/heads/main\n"),
            (".github/workflows/ci.yml", ""),
            ("README.md", ""),
            ("LICENSE", ""),
            ("AGENTS.md", ""),
        ],
    );
    (parent, dir)
}

fn init(dir: &Path, args: &[&str]) {
    let output = run_in(dir, &[&["init"], args].concat());
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
}

/// `H`, after `vegapunk init`.
fn healthy() -> (tempfile::TempDir, PathBuf) {
    let (parent, dir) = healthy_tree();
    init(&dir, &[]);
    (parent, dir)
}

/// The report's row for a check title, with its status.
fn row<'a>(report: &'a str, title: &str) -> &'a str {
    report
        .lines()
        .find(|line| line.get(12..).is_some_and(|rest| rest.starts_with(title)))
        .unwrap_or_default()
}

fn status_of(report: &str, title: &str) -> String {
    row(report, title)
        .split_whitespace()
        .next()
        .unwrap_or_default()
        .to_owned()
}

/// The message of a check, after its title.
fn message_of(report: &str, title: &str) -> String {
    row(report, title)
        .get(12..)
        .and_then(|rest| rest.strip_prefix(title))
        .unwrap_or_default()
        .trim_start()
        .to_owned()
}

/// A copy of the JSON value at `pointer`, or null.
fn at(value: &Value, pointer: &str) -> Value {
    value.pointer(pointer).cloned().unwrap_or(Value::Null)
}

/// The check with this identifier, or null.
fn check(report: &Value, id: &str) -> Value {
    at(report, "/checks")
        .as_array()
        .and_then(|checks| {
            checks
                .iter()
                .find(|check| check.get("id").and_then(Value::as_str) == Some(id))
                .cloned()
        })
        .unwrap_or(Value::Null)
}

/// Every entry below `dir`, with its type and, for a file, its bytes, sorted.
fn snapshot(dir: &Path) -> Vec<(String, String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(current) = pending.pop() {
        for entry in fs::read_dir(&current).expect("listable") {
            let path = entry.expect("an entry").path();
            let kind = fs::symlink_metadata(&path).expect("metadata").file_type();
            let (label, bytes) = if kind.is_dir() {
                pending.push(path.clone());
                ("directory", Vec::new())
            } else if kind.is_file() {
                ("file", fs::read(&path).expect("readable"))
            } else {
                ("other", Vec::new())
            };
            found.push((path.display().to_string(), label.to_owned(), bytes));
        }
    }
    found.sort();
    found
}

/// True when permissions apply to this process, which is not so for root.
fn permissions_apply() -> bool {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let probe = dir.path().join("probe");
    fs::create_dir(&probe).expect("a directory");
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o333)).expect("chmod");
    let blocked = fs::read_dir(&probe).is_err();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o755)).expect("chmod back");
    blocked
}

const TITLES: [&str; 12] = [
    "Manifest",
    "Manifest form",
    "Temporary file",
    "Layout",
    "Recorded layout",
    "Detection",
    "Excluded directories",
    "Version control",
    "README",
    "License",
    "CI",
    "Agent instructions",
];

#[test]
fn s005_doc_01_readme_shows_the_doctor() {
    // The README's example tree (see `s002_doc_01_readme_examples_match_the_binary`).
    let (_parent, dir) = named_dir("acme");
    tree(
        &dir,
        &[
            ("package.json", "{\"name\":\"acme\"}\n"),
            (
                "tests/fixtures/legacy/Cargo.toml",
                "[package]\nname = \"legacy\"\nversion = \"0.1.0\"\n",
            ),
            (".git/HEAD", "ref: refs/heads/main\n"),
            (".github/workflows/ci.yml", ""),
            ("README.md", ""),
            ("LICENSE", ""),
        ],
    );
    init(&dir, &["--exclude", "tests/fixtures"]);
    let output = run_in(&dir, &["doctor"]);
    assert_eq!(output.status.code(), Some(0));
    let session = format!("```console\n$ vegapunk doctor\n{}```", text(&output.stdout));
    let readme = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md"))
        .expect("README.md");
    assert!(readme.contains(&session), "README.md lacks:\n{session}");
}

#[test]
fn dr_01_healthy_project() {
    let (_parent, dir) = healthy();
    let before = snapshot(&dir);
    let output = run_in(&dir, &["doctor"]);
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    let report = text(&output.stdout);
    assert!(
        report.starts_with("Project:   acme\n\nChecks:\n"),
        "{report}"
    );
    for title in TITLES {
        assert_eq!(status_of(&report, title), "ok", "{title}: {report}");
    }
    assert!(report.ends_with("\nResult: no problems\n"), "{report}");
    assert_eq!(
        message_of(&report, "Version control"),
        "Git, branch main: .git"
    );

    let output = run_in(&dir, &["doctor", "--json"]);
    assert_eq!(output.status.code(), Some(0));
    let raw = text(&output.stdout);
    let order = ["\"version\"", "\"project\"", "\"checks\"", "\"summary\""];
    let positions: Vec<Option<usize>> = order.iter().map(|key| raw.find(key)).collect();
    assert!(
        positions.iter().all(Option::is_some) && positions.is_sorted(),
        "{raw}"
    );
    let value: Value = serde_json::from_str(&raw).expect("a JSON report");
    assert_eq!(at(&value, "/version"), 0);
    assert_eq!(at(&value, "/project/name"), "acme");
    assert_eq!(at(&value, "/checks").as_array().map(Vec::len), Some(12));
    assert_eq!(
        at(&check(&value, "readme"), "/evidence"),
        serde_json::json!(["README.md"])
    );
    assert_eq!(
        at(&value, "/summary"),
        serde_json::json!({ "problems": 0, "warnings": 0, "unknown": 0 })
    );
    assert_eq!(snapshot(&dir), before);
}

#[test]
fn dr_02_manifest_problems() {
    type Setup = fn(&Path);
    let cases: [(&str, Setup); 5] = [
        ("no .vegapunk", |dir| {
            fs::remove_dir_all(dir.join(".vegapunk")).expect("removed");
        }),
        ("an empty .vegapunk", |dir| {
            fs::remove_file(dir.join(".vegapunk/project.toml")).expect("removed");
        }),
        ("an invalid manifest", |dir| {
            fs::write(dir.join(".vegapunk/project.toml"), "schema = 0\n").expect("written");
        }),
        ("a linked manifest", |dir| {
            let manifest = dir.join(".vegapunk/project.toml");
            fs::rename(&manifest, dir.join("elsewhere.toml")).expect("moved");
            symlink("../elsewhere.toml", &manifest).expect("a link");
        }),
        ("a .vegapunk file", |dir| {
            fs::remove_dir_all(dir.join(".vegapunk")).expect("removed");
            fs::write(dir.join(".vegapunk"), "").expect("a file");
        }),
    ];
    for (case, setup) in cases {
        let (_parent, dir) = healthy();
        setup(&dir);
        let project = run_in(&dir, &["project"]);
        let expected = text(&project.stderr)
            .lines()
            .next()
            .unwrap_or_default()
            .trim_start_matches("error: ")
            .to_owned();
        let output = run_in(&dir, &["doctor"]);
        assert_eq!(output.status.code(), Some(1), "{case}");
        let report = text(&output.stdout);
        assert!(
            report.starts_with("Project:   no valid manifest\n"),
            "{case}"
        );
        assert_eq!(status_of(&report, "Manifest"), "problem", "{case}");
        assert_eq!(message_of(&report, "Manifest"), expected, "{case}");
        for title in ["Manifest form", "Recorded layout", "Excluded directories"] {
            assert_eq!(status_of(&report, title), "unknown", "{case}: {title}");
        }
        let temporary = if case == "a .vegapunk file" {
            "unknown"
        } else {
            "ok"
        };
        assert_eq!(status_of(&report, "Temporary file"), temporary, "{case}");
        for title in [
            "Version control",
            "README",
            "License",
            "CI",
            "Agent instructions",
        ] {
            assert_eq!(status_of(&report, title), "ok", "{case}: {title}");
        }
    }
}

#[test]
fn chk_02_non_canonical_manifest() {
    let (_parent, dir) = healthy();
    let manifest = dir.join(".vegapunk/project.toml");
    let contents = fs::read_to_string(&manifest).expect("a manifest");
    fs::write(&manifest, format!("{contents}# kept by hand\n")).expect("written");
    let output = run_in(&dir, &["doctor"]);
    assert_eq!(output.status.code(), Some(0));
    assert_eq!(status_of(&text(&output.stdout), "Manifest form"), "warning");

    tree(&dir, &[("web/package.json", "{}")]);
    let output = run_in(&dir, &["doctor"]);
    assert_eq!(output.status.code(), Some(1));
    let report = text(&output.stdout);
    assert_eq!(status_of(&report, "Layout"), "problem");
    assert!(
        report.contains("Add layout = \"monorepo\" or layout = \"single\" under [project]"),
        "{report}"
    );
    assert!(!report.contains("vegapunk config set layout"), "{report}");
}

#[test]
fn chk_02_temporary_file() {
    let (_parent, dir) = healthy();
    let temporary = dir.join(".vegapunk/project.toml.tmp");
    type Setup = fn(&Path);
    let cases: [Setup; 4] = [
        |path| fs::write(path, "").expect("a file"),
        |path| fs::create_dir(path).expect("a directory"),
        |path| symlink("nowhere", path).expect("a link"),
        |path| {
            let status = Command::new("mkfifo")
                .arg(path)
                .status()
                .expect("mkfifo runs");
            assert!(status.success());
        },
    ];
    for setup in cases {
        setup(&temporary);
        let output = run_in(&dir, &["doctor"]);
        assert_eq!(output.status.code(), Some(1));
        assert_eq!(
            status_of(&text(&output.stdout), "Temporary file"),
            "problem"
        );
        if temporary.is_dir() && !temporary.is_symlink() {
            fs::remove_dir(&temporary).expect("removed");
        } else {
            fs::remove_file(&temporary).expect("removed");
        }
    }

    // `.vegapunk` linked to a directory that holds the temporary file.
    let elsewhere = dir.join("elsewhere");
    fs::rename(dir.join(".vegapunk"), &elsewhere).expect("moved");
    fs::write(elsewhere.join("project.toml.tmp"), "").expect("a file");
    symlink("elsewhere", dir.join(".vegapunk")).expect("a link");
    let report = text(&run_in(&dir, &["doctor"]).stdout);
    assert_eq!(status_of(&report, "Temporary file"), "unknown", "{report}");
    assert_eq!(
        message_of(&report, "Temporary file"),
        "could not check .vegapunk/project.toml.tmp: .vegapunk is not a directory"
    );
}

#[test]
fn chk_03_undecided_layout() {
    let (_parent, dir) = healthy();
    tree(&dir, &[("web/package.json", "{}")]);
    let output = run_in(&dir, &["doctor"]);
    assert_eq!(output.status.code(), Some(1));
    let report = text(&output.stdout);
    assert_eq!(status_of(&report, "Layout"), "problem");
    assert!(
        report.contains("  vegapunk config set layout monorepo\n"),
        "{report}"
    );

    fs::remove_dir_all(dir.join(".vegapunk")).expect("removed");
    let report = text(&run_in(&dir, &["doctor"]).stdout);
    assert!(
        report.contains("  vegapunk init --layout monorepo\n"),
        "{report}"
    );

    let (_parent, empty) = named_dir("empty");
    init(&empty, &[]);
    let report = text(&run_in(&empty, &["doctor"]).stdout);
    assert_eq!(status_of(&report, "Layout"), "ok");
    assert_eq!(
        message_of(&report, "Layout"),
        "no projects found yet, nothing to decide"
    );
}

#[test]
fn chk_03_recorded_layout_disagrees() {
    let (_parent, dir) = healthy_tree();
    init(&dir, &["--layout", "monorepo"]);
    let output = run_in(&dir, &["doctor"]);
    assert_eq!(output.status.code(), Some(0));
    let report = text(&output.stdout);
    assert_eq!(status_of(&report, "Layout"), "ok");
    assert_eq!(status_of(&report, "Recorded layout"), "warning");
    assert_eq!(
        message_of(&report, "Recorded layout"),
        "monorepo is recorded, but detection finds single from Cargo.toml"
    );

    let (_parent, dir) = named_dir("ws");
    tree(
        &dir,
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"a\", \"b\"]\n"),
            ("a/Cargo.toml", "[package]\n"),
            ("b/Cargo.toml", "[package]\n"),
        ],
    );
    init(&dir, &["--layout", "single"]);
    let report = text(&run_in(&dir, &["doctor"]).stdout);
    assert_eq!(
        message_of(&report, "Recorded layout"),
        "single is recorded, but detection finds monorepo from Cargo.toml"
    );
}

#[test]
fn chk_04_incomplete_detection() {
    if !permissions_apply() {
        return;
    }
    let (_parent, dir) = healthy_tree();
    fs::remove_file(dir.join("AGENTS.md")).expect("removed");
    // The layout is recorded: an incomplete detection never settles it.
    init(&dir, &["--layout", "single", "--exclude", "secret/x"]);
    let secret = dir.join("secret");
    fs::create_dir(&secret).expect("a directory");
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).expect("chmod");
    let output = run_in(&dir, &["doctor"]);
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o755)).expect("chmod back");
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stdout));
    let report = text(&output.stdout);
    assert_eq!(status_of(&report, "Detection"), "warning");
    assert!(report.contains("could not read: secret\n"), "{report}");
    for title in ["Agent instructions", "Excluded directories"] {
        assert_eq!(status_of(&report, title), "unknown", "{title}: {report}");
    }
    for title in ["Version control", "README", "License", "CI"] {
        assert_eq!(status_of(&report, title), "ok", "{title}: {report}");
    }
}

#[test]
fn chk_04_exclusions_without_effect() {
    let (_parent, dir) = healthy_tree();
    tree(&dir, &[("tests/fixtures/a/package.json", "{}")]);
    for directory in [".jj", "node_modules/x", ".vscode"] {
        fs::create_dir_all(dir.join(directory)).expect("a directory");
    }
    let mut args = Vec::new();
    for path in [
        "tests/fixtures",
        "missing",
        "Cargo.toml",
        "node_modules",
        "node_modules/x",
        ".vscode",
        ".jj",
    ] {
        args.push("--exclude");
        args.push(path);
    }
    init(&dir, &args);
    let output = run_in(&dir, &["doctor"]);
    assert_eq!(output.status.code(), Some(0));
    let report = text(&output.stdout);
    assert_eq!(status_of(&report, "Excluded directories"), "warning");
    assert_eq!(
        message_of(&report, "Excluded directories"),
        "no effect: \".vscode\", \"Cargo.toml\", \"missing\" (+2 more)"
    );
    let value: Value =
        serde_json::from_slice(&run_in(&dir, &["doctor", "--json"]).stdout).expect("JSON");
    assert_eq!(
        at(&check(&value, "exclusions"), "/evidence"),
        serde_json::json!([
            ".vscode",
            "Cargo.toml",
            "missing",
            "node_modules",
            "node_modules/x"
        ])
    );
}

#[test]
fn chk_05_missing_basics() {
    let (_parent, dir) = named_dir("bare");
    tree(&dir, &[("Cargo.toml", "[package]\n")]);
    init(&dir, &[]);
    let output = run_in(&dir, &["doctor"]);
    assert_eq!(output.status.code(), Some(0));
    let report = text(&output.stdout);
    for (title, message) in [
        ("Version control", "none found in the project directory"),
        (
            "README",
            "none found in the project directory, .github, or docs",
        ),
        ("License", "none found in the project directory"),
        (
            "CI",
            "none found in the project directory, .github/workflows, .circleci, or .buildkite",
        ),
        (
            "Agent instructions",
            "none found in the project's directories, .claude, .cursor, or .github",
        ),
    ] {
        assert_eq!(status_of(&report, title), "warning", "{title}");
        assert_eq!(message_of(&report, title), message, "{title}");
    }
    assert!(report.contains("Result: 5 warnings\n"), "{report}");

    tree(&dir, &[(".git/HEAD", "ref: refs/heads/bad..name\n")]);
    fs::create_dir(dir.join(".jj")).expect("a directory");
    let report = text(&run_in(&dir, &["doctor"]).stdout);
    assert_eq!(status_of(&report, "Version control"), "warning");
    assert_eq!(
        message_of(&report, "Version control"),
        "Git, head unknown, Jujutsu: .git, .jj"
    );
    assert!(report.contains("could not be verified"), "{report}");
}

#[test]
fn rpt_03_hostile_names() {
    let (_parent, dir) = healthy();
    tree(
        &dir,
        &[
            ("README.m\td", ""),
            ("LICENSE-MIT", ""),
            ("LICENSE-APACHE", ""),
            ("LICENSE.\u{202e}txt", ""),
        ],
    );
    let output = run_in(&dir, &["doctor"]);
    let report = text(&output.stdout);
    assert_eq!(
        message_of(&report, "README"),
        "README: README.m\\td, README.md"
    );
    assert_eq!(
        message_of(&report, "License"),
        "License: LICENSE, LICENSE-APACHE, LICENSE-MIT (+1 more)"
    );
    assert!(!report.contains('\t') && !report.contains('\u{202e}'));

    let output = run_in(&dir, &["doctor", "--json"]);
    let raw = text(&output.stdout);
    assert!(
        !raw.chars()
            .any(|c| c == '\t' || c == '\u{202e}' || c == '\u{1b}'),
        "{raw}"
    );
    let value: Value = serde_json::from_str(&raw).expect("a JSON report");
    assert_eq!(
        at(&check(&value, "license"), "/evidence"),
        serde_json::json!([
            "LICENSE",
            "LICENSE-APACHE",
            "LICENSE-MIT",
            "LICENSE.\u{202e}txt"
        ])
    );
    assert_eq!(at(&check(&value, "readme"), "/evidence/0"), "README.m\td");
}

#[test]
fn dr_03_usage_and_runtime_errors() {
    let (_parent, dir) = healthy();
    let output = run_in(&dir, &["doctor", "--bogus"]);
    assert_eq!(output.status.code(), Some(2));
    assert!(output.stdout.is_empty());
    if !permissions_apply() {
        return;
    }
    let manifest = dir.join(".vegapunk/project.toml");
    fs::set_permissions(&manifest, fs::Permissions::from_mode(0o000)).expect("chmod");
    let doctor = run_in(&dir, &["doctor"]);
    let project = run_in(&dir, &["project"]);
    fs::set_permissions(&manifest, fs::Permissions::from_mode(0o644)).expect("chmod back");
    assert_eq!(doctor.status.code(), Some(3));
    assert_eq!(text(&doctor.stderr), text(&project.stderr));
    assert!(text(&doctor.stderr).starts_with("error: could not read .vegapunk/project.toml"));

    fs::set_permissions(&dir, fs::Permissions::from_mode(0o300)).expect("chmod");
    let doctor = run_in(&dir, &["doctor"]);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).expect("chmod back");
    assert_eq!(doctor.status.code(), Some(3), "{}", text(&doctor.stderr));
}

#[test]
fn dr_03_closed_output() {
    let (_parent, dir) = healthy();
    tree(&dir, &[("web/package.json", "{}")]);
    assert_eq!(run_in(&dir, &["doctor"]).status.code(), Some(1));
    // A reader that closed the pipe before anything was written.
    let (reader, writer) = std::io::pipe().expect("a pipe");
    drop(reader);
    let status = vegapunk_in(&dir)
        .arg("doctor")
        .stdout(Stdio::from(writer))
        .stderr(Stdio::null())
        .status()
        .expect("the binary should run");
    assert_eq!(status.code(), Some(0));
    if cfg!(target_os = "linux") {
        let full = fs::OpenOptions::new()
            .write(true)
            .open("/dev/full")
            .expect("/dev/full");
        let output = vegapunk_in(&dir)
            .arg("doctor")
            .stdout(Stdio::from(full))
            .output()
            .expect("the binary should run");
        assert_eq!(output.status.code(), Some(3));
        assert!(text(&output.stderr).starts_with("error: could not write output: "));
    }
}

#[test]
fn chk_06_exclusions_that_could_never_matter() {
    if !permissions_apply() {
        return;
    }
    let (_parent, dir) = healthy_tree();
    init(
        &dir,
        &[
            "--layout",
            "single",
            "--exclude",
            "outer",
            "--exclude",
            "outer/inner",
            "--exclude",
            "secret/node_modules/x",
            "--exclude",
            "secret/x",
        ],
    );
    let secret = dir.join("secret");
    fs::create_dir(&secret).expect("a directory");
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).expect("chmod");
    let output = run_in(&dir, &["doctor"]);
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o755)).expect("chmod back");
    let report = text(&output.stdout);
    // `secret/x` could be hidden by the gap; the others never mattered:
    // `outer` is missing, `outer/inner` is below an exclusion, and
    // `node_modules` is never entered.
    assert_eq!(
        status_of(&report, "Excluded directories"),
        "unknown",
        "{report}"
    );
    assert_eq!(
        message_of(&report, "Excluded directories"),
        "\"secret/x\" may be hidden by a detection gap; no effect: \"outer\", \
         \"outer/inner\", \"secret/node_modules/x\""
    );
}

#[test]
fn dr_02_oversized_manifest() {
    let (_parent, dir) = healthy();
    let manifest = dir.join(".vegapunk/project.toml");
    let mut contents = fs::read_to_string(&manifest).expect("a manifest");
    contents.push_str(&format!("# {}\n", "x".repeat(65_536)));
    fs::write(&manifest, contents).expect("written");
    assert_eq!(run_in(&dir, &["project"]).status.code(), Some(3));
    let output = run_in(&dir, &["doctor"]);
    assert_eq!(output.status.code(), Some(1));
    assert_eq!(status_of(&text(&output.stdout), "Manifest"), "problem");
}
