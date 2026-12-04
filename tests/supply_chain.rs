//! Checks on the dependency graph that `cargo-deny` does not make.
//!
//! `cargo-deny` rejects registries other than crates.io and Git sources, but it
//! does not check path dependencies, which can point anywhere on disk. This test
//! reads `Cargo.lock` and requires every package except Vegapunk itself to come
//! from crates.io (000-ENG-05).

const CRATES_IO: &str = "registry+https://github.com/rust-lang/crates.io-index";

/// The `name` and `source` of every package in a `Cargo.lock` file.
fn packages(lockfile: &str) -> Vec<(String, Option<String>)> {
    lockfile
        .split("[[package]]")
        .skip(1)
        .map(|block| {
            let field = |key: &str| {
                block.lines().find_map(|line| {
                    line.strip_prefix(key)
                        .and_then(|rest| rest.strip_prefix(" = \""))
                        .and_then(|rest| rest.strip_suffix('"'))
                        .map(str::to_owned)
                })
            };
            (field("name").unwrap_or_default(), field("source"))
        })
        .collect()
}

#[test]
fn eng_05_every_dependency_comes_from_crates_io() {
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.lock");
    let lockfile = std::fs::read_to_string(path).expect("Cargo.lock is committed");
    let packages = packages(&lockfile);
    assert!(packages.len() > 1, "no dependencies found in {path}");

    for (name, source) in packages {
        if name == env!("CARGO_PKG_NAME") {
            assert_eq!(source, None, "{name} must be the local package");
        } else {
            assert_eq!(
                source.as_deref(),
                Some(CRATES_IO),
                "{name} does not come from crates.io"
            );
        }
    }
}

#[test]
fn eng_05_a_path_dependency_is_detected() {
    // A path dependency appears in Cargo.lock without a `source` line.
    let lockfile = "version = 4\n\n\
        [[package]]\nname = \"vegapunk\"\nversion = \"0.1.0\"\n\n\
        [[package]]\nname = \"local\"\nversion = \"0.1.0\"\n";
    assert_eq!(
        packages(lockfile),
        vec![("vegapunk".to_owned(), None), ("local".to_owned(), None)]
    );
}
