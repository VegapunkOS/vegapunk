//! Black-box tests of `vegapunk init --interactive` and the suggested
//! exclusions (Spec 004).
//!
//! Every test name starts with the ID of the requirement it verifies, for
//! example `int_04_...` verifies 004-INT-04. Fixtures are built in temporary
//! directories, never committed. Every invocation starts from an empty
//! environment, and every child has a time limit.

// These tests build directory trees and start the binary under test; the bans
// on file access and processes (clippy.toml) apply to Vegapunk itself.
#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use std::fs;
use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Output, Stdio};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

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

/// A pipe drained by a thread into a buffer the test can watch.
fn drain(mut pipe: impl Read + Send + 'static) -> (Arc<Mutex<Vec<u8>>>, JoinHandle<()>) {
    let bytes = Arc::new(Mutex::new(Vec::new()));
    let sink = Arc::clone(&bytes);
    let reader = std::thread::spawn(move || {
        let mut chunk = [0; 4096];
        while let Ok(count) = pipe.read(&mut chunk) {
            if count == 0 {
                break;
            }
            sink.lock()
                .expect("a buffer")
                .extend_from_slice(chunk.get(..count).unwrap_or_default());
        }
    });
    (bytes, reader)
}

/// A running `vegapunk` whose standard output and standard error are
/// drained while it runs.
struct Running {
    child: Child,
    stdout: (Arc<Mutex<Vec<u8>>>, JoinHandle<()>),
    stderr: (Arc<Mutex<Vec<u8>>>, JoinHandle<()>),
}

impl Running {
    fn start(dir: &Path, args: &[&str]) -> Self {
        let mut child = vegapunk_in(dir)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("the binary should start");
        let stdout = drain(child.stdout.take().expect("a stdout pipe"));
        let stderr = drain(child.stderr.take().expect("a stderr pipe"));
        Self {
            child,
            stdout,
            stderr,
        }
    }

    /// Writes `bytes` to the child's standard input, keeping it open.
    fn write(&mut self, bytes: &[u8]) {
        let stdin = self.child.stdin.as_mut().expect("a stdin pipe");
        // The child may have stopped reading; its exit status tells.
        let _ = stdin.write_all(bytes).and_then(|()| stdin.flush());
    }

    /// Closes the child's standard input.
    fn close(&mut self) {
        drop(self.child.stdin.take());
    }

