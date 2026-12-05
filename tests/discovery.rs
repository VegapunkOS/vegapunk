//! Black-box tests of repository discovery (Spec 003).
//!
//! Every test name starts with the ID of the requirement it verifies, for
//! example `dis_03_...` verifies 003-DIS-03, and `s003_det_01_...` verifies
//! 003-DET-01. Fixtures are built in temporary directories, never committed.
//! Every invocation starts from an empty environment.

// These tests build directory trees and start the binary under test; the bans
// on file access and processes (clippy.toml) apply to Vegapunk itself.
#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::time::{Duration, Instant};

use serde_json::Value;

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

/// Runs the binary in `dir` and kills it if it has not ended within five
/// seconds, so that a special file it should never open cannot hang a test.
/// Both outputs are read while it runs, so a large report cannot fill a pipe.
fn run_in(dir: &Path, args: &[&str]) -> Output {
    let mut child = vegapunk_in(dir)
        .args(args)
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
    let limit = Duration::from_secs(5);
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
    let status = child.wait().expect("reaped");
    assert!(!timed_out, "vegapunk {args:?} did not end within {limit:?}");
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

/// A copy of the JSON value at `pointer`, or null.
fn at(value: &Value, pointer: &str) -> Value {
    value.pointer(pointer).cloned().unwrap_or(Value::Null)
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

fn mkdirs(root: &Path, directories: &[&str]) {
    for directory in directories {
        fs::create_dir_all(root.join(directory)).expect("a directory");
    }
}

fn mkfifo(path: &Path) {
    let status = Command::new("mkfifo")
        .arg(path)
        .status()
        .expect("mkfifo runs");
    assert!(status.success());
}

/// A directory named `acme` inside a temporary directory.
fn acme() -> (tempfile::TempDir, PathBuf) {
    let parent = tempfile::tempdir().expect("a temporary directory");
    let dir = parent.path().join("acme");
    fs::create_dir(&dir).expect("a directory");
    (parent, dir)
}

const MANIFEST: &str = "# Vegapunk project manifest. Format: docs/project.md in the Vegapunk repository.\nschema = 0\n\n[project]\nname = \"acme\"\n";

fn with_manifest(dir: &Path, exclude: &[&str]) {
    let mut manifest = MANIFEST.to_owned();
    if !exclude.is_empty() {
        let paths: Vec<String> = exclude.iter().map(|path| format!("\"{path}\"")).collect();
        manifest.push_str(&format!(
            "\n[detection]\nexclude = [{}]\n",
            paths.join(", ")
        ));
    }
    tree(dir, &[(".vegapunk/project.toml", &manifest)]);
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

/// `vegapunk project --json`, parsed.
fn project_json(dir: &Path) -> Value {
    let output = run_in(dir, &["project", "--json"]);
    assert_success(&output);
    serde_json::from_slice(&output.stdout).expect("JSON")
}

/// `vegapunk project`, as text.
fn project_text(dir: &Path) -> String {
    let output = run_in(dir, &["project"]);
    assert_success(&output);
    text(&output.stdout)
}

/// The repository section of a text report: from `Repository` to the blank
/// line before `Detection`.
fn section(report: &str) -> &str {
    let start = report.find("Repository").expect("a repository section");
    let rest = report.get(start..).unwrap_or_default();
    rest.split("\n\n").next().unwrap_or_default()
}

/// The names of the findings in each category, from a JSON report.
fn names(report: &Value) -> Vec<(String, Vec<String>)> {
    let repository = report
        .pointer("/repository")
        .and_then(Value::as_object)
        .expect("a repository object");
    repository
        .iter()
        .map(|(key, findings)| {
            let names = findings
                .as_array()
                .expect("an array")
                .iter()
                .map(|finding| at(finding, "/name").as_str().unwrap_or_default().to_owned())
                .collect();
            (key.clone(), names)
        })
        .filter(|(_, names): &(String, Vec<String>)| !names.is_empty())
        .collect()
}

/// True if file permissions stop this user, as they do for anyone but root.
fn permissions_apply() -> bool {
    let dir = tempfile::tempdir().unwrap();
    let probe = dir.path().join("probe");
    fs::create_dir(&probe).unwrap();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o333)).unwrap();
    let blocked = fs::read_dir(&probe).is_err();
    fs::set_permissions(&probe, fs::Permissions::from_mode(0o755)).unwrap();
    blocked
}

/// The tree `R` of the spec's acceptance criteria.
fn repository_tree(dir: &Path) {
    tree(
        dir,
        &[
            ("Cargo.toml", "[package]\nname = \"acme\"\n"),
            (".git/HEAD", "ref: refs/heads/main\n"),
            (".github/workflows/ci.yml", ""),
            (".github/workflows/release.yaml", ""),
            (".github/workflows/notes.txt", ""),
            (".github/CODEOWNERS", ""),
            (".gitlab-ci.yml", ""),
            ("crates/web/eslint.config.js", ""),
            (".editorconfig", ""),
            ("AGENTS.md", ""),
            ("crates/web/AGENTS.md", ""),
            ("CLAUDE.md", ""),
            ("README.md", ""),
            ("LICENSE-MIT", ""),
            ("LICENSE-APACHE", ""),
        ],
    );
    mkdirs(dir, &[".cursor/rules", "docs/adr"]);
}

const R_SECTION: &str = "Repository:\n\
    \x20 Version control      Git, branch main         .git\n\
    \x20 CI                   GitHub Actions           .github/workflows/ci.yml, .github/workflows/release.yaml\n\
    \x20                      GitLab CI                .gitlab-ci.yml\n\
    \x20 Code quality         ESLint                   crates/web/eslint.config.js\n\
    \x20                      EditorConfig             .editorconfig\n\
    \x20 Agent instructions   AGENTS.md                AGENTS.md, crates/web/AGENTS.md\n\
    \x20                      Claude Code              CLAUDE.md\n\
    \x20                      Cursor                   .cursor/rules\n\
    \x20 Documents            Architecture decisions   docs/adr\n\
    \x20                      Code owners              .github/CODEOWNERS\n\
    \x20                      License                  LICENSE-APACHE, LICENSE-MIT\n\
    \x20                      README                   README.md\n\
    \x20 Not found:           test configuration";

#[test]
fn dis_01_full_repository() {
    // AC-001, in text.
    let (_parent, dir) = acme();
    repository_tree(&dir);
    let init = run_in(&dir, &["init"]);
    assert_success(&init);
    let init = text(&init.stdout);
    assert_eq!(section(&init), R_SECTION, "{init}");
    assert!(
        init.contains("Layout:    single, detected from Cargo.toml\n"),
        "{init}"
    );
    assert!(init.ends_with("\n\nDetection: complete\n"), "{init}");
    let shown = project_text(&dir);
    assert_eq!(
        init.strip_prefix("Created .vegapunk/project.toml\n\n"),
        Some(shown.as_str())
    );

    // AC-001, in JSON.
    let (_other, json_dir) = acme();
    repository_tree(&json_dir);
    let init = run_in(&json_dir, &["init", "--json"]);
    assert_success(&init);
    let init: Value = serde_json::from_slice(&init.stdout).expect("JSON");
    let project = project_json(&json_dir);
    assert_eq!(init, project);
    let repository = at(&project, "/repository");
    assert_eq!(
        at(&repository, "/version_control"),
        serde_json::json!([{
            "name": "Git",
            "evidence": [".git"],
            "head": { "state": "branch", "branch": "main" }
        }])
    );
    assert_eq!(
        at(&repository, "/ci"),
        serde_json::json!([
            { "name": "GitHub Actions", "evidence": [".github/workflows/ci.yml", ".github/workflows/release.yaml"] },
            { "name": "GitLab CI", "evidence": [".gitlab-ci.yml"] }
        ])
    );
    assert_eq!(
        at(&repository, "/test_configuration"),
        serde_json::json!([])
    );
    assert_eq!(
        names(&project),
        [
            (
                "agent_instructions".to_owned(),
                vec![
                    "AGENTS.md".to_owned(),
                    "Claude Code".to_owned(),
                    "Cursor".to_owned()
                ]
            ),
            (
                "ci".to_owned(),
                vec!["GitHub Actions".to_owned(), "GitLab CI".to_owned()]
            ),
            (
                "code_quality".to_owned(),
                vec!["ESLint".to_owned(), "EditorConfig".to_owned()]
            ),
            (
                "documents".to_owned(),
                vec![
                    "Architecture decisions".to_owned(),
                    "Code owners".to_owned(),
                    "License".to_owned(),
                    "README".to_owned()
                ]
            ),
            ("version_control".to_owned(), vec!["Git".to_owned()]),
        ]
    );
    assert_eq!(at(&project, "/detection/complete"), true);
}

/// The head that `vegapunk project --json` reports for a `.git` set up by
/// `prepare`, and the raw output, to check that nothing of it leaks.
fn head_case(prepare: impl FnOnce(&Path)) -> (Value, String) {
    let (_parent, dir) = acme();
    with_manifest(&dir, &[]);
    mkdirs(&dir, &[".git"]);
    prepare(&dir.join(".git"));
    let output = run_in(&dir, &["project", "--json"]);
    assert_success(&output);
    let raw = text(&output.stdout);
    let value: Value = serde_json::from_str(&raw).expect("JSON");
    assert_eq!(at(&value, "/detection/complete"), true, "{raw}");
    let text_output = run_in(&dir, &["project"]);
    assert_success(&text_output);
    (
        at(&value, "/repository/version_control/0/head"),
        raw + &text(&text_output.stdout),
    )
}

fn head_from(contents: &[u8]) -> (Value, String) {
    let contents = contents.to_vec();
    head_case(move |git| fs::write(git.join("HEAD"), contents).unwrap())
}

#[test]
fn vcs_02_head_cases() {
    // AC-002: contents.
    let sha1 = "0123456789abcdef0123456789abcdef01234567";
    let sha256 = format!("{sha1}0123456789abcdef01234567");
    let unknown = serde_json::json!({ "state": "unknown", "branch": null });
    let detached = serde_json::json!({ "state": "detached", "branch": null });
    assert_eq!(
        head_from(b"ref: refs/heads/feature/x\n").0,
        serde_json::json!({ "state": "branch", "branch": "feature/x" })
    );
    assert_eq!(head_from(format!("{sha1}\n").as_bytes()).0, detached);
    assert_eq!(head_from(format!("{sha256}\n").as_bytes()).0, detached);
    let long = format!("ref: refs/heads/{}\n", "a".repeat(256));
    for (contents, secret) in [
        (sha1.to_uppercase().into_bytes(), ""),
        (b"ref: refs/heads/\n".to_vec(), ""),
        (b"ref: refs/remotes/origin/main\n".to_vec(), "origin"),
        (b"ref: refs/heads/main\r\n".to_vec(), ""),
        (b"ref: refs/heads/a..b\n".to_vec(), "a..b"),
        (b"ref: refs/heads/a@{b\n".to_vec(), "a@{b"),
        (b"ref: refs/heads/a b\n".to_vec(), "a b"),
        (b"ref: refs/heads/a\x1bb\n".to_vec(), "a\\u{1b}b"),
        (b"ref: refs/heads/a.lock\n".to_vec(), "a.lock"),
        (b"ref: refs/heads/-a\n".to_vec(), "-a"),
        (long.into_bytes(), "aaaaaaaaaa"),
        (b"ref: refs/heads/a\xffb\n".to_vec(), "a\u{fffd}b"),
        (
            b"ref: refs/heads/main\nsecond-line\n".to_vec(),
            "second-line",
        ),
        (b"token=SECRET-VALUE-123\n".to_vec(), "SECRET-VALUE-123"),
    ] {
        let (head, raw) = head_from(&contents);
        assert_eq!(head, unknown, "{contents:?}");
        if !secret.is_empty() {
            assert!(!raw.contains(secret), "{secret} leaked:\n{raw}");
        }
        assert!(raw.contains("Git, head unknown"), "{raw}");
    }

    // AC-002: special files.
    let valid = b"ref: refs/heads/main\n";
    assert_eq!(
        head_case(|git| mkdirs(git, &["HEAD"])).0,
        unknown,
        "directory"
    );
    assert_eq!(
        head_case(|git| mkfifo(&git.join("HEAD"))).0,
        unknown,
        "FIFO"
    );
    assert_eq!(
        head_case(|git| {
            fs::write(git.join("real"), valid).unwrap();
            symlink(git.join("real"), git.join("HEAD")).unwrap();
        })
        .0,
        unknown,
        "symbolic link"
    );
    assert_eq!(
        head_case(|git| {
            fs::write(git.join("HEAD"), valid).unwrap();
            fs::hard_link(git.join("HEAD"), git.join("alias")).unwrap();
        })
        .0,
        unknown,
        "hard link"
    );
    assert_eq!(head_from(&[b'a'; 1025]).0, unknown, "too large");
    assert_eq!(head_case(|_| {}).0, unknown, "missing");
    assert_eq!(
        head_case(|git| fs::write(git.join("head"), valid).unwrap()).0,
        unknown,
        "case"
    );
    if permissions_apply() {
        assert_eq!(
            head_case(|git| {
                fs::write(git.join("HEAD"), valid).unwrap();
                fs::set_permissions(git.join("HEAD"), fs::Permissions::from_mode(0o000)).unwrap();
            })
            .0,
            unknown,
            "unreadable"
        );
    }

    // AC-002: `.Git` is not `.git`, and a `.git` file is never read.
    let (_parent, dir) = acme();
    with_manifest(&dir, &[]);
    tree(&dir, &[(".Git/HEAD", "ref: refs/heads/main\n")]);
    assert_eq!(
        at(&project_json(&dir), "/repository/version_control"),
        serde_json::json!([])
    );
    let (_parent, dir) = acme();
    with_manifest(&dir, &[]);
    tree(&dir, &[(".git", "gitdir: /elsewhere/secret-path\n")]);
    let report = project_json(&dir);
    assert_eq!(
        at(&report, "/repository/version_control/0/head"),
        serde_json::json!({ "state": "file", "branch": null })
    );
    let shown = project_text(&dir);
    assert!(shown.contains("Git, .git is a file   .git\n"), "{shown}");
    assert!(!shown.contains("secret-path") && !report.to_string().contains("secret-path"));
}

#[test]
fn dis_03_wrong_places_and_types() {
    // AC-003.
    let (_parent, dir) = acme();
    with_manifest(&dir, &[]);
    tree(
        &dir,
        &[
            ("sub/Jenkinsfile", ""),
            ("sub/README.md", ""),
            ("sub/.gitlab-ci.yml", ""),
            (".github/ci.yml", ""),
            ("workflows/ci.yml", ""),
            ("sub/.github/workflows/ci.yml", ""),
            ("docs/adr", ""),
            (".husky", ""),
            (".github/workflows/.yml", ""),
            ("jest.config.js.bak", ""),
            ("eslint.config.js.example", ""),
            ("README.md.orig", ""),
        ],
    );
    mkdirs(&dir, &["LICENSE"]);
    assert_eq!(
        names(&project_json(&dir)),
        Vec::<(String, Vec<String>)>::new()
    );
    assert_eq!(section(&project_text(&dir)), "Repository: nothing found");
}

#[test]
fn dis_03_links_are_not_followed() {
    // AC-004. The linked `.git` holds a FIFO as its HEAD: following the link
    // and reading it would hang, which `run_in` turns into a failure.
    let outside = tempfile::tempdir().unwrap();
    tree(
        outside.path(),
        &[
            ("github/workflows/ci.yml", ""),
            ("workflows/ci.yml", ""),
            ("README.md", ""),
            ("AGENTS.md", ""),
        ],
    );
    mkdirs(outside.path(), &["git", "adr"]);
    mkfifo(&outside.path().join("git/HEAD"));
    let before = fs::read_dir(outside.path()).unwrap().count();
    let (_parent, dir) = acme();
    with_manifest(&dir, &[]);
    let link = |target: &str, at: &str| symlink(outside.path().join(target), dir.join(at)).unwrap();
    link("github", ".github");
    link("git", ".git");
    link("README.md", "README.md");
    link("AGENTS.md", "AGENTS.md");
    mkdirs(&dir, &["docs"]);
    link("adr", "docs/adr");
    assert_eq!(
        names(&project_json(&dir)),
        Vec::<(String, Vec<String>)>::new()
    );
    assert_eq!(fs::read_dir(outside.path()).unwrap().count(), before);
    // A real `.github` whose `workflows` is a link.
    let (_parent, other) = acme();
    with_manifest(&other, &[]);
    mkdirs(&other, &[".github"]);
    symlink(
        outside.path().join("workflows"),
        other.join(".github/workflows"),
    )
    .unwrap();
    assert_eq!(
        names(&project_json(&other)),
        Vec::<(String, Vec<String>)>::new()
    );
}

#[test]
fn dis_05_hidden_directories_stay_unwalked() {
    // AC-005.
    let (_parent, dir) = acme();
    with_manifest(&dir, &[]);
    tree(
        &dir,
        &[
            (".config/jest.config.js", ""),
            (".github/ISSUE_TEMPLATE/AGENTS.md", ""),
            (".git/AGENTS.md", ""),
            (".git/hooks/pre-commit", ""),
            (".vscode/settings.json", ""),
        ],
    );
    let only_git = vec![("version_control".to_owned(), vec!["Git".to_owned()])];
    assert_eq!(names(&project_json(&dir)), only_git);
    if permissions_apply() {
        let unreadable = [".github/ISSUE_TEMPLATE", ".git/hooks"];
        for path in unreadable {
            fs::set_permissions(dir.join(path), fs::Permissions::from_mode(0o000)).unwrap();
        }
        let report = project_json(&dir);
        for path in unreadable {
            fs::set_permissions(dir.join(path), fs::Permissions::from_mode(0o755)).unwrap();
        }
        // Listing them would have failed, so complete shows they never were.
        assert_eq!(at(&report, "/detection/complete"), true, "{report}");
        assert_eq!(names(&report), only_git);
    }
    mkfifo(&dir.join("AGENTS.md"));
    assert_eq!(names(&project_json(&dir)), only_git);
}

#[test]
fn dis_05_exclusions() {
    // AC-006.
    let removed = |exclude: &[&str]| -> Vec<(String, Vec<String>)> {
        let (_parent, dir) = acme();
        repository_tree(&dir);
        with_manifest(&dir, exclude);
        names(&project_json(&dir))
    };
    let all = removed(&[]);
    let without = |category: &str, name: &str| -> Vec<(String, Vec<String>)> {
        all.iter()
            .map(|(key, names)| {
                let names = names
                    .iter()
                    .filter(|other| !(key == category && *other == name))
                    .cloned()
                    .collect();
                (key.clone(), names)
            })
            .collect()
    };
    let github = without("ci", "GitHub Actions");
    let github: Vec<_> = github
        .into_iter()
        .map(|(key, names)| {
            let names = names
                .into_iter()
                .filter(|name| !(key == "documents" && name == "Code owners"))
                .collect();
            (key, names)
        })
        .collect();
    assert_eq!(removed(&[".github"]), github);
    assert_eq!(removed(&["crates/web"]), without("code_quality", "ESLint"));
    assert_eq!(
        removed(&["docs"]),
        without("documents", "Architecture decisions")
    );
    assert_eq!(
        removed(&["docs/adr"]),
        without("documents", "Architecture decisions")
    );
    assert_eq!(
        removed(&[".cursor/rules"]),
        without("agent_instructions", "Cursor")
    );
    // `crates/web/AGENTS.md` leaves the evidence; the root one stays.
    let (_parent, dir) = acme();
    repository_tree(&dir);
    with_manifest(&dir, &["crates/web"]);
    assert_eq!(
        at(
            &project_json(&dir),
            "/repository/agent_instructions/0/evidence"
        ),
        serde_json::json!(["AGENTS.md"])
    );
}

#[test]
fn s003_det_01_discovery_gap() {
    // AC-007.
    if !permissions_apply() {
        eprintln!("skipped: permissions do not stop this user (root?)");
        return;
    }
    let (_parent, dir) = acme();
    repository_tree(&dir);
    with_manifest(&dir, &[]);
    let workflows = dir.join(".github/workflows");
    fs::set_permissions(&workflows, fs::Permissions::from_mode(0o000)).unwrap();
    let shown = project_text(&dir);
    let report = project_json(&dir);
    fs::set_permissions(&workflows, fs::Permissions::from_mode(0o755)).unwrap();
    assert!(
        shown.contains("Layout:    single, detected from Cargo.toml\n"),
        "{shown}"
    );
    assert!(!shown.contains("GitHub Actions"), "{shown}");
    assert!(
        shown.contains("  Not found:           test configuration (detection is incomplete)\n"),
        "{shown}"
    );
    assert!(
        shown.ends_with("Detection: incomplete\n  could not read: .github/workflows\n"),
        "{shown}"
    );
    assert_eq!(at(&report, "/detection/complete"), false);
    assert_eq!(at(&report, "/layout/value"), "single");
    // `init` proceeds in a copy without a manifest.
    let (_parent, fresh) = acme();
    repository_tree(&fresh);
    let workflows = fresh.join(".github/workflows");
    fs::set_permissions(&workflows, fs::Permissions::from_mode(0o000)).unwrap();
    let init = run_in(&fresh, &["init"]);
    fs::set_permissions(&workflows, fs::Permissions::from_mode(0o755)).unwrap();
    assert_success(&init);
    assert!(fresh.join(".vegapunk/project.toml").is_file());

    // Any other unreadable directory still leaves the layout undecided.
    let (_parent, dir) = acme();
    repository_tree(&dir);
    with_manifest(&dir, &[]);
    let web = dir.join("crates/web");
    fs::set_permissions(&web, fs::Permissions::from_mode(0o000)).unwrap();
    let report = project_json(&dir);
    fs::set_permissions(&web, fs::Permissions::from_mode(0o755)).unwrap();
    assert_eq!(at(&report, "/layout/undecided"), "incomplete", "{report}");
}

#[test]
fn dis_05_budget() {
    // AC-008, past the hidden limit; the paired fixtures at the walk's budget
    // are `dis_05_hidden_budget_is_separate` in `src/files.rs`, with a small
    // budget.
    let (_parent, dir) = acme();
    with_manifest(&dir, &[]);
    tree(
        &dir,
        &[
            ("Cargo.toml", "[package]\nname = \"acme\"\n"),
            ("z/go.mod", ""),
        ],
    );
    mkdirs(&dir, &[".github/workflows"]);
    for number in 0..1_001 {
        fs::write(dir.join(format!(".github/workflows/{number}.yml")), "").unwrap();
    }
    let report = project_json(&dir);
    assert_eq!(at(&report, "/detection/complete"), false);
    assert_eq!(
        at(&report, "/detection/gaps"),
        serde_json::json!([{ "kind": "entry_limit", "path": ".github/workflows" }])
    );
    // Two project directories: undecided for that reason, not because of the
    // discovery gap (003-DET-01).
    assert_eq!(at(&report, "/layout/undecided"), "several_projects");
    assert_eq!(at(&report, "/components/1/path"), "z", "the walk went on");
    let shown = project_text(&dir);
    assert!(
        shown.contains("  stopped at 1,000 entries in: .github/workflows\n"),
        "{shown}"
    );
}

#[test]
fn rep_01_nothing_found() {
    // AC-010.
    let (_parent, dir) = acme();
    let init = run_in(&dir, &["init"]);
    assert_success(&init);
    assert!(text(&init.stdout).contains("\n\nRepository: nothing found\n\nDetection: complete\n"));
    let report = project_json(&dir);
    for key in [
        "version_control",
        "ci",
        "test_configuration",
        "code_quality",
        "agent_instructions",
        "documents",
    ] {
        assert_eq!(
            at(&report, &format!("/repository/{key}")),
            serde_json::json!([]),
            "{key}"
        );
    }
}

#[test]
fn rep_01_shortening_and_documents() {
    // AC-011.
    let (_parent, dir) = acme();
    with_manifest(&dir, &[]);
    for name in ["a", "b", "c", "d", "e"] {
        tree(&dir, &[(&format!(".github/workflows/{name}.yml"), "")]);
    }
    tree(
        &dir,
        &[
            ("readme.md", ""),
            ("README.rst", ""),
            ("docs/README.md", ""),
            ("License.txt", ""),
        ],
    );
    let shown = project_text(&dir);
    assert!(
        shown.contains(
            "GitHub Actions   .github/workflows/a.yml, .github/workflows/b.yml, .github/workflows/c.yml (+2 more)\n"
        ),
        "{shown}"
    );
    let report = project_json(&dir);
    assert_eq!(
        at(&report, "/repository/ci/0/evidence")
            .as_array()
            .map(Vec::len),
        Some(5)
    );
    assert_eq!(
        at(&report, "/repository/documents"),
        serde_json::json!([
            { "name": "License", "evidence": ["License.txt"] },
            { "name": "README", "evidence": ["README.rst", "docs/README.md", "readme.md"] }
        ])
    );
}

#[test]
fn rep_03_hostile_names() {
    // AC-012. APFS refuses names that are not valid UTF-8, so that part runs
    // on Linux only, as Spec 001's `fs_02_non_utf8_names_...` does.
    let (_parent, dir) = acme();
    with_manifest(&dir, &[]);
    let workflows = dir.join(".github/workflows");
    mkdirs(&dir, &[".github/workflows"]);
    let mut names: Vec<&[u8]> = vec![b"a\tb.yml", "b\u{202e}c.yml".as_bytes()];
    let mut shown_names = vec![
        ".github/workflows/a\\tb.yml",
        ".github/workflows/b\\u{202e}c.yml",
    ];
    let mut json_names = vec![
        ".github/workflows/a\tb.yml",
        ".github/workflows/b\u{202e}c.yml",
    ];
    if cfg!(target_os = "linux") {
        names.push(b"c\xffd.yml");
        shown_names.push(".github/workflows/c\u{fffd}d.yml");
        json_names.push(".github/workflows/c\u{fffd}d.yml");
    }
    for name in names {
        fs::write(workflows.join(OsStr::from_bytes(name)), "").unwrap();
    }
    let output = run_in(&dir, &["project"]);
    assert_success(&output);
    let shown = text(&output.stdout);
    assert!(shown.contains(&shown_names.join(", ")), "{shown}");
    let raw = run_in(&dir, &["project", "--json"]);
    assert_success(&raw);
    let raw_text = text(&raw.stdout);
    for (output, kind) in [(&shown, "text"), (&raw_text, "JSON")] {
        let fields: String = output.chars().filter(|c| *c != '\n').collect();
        assert!(
            !fields
                .chars()
                .any(|c| c.is_control() || ('\u{202a}'..='\u{202e}').contains(&c)),
            "raw character in {kind}: {output:?}"
        );
    }
    let report: Value = serde_json::from_str(&raw_text).expect("JSON");
    assert_eq!(
        at(&report, "/repository/ci/0/evidence"),
        serde_json::json!(json_names)
    );
}

#[test]
fn dis_02_nothing_runs() {
    // AC-013: each script would leave a file named `executed` if it ran. The
    // lint that bans starting processes and the test that keeps them out of
    // `src/files.rs` are the static guarantees.
    let (_parent, dir) = acme();
    let trace = "#!/bin/sh\ntouch \"$(dirname \"$0\")/executed\"\n";
    tree(
        &dir,
        &[
            (".git/HEAD", "ref: refs/heads/main\n"),
            (".git/hooks/post-checkout", trace),
            (".husky/pre-commit", trace),
            (
                "package.json",
                "{\"scripts\": {\"prepare\": \"touch executed\", \"test\": \"touch executed\"}}",
            ),
        ],
    );
    for script in [".git/hooks/post-checkout", ".husky/pre-commit"] {
        fs::set_permissions(dir.join(script), fs::Permissions::from_mode(0o755)).unwrap();
    }
    assert_success(&run_in(&dir, &["init"]));
    assert_success(&run_in(&dir, &["project"]));
    assert_success(&run_in(&dir, &["project", "--json"]));
    for place in [".", ".git/hooks", ".husky"] {
        assert!(!dir.join(place).join("executed").exists(), "{place}");
    }
}

#[test]
fn rep_03_bidirectional_names_are_refused() {
    // 003-REP-03: a name or a path with a bidirectional formatting character
    // never enters a manifest, a suggested command, or an edit by hand.
    let usage_error = |output: &Output| {
        assert_eq!(output.status.code(), Some(2), "{}", text(&output.stderr));
        let stderr = text(&output.stderr);
        assert!(!stderr.contains('\u{202e}'), "{stderr:?}");
        assert!(
            stderr.contains("bidirectional formatting character"),
            "{stderr}"
        );
    };
    let (_parent, dir) = acme();
    tree(
        &dir,
        &[
            ("Cargo.toml", "[package]\n"),
            ("tests/fixtures/app/package.json", "{}"),
        ],
    );
    usage_error(&run_in(&dir, &["init", "--name", "a\u{202e}b"]));
    usage_error(&run_in(&dir, &["init", "--exclude", "tests\u{202e}"]));
    assert!(!dir.join(".vegapunk").exists());
    with_manifest(&dir, &[]);
    usage_error(&run_in(
        &dir,
        &["config", "add", "exclude", "tests\u{202e}"],
    ));
    // A directory name with one cannot be the default project name.
    let parent = tempfile::tempdir().unwrap();
    let named = parent.path().join("a\u{202e}b");
    fs::create_dir(&named).unwrap();
    usage_error(&run_in(&named, &["init"]));
}
