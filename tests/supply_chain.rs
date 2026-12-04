//! Checks on the dependency graph that `cargo-deny` does not make (000-ENG-05).
//!
//! `cargo-deny` rejects registries other than crates.io and Git sources, but it
//! does not check path dependencies, which can point anywhere on disk. This test
//! asks Cargo itself for every package in the graph: every workspace member, all
//! features, all targets, and normal, build, and dev dependencies. Cargo prints a
//! crates.io package as `name vX.Y.Z` and adds the source in parentheses for
//! anything else, such as a path or a Git URL. Only Vegapunk itself may have a
//! source shown, so adding a workspace member also fails this test until the
//! exemption is extended deliberately.
//!
//! Working offline needs the sources for every target in Cargo's cache: run
//! `cargo fetch --locked` once while online.

// This test starts Cargo; the ban on starting processes applies to Vegapunk itself.
#![allow(clippy::disallowed_types)]

use std::process::Command;

/// One line per package in the graph, as Cargo formats it.
fn package_lines() -> Vec<String> {
    let cargo = std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into());
    let output = Command::new(cargo)
        .args([
            "tree",
            "--locked",
            "--workspace",
            "--all-features",
            "--edges",
            "normal,build,dev",
            "--target",
            "all",
            "--no-dedupe",
            "--prefix",
            "none",
            "--format",
            "{p}",
            "--manifest-path",
            concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"),
        ])
        .output()
        .expect("cargo should start");
    assert!(
        output.status.success(),
        "cargo tree failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout)
        .expect("cargo tree prints UTF-8")
        .lines()
        .map(str::to_owned)
        .collect()
}

/// The lines that show a source, other than the root package itself.
/// Cargo marks procedural macros with a trailing ` (proc-macro)`, which says
/// nothing about the source, so it is ignored.
fn foreign(lines: &[String], root: &str) -> Vec<String> {
    lines
        .iter()
        .filter(|line| {
            let package = line.strip_suffix(" (proc-macro)").unwrap_or(line);
            package.contains(" (") && package != root
        })
        .cloned()
        .collect()
}

#[test]
fn eng_05_every_dependency_comes_from_crates_io() {
    let root = format!(
        "{} v{} ({})",
        env!("CARGO_PKG_NAME"),
        env!("CARGO_PKG_VERSION"),
        env!("CARGO_MANIFEST_DIR")
    );
    let lines = package_lines();
    assert!(lines.contains(&root), "{root:?} not found in {lines:?}");
    assert!(lines.len() > 1, "no dependencies found");
    assert_eq!(foreign(&lines, &root), Vec::<String>::new());
}

#[test]
fn eng_05_paths_git_and_same_name_packages_are_foreign() {
    let root = "vegapunk v0.1.0 (/repo)";
    let lines = [
        root,
        "clap v4.6.10",
        "derive v1.0.0 (proc-macro)",
        "local v0.1.0 (/elsewhere/local)",
        "vegapunk v0.0.1 (/elsewhere/vegapunk)",
        "macro v0.1.0 (/elsewhere/macro) (proc-macro)",
        "remote v1.0.0 (https://github.com/example/remote#0123abc)",
    ]
    .map(str::to_owned);
    assert_eq!(foreign(&lines, root), lines[3..].to_vec());
}