    /// Waits until standard error contains `needle`.
    fn wait_for(&self, needle: &str) {
        let start = Instant::now();
        loop {
            let shown = text(&self.stderr.0.lock().expect("a buffer"));
            if shown.contains(needle) {
                return;
            }
            assert!(start.elapsed() < LIMIT, "never showed {needle:?}: {shown}");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Waits for the child to end, killing it after the time limit.
    fn finish(mut self) -> (Output, bool) {
        let start = Instant::now();
        let timed_out = loop {
            if self.child.try_wait().expect("waitable").is_some() {
                break false;
            }
            if start.elapsed() > LIMIT {
                self.child.kill().expect("killable");
                break true;
            }
            std::thread::sleep(Duration::from_millis(10));
        };
        self.close();
        let status = self.child.wait().expect("reaped");
        self.stdout.1.join().expect("a reader thread");
        self.stderr.1.join().expect("a reader thread");
        let collect = |bytes: &Arc<Mutex<Vec<u8>>>| bytes.lock().expect("a buffer").clone();
        let output = Output {
            status,
            stdout: collect(&self.stdout.0),
            stderr: collect(&self.stderr.0),
        };
        (output, timed_out)
    }
}

/// Runs the binary in `dir` with `input` on its standard input, then closes it.
fn run_with(dir: &Path, args: &[&str], input: &[u8]) -> Output {
    let mut running = Running::start(dir, args);
    running.write(input);
    running.close();
    let (output, timed_out) = running.finish();
    assert!(!timed_out, "vegapunk {args:?} did not end within {LIMIT:?}");
    output
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

fn code(status: ExitStatus) -> Option<i32> {
    status.code()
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

/// `M`: `api` (Rust), `examples/demo` and `web` (Node.js), in `shop`.
fn m() -> (tempfile::TempDir, PathBuf) {
    let (parent, dir) = named_dir("shop");
    tree(
        &dir,
        &[
            ("api/Cargo.toml", "[package]\n"),
            ("web/package.json", "{}"),
            ("examples/demo/package.json", "{}"),
        ],
    );
    (parent, dir)
}

fn manifest(dir: &Path) -> String {
    fs::read_to_string(dir.join(".vegapunk/project.toml")).expect("a manifest")
}

fn assert_nothing_created(dir: &Path) {
    assert!(
        !dir.join(".vegapunk").exists(),
        ".vegapunk was created in {}",
        dir.display()
    );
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

/// The transcript of AC-001, as `docs/cli.md` shows it.
const M_TRANSCRIPT: &str = "Project name [shop]: \
Projects were found in more than one directory, and no workspace file declares them:\n\
\x20 1  api             Rust      api/Cargo.toml\n\
\x20 2  examples/demo   Node.js   examples/demo/package.json\n\
\x20 3  web             Node.js   web/package.json\n\
Which of these directories are not part of the project, such as examples or test fixtures?\n\
Suggested by their names: 2\n\
Numbers separated by spaces, or nothing for none: \
Projects were found in more than one directory, and no workspace file declares them:\n\
\x20 api   Rust      api/Cargo.toml\n\
\x20 web   Node.js   web/package.json\n\
Is this one project or a monorepo?\n\
\x20 1  single     one project\n\
\x20 2  monorepo   several projects in one repository\n\
Answer with a number or a name: \
Same as: vegapunk init --layout monorepo --name='shop' --exclude='examples/demo'\n";

#[test]
fn int_01_full_interview() {
    let (_parent, dir) = m();
    let output = run_with(&dir, &["init", "--interactive"], b"\n2\nmonorepo\n");
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    assert_eq!(text(&output.stderr), M_TRANSCRIPT);

    // The equivalent command, in another copy of `M`, gives the same result.
    let (_other_parent, other) = m();
    let replay = run_with(
        &other,
        &[
            "init",
            "--layout",
            "monorepo",
            "--name=shop",
            "--exclude=examples/demo",
        ],
        b"",
    );
    assert_eq!(code(replay.status), Some(0));
    assert_eq!(manifest(&dir), manifest(&other));
    assert_eq!(text(&output.stdout), text(&replay.stdout));
    assert!(
        manifest(&dir)
            .contains("layout = \"monorepo\"\n\n[detection]\nexclude = [\"examples/demo\"]\n")
    );
}

#[test]
fn s004_doc_01_cli_doc_shows_the_transcript() {
    let doc = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/cli.md"))
        .expect("docs/cli.md");
    let block = doc
        .split_once("so each prompt is followed directly by what comes next:\n\n```\n")
        .and_then(|(_, rest)| rest.split_once("```\n"))
        .map(|(block, _)| block);
    assert_eq!(block, Some(M_TRANSCRIPT));
}

#[test]
fn s004_doc_01_readme_shows_the_interview() {
    let (_parent, dir) = named_dir("acme");
    tree(
        &dir,
        &[
            ("package.json", "{\"name\":\"acme\"}\n"),
            (
                "tests/fixtures/legacy/Cargo.toml",
                "[package]\nname = \"legacy\"\n",
            ),
        ],
    );
    let output = run_with(&dir, &["init", "--interactive"], b"acme\n1\n");
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    // As a terminal shows it: each answer echoed after its prompt.
    let shown = text(&output.stderr)
        .replacen("Project name [acme]: ", "Project name [acme]: acme\n", 1)
        .replacen(
            "Numbers separated by spaces, or nothing for none: ",
            "Numbers separated by spaces, or nothing for none: 1\n",
            1,
        );
    let created = text(&output.stdout);
    let first = created.lines().next().unwrap_or_default();
    let session = format!("```console\n$ vegapunk init --interactive\n{shown}{first}\n```\n");
    let readme = fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("README.md"))
        .expect("README.md");
    assert!(readme.contains(&session), "README.md lacks:\n{session}");
}

#[test]
fn int_05_layout_settled_by_exclusions() {
    let (_parent, dir) = m();
    let output = run_with(&dir, &["init", "--interactive"], b"\n2 3\n");
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    let stderr = text(&output.stderr);
    assert!(!stderr.contains("Is this one project"), "{stderr}");
    assert!(
        stderr.ends_with(
            "Numbers separated by spaces, or nothing for none: \
             Same as: vegapunk init --name='shop' --exclude='examples/demo' --exclude='web'\n"
        ),
        "{stderr}"
    );
    let manifest = manifest(&dir);
    assert!(!manifest.contains("layout"), "{manifest}");
    assert!(
        manifest.contains("exclude = [\"examples/demo\", \"web\"]"),
        "{manifest}"
    );
    assert!(text(&output.stdout).contains("Layout:    single, detected from api/Cargo.toml\n"));
}

#[test]
fn int_03_only_the_name() {
    let single = || {
        let (parent, dir) = named_dir("tool-dir");
        tree(&dir, &[("Cargo.toml", "[package]\n")]);
        (parent, dir)
    };

    let (_first, dir) = single();
    let output = run_with(&dir, &["init", "--interactive"], b"tool\n");
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    assert_eq!(
        text(&output.stderr),
        "Project name [tool-dir]: Same as: vegapunk init --name='tool'\n"
    );
    assert!(manifest(&dir).contains("name = \"tool\"\n"));

    let (_second, dir) = single();
    let output = run_with(&dir, &["init", "--interactive", "--name", "tool"], b"");
    assert_eq!(code(output.status), Some(0));
    assert_eq!(text(&output.stderr), "");
    let (_third, plain) = single();
    let expected = run_with(&plain, &["init", "--name", "tool"], b"");
    assert_eq!(text(&output.stdout), text(&expected.stdout));
    assert_eq!(manifest(&dir), manifest(&plain));

    let (_fourth, dir) = single();
    let output = run_with(
        &dir,
        &["init", "--interactive", "--json", "--layout", "single"],
        b"\n",
    );
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    assert_eq!(
        text(&output.stderr),
        "Project name [tool-dir]: Same as: vegapunk init --layout single --name='tool-dir' --json\n"
    );
    let report: serde_json::Value =
        serde_json::from_slice(&output.stdout).expect("a JSON report on standard output");
    assert_eq!(
        report.pointer("/project/name"),
        Some(&serde_json::json!("tool-dir"))
    );
}

#[test]
fn int_04_not_asked_when_nothing_needs_deciding() {
    // `--layout` given: the excluded directories are not asked.
    let (_parent, dir) = m();
    let output = run_with(
        &dir,
        &["init", "--interactive", "--layout", "monorepo"],
        b"\n",
    );
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    assert_eq!(
        text(&output.stderr),
        "Project name [shop]: Same as: vegapunk init --layout monorepo --name='shop'\n"
    );

    // A layout detection settles, with excludable directories: not asked either.
    let (_parent, dir) = named_dir("ws");
    tree(
        &dir,
        &[
            ("Cargo.toml", "[workspace]\nmembers = [\"crates/*\"]\n"),
            ("crates/a/Cargo.toml", "[package]\n"),
            ("crates/b/Cargo.toml", "[package]\n"),
        ],
    );
    let output = run_with(&dir, &["init", "--interactive"], b"\n");
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    assert_eq!(
        text(&output.stderr),
        "Project name [ws]: Same as: vegapunk init --name='ws'\n"
    );
}

#[test]
fn int_04_no_excludable_directory_skips_the_question() {
    if !permissions_apply() {
        return;
    }
    let (_parent, dir) = named_dir("acme");
    tree(&dir, &[("Cargo.toml", "[package]\n")]);
    let secret = dir.join("secret");
    fs::create_dir(&secret).expect("a directory");
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).expect("chmod");
    let output = run_with(&dir, &["init", "--interactive"], b"\nsingle\n");
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o755)).expect("chmod back");
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    assert_eq!(
        text(&output.stderr),
        "Project name [acme]: \
         Detection is incomplete, so a project or a workspace file could be missing:\n\
         \x20 could not read: secret\n\
         Found so far:\n\
         \x20 .   Rust   Cargo.toml\n\
         Is this one project or a monorepo?\n\
         \x20 1  single     one project\n\
         \x20 2  monorepo   several projects in one repository\n\
         Answer with a number or a name: \
         Same as: vegapunk init --layout single --name='acme'\n"
    );
}

#[test]
fn int_06_invalid_answers() {
    // A name with U+202E, then a valid one.
    let (_parent, dir) = m();
    let output = run_with(
        &dir,
        &["init", "--interactive"],
        "a\u{202e}b\nshop\n2\nmonorepo\n".as_bytes(),
    );
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    let stderr = text(&output.stderr);
    assert!(
        stderr.starts_with(
            "Project name [shop]: Invalid answer: \"a\\u{202e}b\" cannot be the project name: \
             it contains a bidirectional formatting character\n\
             Project name [shop]: Projects were found"
        ),
        "{stderr}"
    );
    assert!(!stderr.contains('\u{202e}'));

    // Three invalid answers for the excluded directories.
    let (_parent, dir) = m();
    let output = run_with(&dir, &["init", "--interactive"], b"\n9\nx\n1 4\n");
    assert_eq!(code(output.status), Some(2));
    let stderr = text(&output.stderr);
    assert_eq!(stderr.matches("Projects were found").count(), 1, "{stderr}");
    assert!(
        stderr.ends_with(
            "Numbers separated by spaces, or nothing for none: \
             Invalid answer: \"9\" is not one of the numbers shown\n\
             Numbers separated by spaces, or nothing for none: \
             Invalid answer: \"x\" is not one of the numbers shown\n\
             Numbers separated by spaces, or nothing for none: \
             Invalid answer: \"4\" is not one of the numbers shown\n\
             error: no valid answer for the excluded directories after 3 attempts\n"
        ),
        "{stderr}"
    );
    assert_nothing_created(&dir);

    // Two invalid answers for the layout, then a valid one.
    let (_parent, dir) = m();
    let output = run_with(&dir, &["init", "--interactive"], b"\n\n3\nboth\nsingle\n");
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    let stderr = text(&output.stderr);
    assert!(
        stderr.contains(
            "Answer with a number or a name: \
             Invalid answer: \"3\" is not 1, 2, single, or monorepo\n\
             Answer with a number or a name: \
             Invalid answer: \"both\" is not 1, 2, single, or monorepo\n\
             Answer with a number or a name: Same as: vegapunk init --layout single --name='shop'\n"
        ),
        "{stderr}"
    );
    assert_eq!(stderr.matches("Projects were found").count(), 1, "{stderr}");
    assert!(manifest(&dir).contains("layout = \"single\"\n"));

    // Line endings of `\r\n`.
    let (_parent, dir) = m();
    let output = run_with(&dir, &["init", "--interactive"], b"\r\n2\r\nmonorepo\r\n");
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    assert_eq!(text(&output.stderr), M_TRANSCRIPT);
}

#[test]
fn int_06_ended_long_and_killed() {
    // Input that ends after the name.
    let (_parent, dir) = m();
    let output = run_with(&dir, &["init", "--interactive"], b"\n");
    assert_eq!(code(output.status), Some(2));
    assert!(
        text(&output.stderr)
            .ends_with("error: standard input ended with no answer for the excluded directories\n")
    );
    assert_nothing_created(&dir);

    // A 4,097-byte answer.
    let (_parent, dir) = m();
    let long = format!("{}\n", "x".repeat(4097));
    let output = run_with(&dir, &["init", "--interactive"], long.as_bytes());
    assert_eq!(code(output.status), Some(2));
    assert!(text(&output.stderr).ends_with("error: an answer is longer than 4,096 bytes\n"));
    assert_nothing_created(&dir);

    // 4,097 bytes without a line ending, through a pipe kept open.
    let (_parent, dir) = m();
    let mut running = Running::start(&dir, &["init", "--interactive"]);
    running.write("x".repeat(4097).as_bytes());
    let (output, timed_out) = running.finish();
    assert!(!timed_out, "init waited for more input");
    assert_eq!(code(output.status), Some(2));
    assert_nothing_created(&dir);

    // An answer that is not valid UTF-8, then a valid one.
    let (_parent, dir) = named_dir("tool-dir");
    tree(&dir, &[("Cargo.toml", "[package]\n")]);
    let output = run_with(&dir, &["init", "--interactive"], b"\xff\ntool\n");
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    assert_eq!(
        text(&output.stderr),
        "Project name [tool-dir]: Invalid answer: it is not valid UTF-8\n\
         Project name [tool-dir]: Same as: vegapunk init --name='tool'\n"
    );

    // Killed while it waits for an answer.
    let (_parent, dir) = m();
    let mut running = Running::start(&dir, &["init", "--interactive"]);
    running.wait_for("Project name [shop]: ");
    running.child.kill().expect("killable");
    let _ = running.finish();
    assert_nothing_created(&dir);
}

#[test]
fn int_02_checks_before_questions() {
    let long: Vec<String> = (0..300)
        .map(|index| format!("--exclude={index:03}{}", "x".repeat(240)))
        .collect();
    let long: Vec<&str> = long.iter().map(String::as_str).collect();
    let cases: Vec<(Vec<&str>, i32)> = vec![(vec!["--exclude", "/a"], 2), (long, 2)];
    for (args, expected) in cases {
        let (_parent, dir) = m();
        let plain = run_with(&dir, &[&["init"], args.as_slice()].concat(), b"");
        let asked = run_with(
            &dir,
            &[&["init", "--interactive"], args.as_slice()].concat(),
            b"\n1\nsingle\n",
        );
        assert_eq!(code(plain.status), Some(expected));
        assert_eq!(code(asked.status), Some(expected));
        assert_eq!(text(&asked.stderr), text(&plain.stderr));
        assert!(!text(&asked.stderr).contains("Project name"));
        assert_nothing_created(&dir);
    }

    let (_parent, dir) = m();
    fs::create_dir(dir.join(".vegapunk")).expect("a directory");
    let plain = run_with(&dir, &["init"], b"");
    let asked = run_with(&dir, &["init", "--interactive"], b"\n1\nsingle\n");
    assert_eq!(code(asked.status), Some(3));
    assert_eq!(text(&asked.stderr), text(&plain.stderr));

    if permissions_apply() {
        let (_parent, dir) = m();
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o300)).expect("chmod");
        let plain = run_with(&dir, &["init"], b"");
        let asked = run_with(&dir, &["init", "--interactive"], b"\n1\nsingle\n");
        fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).expect("chmod back");
        assert_eq!(code(asked.status), Some(3));
        assert_eq!(text(&asked.stderr), text(&plain.stderr));
        assert_nothing_created(&dir);
    }
}

