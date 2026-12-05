//! Checks of the documents and the repository configuration: the
//! documentation and engineering requirements of Spec 000 (000-DOC-*,
//! 000-ENG-*), Spec 001 (001-DOC-*), and Spec 002 (002-DOC-01, and the
//! documented help of 002-CLI-01).
//!
//! Documents that describe the code drift when the code changes. These tests
//! compare the documents with the files and the binary they describe, and check
//! the structure each requirement asks for. Review still covers the prose.

// These tests read the repository's files and run the binary; the bans on
// file access and processes (clippy.toml) apply to Vegapunk itself.
#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use std::fs;
use std::path::Path;
use std::process::Command;

fn read(path: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let text = fs::read_to_string(root.join(path));
    assert!(text.is_ok(), "{path}: {text:?}");
    text.unwrap_or_default()
}

/// The `.rs` files directly inside `dir`, as `dir/name.rs`, sorted.
fn rust_files(dir: &str) -> Vec<String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut files: Vec<String> = fs::read_dir(root.join(dir))
        .expect("a directory")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.ends_with(".rs"))
        .map(|name| format!("{dir}/{name}"))
        .collect();
    files.sort();
    files
}

/// The binary's standard output for `args`, run with an empty environment
/// except `LLVM_PROFILE_FILE`, so that coverage runs write their profiles
/// where the tool expects them, not in the repository.
fn vegapunk(args: &[&str]) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_vegapunk"));
    command.args(args).env_clear();
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    let output = command.output().expect("the binary should start");
    assert_eq!(output.status.code(), Some(0), "{args:?}");
    String::from_utf8(output.stdout).expect("UTF-8 help")
}

/// The fenced block that follows `marker` in `document`.
fn block_after<'a>(document: &'a str, marker: &str) -> &'a str {
    let start = document
        .find(marker)
        .map_or(0, |index| index + marker.len());
    let rest = document.get(start..).unwrap_or_default();
    rest.split("```").next().unwrap_or_default()
}

#[test]
fn s001_doc_01_project_doc_states_the_limits_and_skipped_directories() {
    let project = read("docs/project.md");
    let files = read("src/files.rs");
    for (document, code) in [
        ("at most **100,000** directory entries", "entries: 100_000"),
        ("at most **1 MiB** from a file", "file_bytes: 1024 * 1024"),
    ] {
        assert!(
            project.contains(document),
            "docs/project.md lacks: {document}"
        );
        assert!(files.contains(code), "src/files.rs lacks: {code}");
    }
    assert!(project.contains("UTF-8 [TOML](https://toml.io/en/v1.1.0) of at most 64 KiB"));
    assert!(read("src/manifest.rs").contains("pub const MAX_BYTES: usize = 64 * 1024;"));

    let skipped_in_code = files
        .split("const SKIPPED: &[&[u8]] = &[")
        .nth(1)
        .and_then(|rest| rest.split("];").next())
        .unwrap_or_default();
    let skipped_in_doc = project
        .lines()
        .find(|line| line.contains("except hidden directories"))
        .unwrap_or_default();
    let names: Vec<&str> = skipped_in_code.split('"').skip(1).step_by(2).collect();
    assert_eq!(names.len(), 9, "{skipped_in_code}");
    for name in names {
        assert!(
            skipped_in_doc.contains(&format!("`{name}`")),
            "docs/project.md does not list {name}"
        );
    }
}

#[test]
fn s001_doc_02_readme_and_cli_doc_show_the_real_help() {
    let help = vegapunk(&["--help"]);
    assert_eq!(block_after(&read("README.md"), "$ vegapunk --help\n"), help);

    let cli = read("docs/cli.md");
    for command in ["init", "project", "doctor"] {
        let help = vegapunk(&[command, "--help"]);
        // The command's help without its first line, the description.
        let usage = help.split_once("\n\n").map_or("", |(_, usage)| usage);
        assert!(!usage.is_empty());
        assert!(
            cli.contains(usage),
            "docs/cli.md does not show `{command} --help`:\n{usage}"
        );
    }
}