#[test]
fn sug_02_without_the_option() {
    let (_parent, dir) = m();
    let output = run_with(&dir, &["init"], b"\n2\nmonorepo\n");
    assert_eq!(code(output.status), Some(2));
    assert!(
        text(&output.stderr).ends_with(
            "\x20 vegapunk init --exclude <directory>\n\
             By their names, these may be examples or test fixtures: examples/demo\n\
             Or answer one question at a time:\n\
             \x20 vegapunk init --interactive\n"
        ),
        "{}",
        text(&output.stderr)
    );
    assert_nothing_created(&dir);
}

#[test]
fn sug_01_suggestions() {
    let (_parent, dir) = named_dir("acme");
    tree(
        &dir,
        &[
            ("package.json", "{}"),
            ("Tests/Fixtures/app/package.json", "{}"),
            ("third_party/lib/Cargo.toml", "[package]\n"),
            ("packages/demo/package.json", "{}"),
            ("examples-extra/package.json", "{}"),
            ("src/package.json", "{}"),
        ],
    );
    let output = run_with(&dir, &["init"], b"");
    assert_eq!(code(output.status), Some(2));
    assert!(
        text(&output.stderr).contains(
            "\nBy their names, these may be examples or test fixtures: \
             Tests/Fixtures/app, packages/demo, third_party/lib\n"
        ),
        "{}",
        text(&output.stderr)
    );

    // A suggestion is never applied without an answer.
    let output = run_with(&dir, &["init", "--interactive"], b"\n\nmonorepo\n");
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    assert!(text(&output.stderr).contains("\nSuggested by their names: 1 3 5\n"));
    assert!(!manifest(&dir).contains("exclude"));
}

#[test]
fn int_08_hostile_directory_names() {
    let (_parent, dir) = named_dir("acme");
    let long = format!("tests/{}", "y".repeat(250));
    tree(
        &dir,
        &[
            ("api/Cargo.toml", "[package]\n"),
            ("web/package.json", "{}"),
            ("ex\tamples/demo/package.json", "{}"),
            ("tests/a\u{202e}b/package.json", "{}"),
            (&format!("{long}/package.json"), "{}"),
        ],
    );
    if cfg!(target_os = "linux") {
        use std::os::unix::ffi::OsStrExt;
        let invalid = dir.join("tests").join(std::ffi::OsStr::from_bytes(b"\xff"));
        fs::create_dir_all(&invalid).expect("a directory with a non-UTF-8 name");
        fs::write(invalid.join("package.json"), "{}").expect("a file");
    }
    let output = run_with(&dir, &["init", "--interactive"], b"\n\nmonorepo\n");
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    let stderr = text(&output.stderr);
    assert!(stderr.contains("\n\x20 1  api "), "{stderr}");
    assert!(stderr.contains("\n\x20 2  web "), "{stderr}");
    assert!(stderr.contains("\n\x20    ex\\tamples/demo "), "{stderr}");
    assert!(stderr.contains("\n\x20    tests/a\\u{202e}b "), "{stderr}");
    assert!(stderr.contains(&format!("\n\x20    {long} ")), "{stderr}");
    assert!(!stderr.contains("Suggested by their names"), "{stderr}");
    assert!(
        !stderr.contains('\t') && !stderr.contains('\u{202e}'),
        "{stderr}"
    );
    if cfg!(target_os = "linux") {
        assert!(stderr.contains("\n\x20    tests/\u{fffd} "), "{stderr}");
    }
}