#[test]
fn s001_doc_03_architecture_and_security_describe_the_current_code() {
    let architecture = read("docs/architecture.md");
    for file in rust_files("src") {
        assert!(
            architecture.contains(&format!("`{file}`")),
            "docs/architecture.md does not list {file}"
        );
    }
    let security = read("docs/security.md");
    assert!(security.contains("| Vegapunk → managed repository |"));
    assert!(security.contains("Crossed by Spec 001"));
    assert!(security.contains("### The managed-repository boundary"));
    let roadmap = read("docs/roadmap.md");
    assert!(roadmap.contains("| 002 | [001](../specs/001-project-manifest/spec.md) |"));
}

#[test]
fn s001_doc_04_adr_index_matches_each_adr() {
    let index = read("docs/adr/README.md");
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("docs/adr");
    let mut adrs: Vec<String> = fs::read_dir(&root)
        .expect("docs/adr")
        .map(|entry| {
            entry
                .expect("an entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .filter(|name| name.ends_with(".md") && name != "README.md")
        .collect();
    adrs.sort();
    assert!(adrs.iter().any(|name| name.starts_with("004-")));
    for adr in adrs {
        let text = read(&format!("docs/adr/{adr}"));
        let status = text
            .lines()
            .find_map(|line| line.strip_prefix("- **Status:** "))
            .and_then(|status| status.split_whitespace().next())
            .unwrap_or_default();
        let number = adr.get(..3).unwrap_or_default();
        let row = format!("| [{number}]({adr}) |");
        let line = index.lines().find(|line| line.starts_with(&row));
        assert!(line.is_some(), "the ADR index does not list {adr}");
        let line = line.unwrap_or_default();
        assert!(
            line.ends_with(&format!("| {status} |")),
            "{adr} is {status}, but the index says: {line}"
        );
    }
}

#[test]
fn s001_doc_05_agents_map_lists_every_source_and_test_file() {
    let agents = read("AGENTS.md");
    for file in rust_files("src").into_iter().chain(rust_files("tests")) {
        assert!(
            agents.contains(&format!("`{file}`")),
            "AGENTS.md does not list {file}"
        );
    }
    assert!(agents.contains("docs/project.md"));
}

// Spec 000: the structure its documentation and engineering requirements ask
// for. Their prose is checked by review (specs/000-foundation/review.md).

fn cargo_toml() -> toml::Table {
    let manifest: Result<toml::Table, _> = toml::from_str(&read("Cargo.toml"));
    assert!(manifest.is_ok(), "{manifest:?}");
    manifest.unwrap_or_default()
}

fn value<'a>(table: &'a toml::Table, path: &[&str]) -> Option<&'a toml::Value> {
    let (last, parents) = path.split_last()?;
    let mut current = table;
    for key in parents {
        current = current.get(*key)?.as_table()?;
    }
    current.get(*last)
}

#[test]
fn eng_01_one_package_with_a_library_and_a_thin_binary() {
    let manifest = cargo_toml();
    assert!(manifest.contains_key("package"));
    assert!(!manifest.contains_key("workspace"));
    let main = read("src/main.rs");
    assert!(!read("src/lib.rs").is_empty());
    assert_eq!(
        main.matches("fn ").count(),
        1,
        "src/main.rs holds more than `main`"
    );
    assert!(main.contains("vegapunk::cli::run("));
}

#[test]
fn eng_02_toolchain_edition_and_lockfile_are_pinned() {
    let manifest = cargo_toml();
    let toolchain: Result<toml::Table, _> = toml::from_str(&read("rust-toolchain.toml"));
    assert!(toolchain.is_ok(), "{toolchain:?}");
    let toolchain = toolchain.unwrap_or_default();
    let channel = value(&toolchain, &["toolchain", "channel"]).and_then(toml::Value::as_str);
    let msrv = value(&manifest, &["package", "rust-version"]).and_then(toml::Value::as_str);
    assert!(channel.is_some());
    assert_eq!(channel, msrv);
    assert_eq!(
        value(&manifest, &["package", "edition"]).and_then(toml::Value::as_str),
        Some("2024")
    );
    assert!(!read("Cargo.lock").is_empty());
    assert!(
        !read(".gitignore")
            .lines()
            .any(|line| line.trim() == "Cargo.lock")
    );
}

#[test]
fn eng_03_lints_forbid_unsafe_and_panicking_constructs() {
    let manifest = cargo_toml();
    assert_eq!(
        value(&manifest, &["lints", "rust", "unsafe_code"]).and_then(toml::Value::as_str),
        Some("forbid")
    );
    for lint in [
        "unwrap_used",
        "expect_used",
        "panic",
        "todo",
        "unimplemented",
        "dbg_macro",
    ] {
        assert_eq!(
            value(&manifest, &["lints", "clippy", lint]).and_then(toml::Value::as_str),
            Some("deny"),
            "{lint}"
        );
    }
}

#[test]
fn eng_04_one_command_runs_every_gate_locally_and_in_ci() {
    let check = read("scripts/check");
    for gate in [
        "gate cargo fmt --all -- --check",
        "gate cargo clippy --all-targets --all-features --locked -- -D warnings",
        "gate cargo test --all-features --locked",
        "gate cargo build --release --locked",
        "gate cargo deny --locked",
    ] {
        assert!(check.contains(gate), "scripts/check lacks: {gate}");
    }
    let ci = read(".github/workflows/ci.yml");
    assert!(ci.contains("os: [ubuntu-latest, macos-latest]"));
    assert!(ci.contains("run: scripts/check"));
}

#[test]
fn eng_05_every_direct_dependency_is_justified_in_a_plan() {
    let plans = read("specs/000-foundation/plan.md") + &read("specs/001-project-manifest/plan.md");
    let manifest = cargo_toml();
    let dependencies = value(&manifest, &["dependencies"])
        .and_then(toml::Value::as_table)
        .cloned()
        .unwrap_or_default();
    assert!(!dependencies.is_empty());
    for name in dependencies.keys() {
        assert!(
            plans.contains(&format!("`{name}`")),
            "no plan justifies {name}"
        );
    }
}

#[test]
fn eng_06_ci_actions_are_pinned_and_the_token_is_read_only() {
    let ci = read(".github/workflows/ci.yml");
    assert!(ci.contains("permissions:\n  contents: read\n"));
    let uses: Vec<&str> = ci
        .lines()
        .filter_map(|line| line.trim().strip_prefix("- uses: "))
        .collect();
    assert!(!uses.is_empty());
    for action in uses {
        let reference = action.split('@').nth(1).unwrap_or_default();
        let sha = reference.split_whitespace().next().unwrap_or_default();
        assert!(
            sha.len() == 40 && sha.chars().all(|c| c.is_ascii_hexdigit()),
            "not pinned to a full commit SHA: {action}"
        );
    }
}

#[test]
fn doc_01_readme_says_what_vegapunk_is_and_is_not() {
    let readme = read("README.md");
    for section in [
        "## What Vegapunk is\n",
        "## What Vegapunk is not\n",
        "## Build from source\n",
        "## License\n",
        "pre-alpha",
        "Apache License 2.0",
    ] {
        assert!(readme.contains(section), "README.md lacks: {section}");
    }
}

#[test]
fn doc_02_every_principle_has_a_rule_a_verification_and_a_phase() {
    let constitution = read("docs/constitution.md");
    let principles: Vec<&str> = constitution.split("\n### P").skip(1).collect();
    assert!(principles.len() >= 11, "{} principles", principles.len());
    for principle in principles {
        let title = principle.lines().next().unwrap_or_default();
        for field in ["- **Rule:**", "- **Verification:**", "- **Applies from:**"] {
            assert!(principle.contains(field), "P{title} lacks {field}");
        }
    }
}

#[test]
fn doc_03_security_baseline_covers_the_threat_model() {
    let security = read("docs/security.md");
    for section in [
        "## 2. Assets",
        "## 3. Actors",
        "## 4. Trust boundaries",
        "## 5. Rules for future capabilities",
        "### Filesystem safety",
        "### Secrets",
        "### Executing code",
        "## 7. Supply chain",
    ] {
        assert!(
            security.contains(section),
            "docs/security.md lacks: {section}"
        );
    }
    for boundary in [
        "| User → Vegapunk process |",
        "| Vegapunk → managed repository |",
        "| Vegapunk → external agents |",
        "| Vegapunk → extensions |",
        "| Vegapunk → network services |",
    ] {
        assert!(
            security.contains(boundary),
            "docs/security.md lacks: {boundary}"
        );
    }
}

#[test]
fn doc_03_security_baseline_cites_tests_that_exist() {
    let security = read("docs/security.md");
    let marker = "## 8. R07 scenarios covered so far";
    assert!(
        security.contains(marker),
        "docs/security.md lacks: {marker}"
    );
    let section = security.split(marker).nth(1).unwrap_or_default();
    let sources: String = rust_files("src")
        .into_iter()
        .chain(rust_files("tests"))
        .map(|file| read(&file))
        .collect();
    let rows: Vec<&str> = section
        .lines()
        .filter(|line| line.starts_with("| SEC-"))
        .collect();
    assert!(rows.len() >= 6, "{rows:?}");
    for row in rows {
        let tests = row
            .trim_end_matches(" |")
            .rsplit(" | ")
            .next()
            .unwrap_or_default();
        let names: Vec<&str> = tests
            .split('`')
            .skip(1)
            .step_by(2)
            .filter(|name| name.contains('_') && !name.contains(' '))
            .collect();
        assert!(!names.is_empty(), "no test named in: {row}");
        for name in names {
            assert!(
                sources.contains(&format!("fn {name}(")),
                "docs/security.md cites a test that does not exist: {name}"
            );
        }
    }
}

#[test]
fn doc_03_ci_runs_untrusted_code_without_secrets() {
    // docs/security.md, sections 7 and 8 (R07 SEC-F03).
    let ci = read(".github/workflows/ci.yml");
    assert!(ci.contains("\n  pull_request:\n"));
    assert!(!ci.contains("pull_request_target"));
    assert!(!ci.contains("secrets."));
    let checkouts = ci.matches("uses: actions/checkout@").count();
    assert!(checkouts > 0);
    assert_eq!(
        ci.matches("persist-credentials: false").count(),
        checkouts,
        "every checkout must not persist credentials"
    );
}

#[test]
fn doc_04_foundation_adrs_are_decided_and_every_adr_has_a_status() {
    let index = read("docs/adr/README.md");
    for row in index.lines().filter(|line| line.starts_with("| [0")) {
        let status = row
            .trim_end_matches(" |")
            .rsplit("| ")
            .next()
            .unwrap_or_default();
        let decided =
            ["Accepted", "Rejected"].contains(&status) || status.starts_with("Superseded by ADR-");
        assert!(decided || status == "Proposed", "{row}");
        // 000-DOC-04: Spec 000's own decisions are accepted or rejected.
        for number in ["001", "002", "003"] {
            if row.starts_with(&format!("| [{number}]")) {
                assert!(decided, "ADR-{number} is still undecided: {row}");
            }
        }
    }
    for number in ["001", "002", "003"] {
        assert!(
            index.contains(&format!("| [{number}](")),
            "ADR-{number} is missing"
        );
    }
}

#[test]
fn doc_05_agents_md_has_commands_map_and_rules_and_claude_md_delegates() {
    let agents = read("AGENTS.md");
    for section in [
        "## Commands",
        "## Repository map",
        "## Working rules",
        "scripts/check",
    ] {
        assert!(agents.contains(section), "AGENTS.md lacks: {section}");
    }
    assert_eq!(read("CLAUDE.md").trim(), "@AGENTS.md");
}

#[test]
fn doc_06_roadmap_lists_increments_phases_and_open_research() {
    let roadmap = read("docs/roadmap.md");
    for goal in 1..=10 {
        assert!(
            roadmap.contains(&format!("| {goal:03} |")),
            "goal {goal:03} is missing"
        );
    }
    for phase in 0..=9 {
        assert!(
            roadmap.contains(&format!("### Phase {phase:02} · ")),
            "phase {phase:02} is missing"
        );
    }
    assert!(roadmap.contains("## 4. Open research"));
}

#[test]
fn doc_07_contributing_covers_setup_gates_process_and_sign_off() {
    let contributing = read("CONTRIBUTING.md");
    for section in [
        "## Development setup",
        "scripts/check",
        "## How changes are made",
        "## Sign-off policy",
        "ADR",
    ] {
        assert!(
            contributing.contains(section),
            "CONTRIBUTING.md lacks: {section}"
        );
    }
}

#[test]
fn doc_08_cli_doc_lists_the_exit_codes_the_code_defines() {
    let cli = read("docs/cli.md");
    for status in [
        vegapunk::Status::Success,
        vegapunk::Status::Negative,
        vegapunk::Status::Usage,
        vegapunk::Status::Runtime,
    ] {
        let row = format!("| {} |", status.code());
        let line = cli.lines().find(|line| line.starts_with(&row));
        assert!(
            line.is_some_and(|line| line.contains("| Yes")),
            "docs/cli.md: code {} not documented as emitted",
            status.code()
        );
    }
    for reserved in [
        "| 1 | Negative outcome |",
        "| 101 | Panic |",
        "Codes 4–63 are reserved",
    ] {
        assert!(cli.contains(reserved), "docs/cli.md lacks: {reserved}");
    }
}

#[test]
fn doc_09_architecture_separates_current_decisions_and_future() {
    let architecture = read("docs/architecture.md");
    for section in [
        "## 1. Current implementation",
        "## 2. Architecture decisions",
        "## 3. Future capabilities",
    ] {
        assert!(
            architecture.contains(section),
            "docs/architecture.md lacks: {section}"
        );
    }
}

// Spec 002 (002-DOC-01, 002-CLI-01).

#[test]
fn s002_doc_01_project_doc_states_the_exclusion_rules() {
    let project = read("docs/project.md");
    let manifest = read("src/manifest.rs");
    let limit = manifest
        .lines()
        .find(|line| line.starts_with("pub const EXCLUDE_MAX_CHARS"))
        .and_then(|line| line.split('=').nth(1))
        .map(|value| value.trim().trim_end_matches(';').to_owned())
        .unwrap_or_default();
    assert_eq!(limit, "255");
    for statement in [
        "### Excluded directories",
        "| `detection.exclude` | No |",
        &format!("1 to {limit} characters"),
        "no `.` or `..` component",
        "counts once against the entry limit",
        "### Changing decisions",
        "**canonical** form",
        "rule 7",
    ] {
        assert!(project.contains(statement), "docs/project.md: {statement}");
    }
}

#[test]
fn s002_cli_01_config_help_is_documented() {
    let cli = read("docs/cli.md");
    let help = vegapunk(&["config", "--help"]);
    let usage = help.split_once("\n\n").map_or("", |(_, usage)| usage);
    assert!(!usage.is_empty());
    assert!(
        cli.contains(usage),
        "docs/cli.md does not show `config --help`:\n{usage}"
    );
    for action in ["set", "unset", "add", "remove"] {
        let help = vegapunk(&["config", action, "--help"]);
        let usage = help
            .lines()
            .find_map(|line| line.strip_prefix("Usage: "))
            .unwrap_or_default();
        // The table names each action with its key, as the usage line does.
        let named = usage.replace(
            "<KEY>",
            if action == "set" || action == "unset" {
                "layout"
            } else {
                "exclude"
            },
        );
        let named = named.replace("<VALUE>", "<single\\|monorepo>");
        assert!(cli.contains(&format!("`{named}`")), "docs/cli.md: {named}");
    }
}

#[test]
fn s002_doc_01_cli_doc_describes_config_and_exclude() {
    let cli = read("docs/cli.md");
    for statement in [
        "### `vegapunk config`",
        "**Each excluded directory,** from `--exclude`",
        "`config` checks, in this order",
        "Running the same command again is always safe",
        "never partial, and the temporary file may remain",
        "`config` takes no lock",
        "| `detection.excluded` |",
    ] {
        assert!(cli.contains(statement), "docs/cli.md: {statement}");
    }
}

#[test]
fn s002_doc_01_adr_005_amends_adr_004() {
    let adr_005 = read("docs/adr/005-manifest-updates.md");
    assert!(adr_005.contains("- **Amends:** [ADR-004](004-project-manifest.md) rule 6"));
    assert!(adr_005.contains("7. **Amendment to ADR-004 rule 6.**"));
    let adr_004 = read("docs/adr/004-project-manifest.md");
    assert!(adr_004.contains("- **Amended by:** [ADR-005](005-manifest-updates.md) rule 7"));
}

/// The binary's output for `args` in `dir`, run with an empty environment
/// except `LLVM_PROFILE_FILE`, as in `vegapunk`.
fn output_in(dir: &Path, args: &[&str]) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_vegapunk"));
    command.args(args).current_dir(dir).env_clear();
    if let Some(profile) = std::env::var_os("LLVM_PROFILE_FILE") {
        command.env("LLVM_PROFILE_FILE", profile);
    }
    command.output().expect("the binary should start")
}