#[test]
fn int_04_incomplete_detection() {
    if !permissions_apply() {
        return;
    }
    let (_parent, dir) = named_dir("acme");
    tree(
        &dir,
        &[
            ("api/Cargo.toml", "[package]\n"),
            ("web/package.json", "{}"),
        ],
    );
    let secret = dir.join("secret");
    fs::create_dir(&secret).expect("a directory");
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).expect("chmod");
    let output = run_with(&dir, &["init", "--interactive"], b"\n1\nmonorepo\n");
    fs::set_permissions(&secret, fs::Permissions::from_mode(0o755)).expect("chmod back");
    assert_eq!(code(output.status), Some(0), "{}", text(&output.stderr));
    let stderr = text(&output.stderr);
    assert!(
        stderr.starts_with(
            "Project name [acme]: \
             Detection is incomplete, so a project or a workspace file could be missing:\n\
             \x20 could not read: secret\n\
             Found so far:\n\
             \x20 1  api   Rust      api/Cargo.toml\n\
             \x20 2  web   Node.js   web/package.json\n"
        ),
        "{stderr}"
    );
    assert!(
        stderr.contains(
            "Numbers separated by spaces, or nothing for none: \
             Detection is incomplete, so a project or a workspace file could be missing:\n\
             \x20 could not read: secret\n\
             Found so far:\n\
             \x20 web   Node.js   web/package.json\n\
             Is this one project or a monorepo?\n"
        ),
        "{stderr}"
    );
    let manifest = manifest(&dir);
    assert!(manifest.contains("layout = \"monorepo\""), "{manifest}");
    assert!(manifest.contains("exclude = [\"api\"]"), "{manifest}");
}

/// Waits for a child that needs no more input, killing it after the limit.
fn wait_status(mut child: Child) -> ExitStatus {
    let start = Instant::now();
    loop {
        if let Some(status) = child.try_wait().expect("waitable") {
            return status;
        }
        if start.elapsed() > LIMIT {
            child.kill().expect("killable");
            let _ = child.wait();
            return ExitStatus::default();
        }
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// `/bin/sh` running `script` in `dir` with an empty environment, the binary
/// under test as `$0`. Only `LLVM_PROFILE_FILE` is kept, so that coverage
/// runs write their profiles where they expect, never in the repository.
fn shell_in(dir: &Path, script: &str) -> Command {
    let mut command = Command::new("/bin/sh");
    command
        .arg("-c")
        .arg(script)
        .arg(env!("CARGO_BIN_EXE_vegapunk"))
        .env_clear()
        .current_dir(dir);
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command
}

/// Runs `init --interactive` in `dir` through `/bin/sh` with `redirect`, the
/// answers of AC-001 on standard input when it is open.
fn interactive_with(dir: &Path, redirect: &str) -> ExitStatus {
    let mut child = shell_in(dir, &format!("exec \"$0\" init --interactive {redirect}"))
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .expect("a shell");
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(b"\n2\nmonorepo\n");
    }
    wait_status(child)
}

#[test]
fn int_06_failed_question_write() {
    // A pipe nobody reads: every write to it fails.
    let (_parent, dir) = m();
    let (reader, writer) = std::io::pipe().expect("a pipe");
    drop(reader);
    let mut child = vegapunk_in(&dir)
        .args(["init", "--interactive"])
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::from(writer))
        .spawn()
        .expect("the binary should start");
    let mut stdin = child.stdin.take().expect("a stdin pipe");
    let _ = stdin.write_all(b"\n2\nmonorepo\n");
    drop(stdin);
    assert_eq!(code(wait_status(child)), Some(3));
    assert_nothing_created(&dir);

    // Standard error opened read-only: the standard library would discard
    // those writes silently, but no question may go unseen. (A closed one is
    // reopened on /dev/null by the Rust runtime, as `2>/dev/null` would be.)
    let (_parent, dir) = m();
    assert_eq!(code(interactive_with(&dir, "2</dev/null")), Some(3));
    assert_nothing_created(&dir);
}