#[test]
fn s002_doc_01_readme_examples_match_the_binary() {
    let parent = tempfile::tempdir().expect("a temporary directory");
    let dir = parent.path().join("acme");
    fs::create_dir_all(dir.join("tests/fixtures/legacy")).expect("the tree");
    fs::write(dir.join("package.json"), "{\"name\":\"acme\"}\n").expect("package.json");
    fs::write(
        dir.join("tests/fixtures/legacy/Cargo.toml"),
        "[package]\nname = \"legacy\"\nversion = \"0.1.0\"\n",
    )
    .expect("Cargo.toml");
    // Spec 003: a Git repository with CI and two documents.
    fs::create_dir_all(dir.join(".git")).expect(".git");
    fs::write(dir.join(".git/HEAD"), "ref: refs/heads/main\n").expect("HEAD");
    fs::create_dir_all(dir.join(".github/workflows")).expect(".github/workflows");
    for file in [".github/workflows/ci.yml", "README.md", "LICENSE"] {
        fs::write(dir.join(file), "").expect(file);
    }
    let text = |bytes: Vec<u8>| String::from_utf8(bytes).expect("UTF-8 output");
    let readme = read("README.md");

    let undecided = output_in(&dir, &["init"]);
    assert_eq!(undecided.status.code(), Some(2));
    let created = output_in(&dir, &["init", "--exclude", "tests/fixtures"]);
    assert_eq!(created.status.code(), Some(0));
    let session = format!(
        "$ vegapunk init\n{}\n$ vegapunk init --exclude tests/fixtures\n{}```",
        text(undecided.stderr),
        text(created.stdout)
    );
    assert!(readme.contains(&session), "README.md lacks:\n{session}");

    let manifest = fs::read_to_string(dir.join(".vegapunk/project.toml")).expect("a manifest");
    let block = format!("```toml\n{manifest}```");
    assert!(readme.contains(&block), "README.md lacks:\n{block}");

    let mut changes = String::new();
    for _ in 0..2 {
        let changed = output_in(&dir, &["config", "set", "layout", "single"]);
        assert_eq!(changed.status.code(), Some(0));
        changes.push_str("$ vegapunk config set layout single\n");
        changes.push_str(&text(changed.stdout));
    }
    let block = format!("{changes}```");
    assert!(readme.contains(&block), "README.md lacks:\n{block}");
}

#[test]
fn s002_doc_01_other_documents_describe_config() {
    for (document, statement) in [
        (
            "docs/security.md",
            "`vegapunk config` replaces `.vegapunk/project.toml`",
        ),
        (
            "docs/security.md",
            "two `config` commands that overlap can lose one change",
        ),
        ("docs/architecture.md", "project::{init, show, config}"),
        (
            "docs/architecture.md",
            "| [ADR-005](adr/005-manifest-updates.md) |",
        ),
        (
            "docs/roadmap.md",
            "| 003 | [002](../specs/002-project-configuration/spec.md) |",
        ),
        ("AGENTS.md", "`vegapunk config`"),
        ("README.md", "vegapunk config add exclude"),
    ] {
        assert!(
            read(document).contains(statement),
            "{document}: {statement}"
        );
    }
}