#[test]
fn int_06_unreadable_standard_input() {
    // Opened write-only: a read failure, exit 3.
    let (_parent, dir) = m();
    let file = dir.join("answers");
    fs::write(&file, "\n2\nmonorepo\n").expect("a file");
    let output = vegapunk_in(&dir)
        .args(["init", "--interactive"])
        .stdin(Stdio::from(
            fs::OpenOptions::new()
                .write(true)
                .open(&file)
                .expect("opened"),
        ))
        .output()
        .expect("the binary should run");
    assert_eq!(code(output.status), Some(3));
    assert!(
        text(&output.stderr).contains("error: could not read standard input: "),
        "{}",
        text(&output.stderr)
    );
    assert_nothing_created(&dir);

    // Closed: ended input, exit 2.
    let (_parent, dir) = m();
    assert_eq!(code(interactive_with(&dir, "<&-")), Some(2));
    assert_nothing_created(&dir);
}

#[test]
fn int_07_moved_directory_is_refused() {
    let (parent, dir) = named_dir("tool-dir");
    tree(&dir, &[("Cargo.toml", "[package]\n")]);
    let mut running = Running::start(&dir, &["init", "--interactive"]);
    running.wait_for("Project name [tool-dir]: ");
    let moved = parent.path().join("moved");
    fs::rename(&dir, &moved).expect("renamed");
    tree(&dir, &[("package.json", "{}")]);
    running.write(b"\n");
    running.close();
    let (output, timed_out) = running.finish();
    assert!(!timed_out);
    assert_eq!(code(output.status), Some(3));
    assert!(
        text(&output.stderr).ends_with(
            "error: the project directory was moved or replaced while init was asking, \
             so init created nothing\n"
        ),
        "{}",
        text(&output.stderr)
    );
    assert_nothing_created(&dir);
    assert_nothing_created(&moved);
}

#[test]
fn int_07_symbolic_link_at_the_old_path_is_refused() {
    let (parent, dir) = named_dir("tool-dir");
    tree(&dir, &[("Cargo.toml", "[package]\n")]);
    let mut running = Running::start(&dir, &["init", "--interactive"]);
    running.wait_for("Project name [tool-dir]: ");
    let moved = parent.path().join("moved");
    fs::rename(&dir, &moved).expect("renamed");
    std::os::unix::fs::symlink(&moved, &dir).expect("a symbolic link");
    running.write(b"\n");
    running.close();
    let (output, timed_out) = running.finish();
    assert!(!timed_out);
    assert_eq!(code(output.status), Some(3), "{}", text(&output.stderr));
    assert!(text(&output.stderr).contains("moved or replaced"));
    assert_nothing_created(&moved);
}

#[test]
fn int_07_unreadable_identity_is_not_a_move() {
    if !permissions_apply() {
        return;
    }
    let (parent, dir) = named_dir("tool-dir");
    tree(&dir, &[("Cargo.toml", "[package]\n")]);
    let mut running = Running::start(&dir, &["init", "--interactive"]);
    running.wait_for("Project name [tool-dir]: ");
    fs::set_permissions(parent.path(), fs::Permissions::from_mode(0o600)).expect("chmod");
    running.write(b"\n");
    running.close();
    let (output, timed_out) = running.finish();
    fs::set_permissions(parent.path(), fs::Permissions::from_mode(0o755)).expect("chmod back");
    assert!(!timed_out);
    assert_eq!(code(output.status), Some(3));
    let stderr = text(&output.stderr);
    assert!(!stderr.contains("moved or replaced"), "{stderr}");
    assert!(
        stderr.contains("Same as: vegapunk init --name='tool-dir'\n"),
        "{stderr}"
    );
    assert_nothing_created(&dir);
}

#[test]
fn int_06_diagnostics_survive_few_descriptors() {
    let dir = tempfile::tempdir().expect("a temporary directory");
    let limited = |args: &str| {
        shell_in(dir.path(), &format!("ulimit -n 4 && exec \"$0\" {args}"))
            .output()
            .expect("a shell")
    };
    // A test runner can leave descriptors open in its children, such as a
    // build tool's job server; with four descriptors, nothing could start.
    if limited("--version").status.code() != Some(0) {
        return;
    }
    for args in ["--bad", "init --bad", "project --bad", "config --bad"] {
        let output = limited(args);
        assert_eq!(code(output.status), Some(2), "{args}");
        assert!(
            text(&output.stderr).starts_with("error: "),
            "{args}: {:?}",
            text(&output.stderr)
        );
    }
}

#[test]
fn int_07_failed_walk_after_exclusions_ends_as_the_command() {
    if !permissions_apply() {
        return;
    }
    let (_parent, dir) = m();
    let mut running = Running::start(&dir, &["init", "--interactive"]);
    running.wait_for("Project name [shop]: ");
    running.write(b"\n");
    running.wait_for("nothing for none: ");
    fs::create_dir(dir.join(".vegapunk")).expect("a directory");
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o300)).expect("chmod");
    running.write(b"1\n");
    running.close();
    let (output, timed_out) = running.finish();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).expect("chmod back");
    assert!(!timed_out);
    assert_eq!(code(output.status), Some(3));
    assert!(
        text(&output.stderr).ends_with(
            "Same as: vegapunk init --name='shop' --exclude='api'\n\
             error: .vegapunk already exists, so init changed nothing\n\
             If an earlier vegapunk init was interrupted, remove .vegapunk and run it again.\n"
        ),
        "{}",
        text(&output.stderr)
    );
}

#[test]
fn int_07_tree_changes_during_the_interview() {
    let (_parent, dir) = named_dir("tool-dir");
    tree(&dir, &[("Cargo.toml", "[package]\n")]);
    let mut running = Running::start(&dir, &["init", "--interactive"]);
    running.wait_for("Project name [tool-dir]: ");
    tree(&dir, &[("web/package.json", "{}")]);
    running.write(b"\n");
    running.close();
    let (output, timed_out) = running.finish();
    assert!(!timed_out);
    assert_eq!(code(output.status), Some(2));
    let stderr = text(&output.stderr);
    assert!(
        stderr.starts_with(
            "Project name [tool-dir]: Same as: vegapunk init --name='tool-dir'\n\
             error: cannot tell whether this directory is one project or a monorepo\n"
        ),
        "{stderr}"
    );
    assert_nothing_created(&dir);
}
