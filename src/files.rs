//! The only module that touches the filesystem (Spec 001, plan D-05 and D-10).
//!
//! `clippy.toml` bans the standard library's file access everywhere else.
//! Review checks that this module never calls `remove_dir_all`,
//! `File::create`, or `std::fs::write`, which could delete or overwrite user
//! files (001-FS-04).
#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

use crate::detect::{Gap, GapKind, Listing, RelPath, RootFile, is_marker};
use crate::error::Error;

/// How much detection may read (001-DET-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Directory entries listed, every entry counted.
    pub entries: usize,
    /// Bytes read from a file whose contents are checked.
    pub file_bytes: u64,
}

/// The limits documented in `docs/project.md`.
pub const LIMITS: Limits = Limits {
    entries: 100_000,
    file_bytes: 1024 * 1024,
};

/// Directories that are never entered, besides hidden ones (001-DET-01).
const SKIPPED: &[&[u8]] = &[
    b"node_modules",
    b"target",
    b"vendor",
    b"dist",
    b"build",
    b"__pycache__",
    b"venv",
    b"bin",
    b"obj",
];

/// Lists the markers below `root`, within `limits` (plan D-05).
///
/// # Errors
///
/// Only when `root` itself cannot be listed: then detection has nothing to
/// report (001-DET-05).
pub fn walk(root: &Path, limits: &Limits) -> Result<Listing, Error> {
    let mut listing = Listing::default();
    let mut remaining = limits.entries;
    let mut pending = vec![RelPath::root()];
    while let Some(directory) = pending.pop() {
        let entries = match list(&absolute(root, &directory), remaining) {
            Listed::Entries(entries) => entries,
            Listed::OverBudget => {
                listing.gaps.push(Gap {
                    kind: GapKind::EntryLimit,
                    path: directory,
                });
                break;
            }
            Listed::Failed(source) if directory.is_root() => {
                return Err(Error::Io {
                    action: "list",
                    path: "the project directory".to_owned(),
                    source,
                });
            }
            Listed::Failed(_) => {
                listing.gaps.push(Gap {
                    kind: GapKind::Unreadable,
                    path: directory,
                });
                continue;
            }
        };
        remaining = remaining.saturating_sub(entries.len());
        let mut subdirectories = Vec::new();
        for entry in entries {
            let path = join(&directory, &entry.name);
            match entry.kind {
                EntryKind::Directory if !skipped(&entry.name) => subdirectories.push(path),
                EntryKind::File if is_marker(&entry.name) => {
                    if directory.is_root() {
                        read_root_file(root, &entry.name, limits, &mut listing);
                    }
                    listing.markers.push(path);
                }
                _ => {}
            }
        }
        // Visit subdirectories in sorted order: the stack pops the last first.
        pending.extend(subdirectories.into_iter().rev());
    }
    Ok(listing)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryKind {
    Directory,
    File,
    Other,
}

struct Entry {
    name: Vec<u8>,
    kind: EntryKind,
}

enum Listed {
    /// Every entry, sorted by name bytes.
    Entries(Vec<Entry>),
    /// The directory has more entries than the budget left.
    OverBudget,
    /// Listing failed, at the start or partway.
    Failed(std::io::Error),
}

/// Lists a whole directory, or nothing: a partial listing would depend on the
/// order the operating system returns entries in.
fn list(directory: &Path, budget: usize) -> Listed {
    let reader = match fs::read_dir(directory) {
        Ok(reader) => reader,
        Err(error) => return Listed::Failed(error),
    };
    let mut entries = Vec::new();
    for entry in reader {
        if entries.len() == budget {
            return Listed::OverBudget;
        }
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => return Listed::Failed(error),
        };
        // `DirEntry::file_type` does not follow symbolic links.
        let kind = match entry.file_type() {
            Ok(kind) if kind.is_dir() => EntryKind::Directory,
            Ok(kind) if kind.is_file() => EntryKind::File,
            Ok(_) => EntryKind::Other,
            Err(error) => return Listed::Failed(error),
        };
        entries.push(Entry {
            name: entry.file_name().into_vec(),
            kind,
        });
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Listed::Entries(entries)
}

fn skipped(name: &[u8]) -> bool {
    name.starts_with(b".") || SKIPPED.contains(&name)
}

fn join(directory: &RelPath, name: &[u8]) -> RelPath {
    if directory.is_root() {
        RelPath::from_bytes(name.to_vec())
    } else {
        let mut path = directory.as_bytes().to_vec();
        path.push(b'/');
        path.extend_from_slice(name);
        RelPath::from_bytes(path)
    }
}

fn absolute(root: &Path, path: &RelPath) -> PathBuf {
    if path.is_root() {
        root.to_path_buf()
    } else {
        root.join(OsStr::from_bytes(path.as_bytes()))
    }
}

/// Reads a root `Cargo.toml` or `package.json` by the exact name the listing
/// returned, or records why it could not.
fn read_root_file(root: &Path, name: &[u8], limits: &Limits, listing: &mut Listing) {
    let file = match name {
        b"Cargo.toml" => RootFile::CargoToml,
        b"package.json" => RootFile::PackageJson,
        _ => return,
    };
    let gap = |kind| Gap {
        kind,
        path: RelPath::from_bytes(name.to_vec()),
    };
    match read_limited(&root.join(OsStr::from_bytes(name)), limits.file_bytes) {
        Ok(Some(contents)) => listing.root_files.push((file, contents)),
        Ok(None) => listing.gaps.push(gap(GapKind::TooLarge)),
        Err(_) => listing.gaps.push(gap(GapKind::Unreadable)),
    }
}

/// Reads a regular file of at most `limit` bytes: `None` if it is larger.
/// The file type is checked on the opened handle.
fn read_limited(path: &Path, limit: u64) -> std::io::Result<Option<Vec<u8>>> {
    let file = fs::File::open(path)?;
    if !file.metadata()?.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    let mut contents = Vec::new();
    file.take(limit.saturating_add(1))
        .read_to_end(&mut contents)?;
    if u64::try_from(contents.len()).unwrap_or(u64::MAX) > limit {
        Ok(None)
    } else {
        Ok(Some(contents))
    }
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::PermissionsExt;
    use std::process::Command;

    use proptest::prelude::*;

    use super::*;
    use crate::detect::analyze;

    const LARGE: Limits = Limits {
        entries: 1_000,
        file_bytes: 1024,
    };

    fn make(root: &Path, files: &[&str]) {
        for file in files {
            let path = root.join(file);
            fs::create_dir_all(path.parent().expect("a parent")).expect("a directory");
            fs::write(&path, b"").expect("a file");
        }
    }

    fn markers(listing: &Listing) -> Vec<String> {
        listing.markers.iter().map(RelPath::display).collect()
    }

    fn gap(kind: GapKind, at: &str) -> Gap {
        Gap {
            kind,
            path: RelPath::from_bytes(at.as_bytes().to_vec()),
        }
    }

    fn mkfifo(path: &Path) {
        let status = Command::new("mkfifo")
            .arg(path)
            .status()
            .expect("mkfifo runs");
        assert!(status.success());
    }

    #[test]
    fn det_01_markers_are_listed_in_walk_order() {
        let dir = tempfile::tempdir().unwrap();
        make(
            dir.path(),
            &["b/go.mod", "Cargo.toml", "a/package.json", "README.md"],
        );
        let listing = walk(dir.path(), &LARGE).unwrap();
        assert_eq!(
            markers(&listing),
            ["Cargo.toml", "a/package.json", "b/go.mod"]
        );
        assert!(listing.gaps.is_empty());
    }

    #[test]
    fn det_01_symlinks_are_not_followed() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        make(outside.path(), &["Cargo.toml"]);
        std::os::unix::fs::symlink(outside.path(), dir.path().join("linked")).unwrap();
        std::os::unix::fs::symlink(dir.path(), dir.path().join("loop")).unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("Cargo.toml"),
            dir.path().join("Cargo.toml"),
        )
        .unwrap();
        let listing = walk(dir.path(), &LARGE).unwrap();
        assert_eq!(listing, Listing::default());
    }

    #[test]
    fn det_01_hidden_and_listed_dirs_are_skipped() {
        let dir = tempfile::tempdir().unwrap();
        make(
            dir.path(),
            &[
                ".git/Cargo.toml",
                "node_modules/x/package.json",
                "target/Cargo.toml",
                "vendor/go.mod",
                "dist/package.json",
                "build/package.json",
                "__pycache__/setup.py",
                "venv/pyproject.toml",
                "bin/Cargo.toml",
                "obj/App.csproj",
                "src/.hidden/go.mod",
                ".github/Dockerfile",
            ],
        );
        let listing = walk(dir.path(), &LARGE).unwrap();
        assert_eq!(listing, Listing::default());
    }

    #[test]
    fn det_01_hidden_files_are_still_examined() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &[".tf", "x/.tf"]);
        assert!(walk(dir.path(), &LARGE).unwrap().markers.is_empty());
    }

    #[test]
    fn det_01_deep_markers_are_found() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["a/b/c/d/e/f/Cargo.toml"]);
        let listing = walk(dir.path(), &LARGE).unwrap();
        assert_eq!(markers(&listing), ["a/b/c/d/e/f/Cargo.toml"]);
    }

    #[test]
    fn det_02_only_regular_files_are_markers() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("package.json")).unwrap();
        mkfifo(&dir.path().join("Cargo.toml"));
        let listing = walk(dir.path(), &LARGE).unwrap();
        assert_eq!(listing, Listing::default());
    }

    #[test]
    fn det_05_budget_counts_skipped_entries() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &[".git/x", "node_modules/x", "a/Cargo.toml"]);
        let limits = Limits {
            entries: 3,
            ..LARGE
        };
        let listing = walk(dir.path(), &limits).unwrap();
        assert!(listing.markers.is_empty());
        assert_eq!(listing.gaps, [gap(GapKind::EntryLimit, "a")]);
    }

    #[test]
    fn det_05_budget_allows_exactly_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["node_modules/x", "a/Cargo.toml"]);
        let limits = Limits {
            entries: 3,
            ..LARGE
        };
        let listing = walk(dir.path(), &limits).unwrap();
        assert_eq!(markers(&listing), ["a/Cargo.toml"]);
        assert!(listing.gaps.is_empty());
    }

    #[test]
    fn det_05_directory_over_budget_contributes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let mut files: Vec<String> = (0..9).map(|n| format!("big/file{n}")).collect();
        files.push("big/Cargo.toml".to_owned());
        files.push("zzz/Cargo.toml".to_owned());
        make(
            dir.path(),
            &files.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        let limits = Limits {
            entries: 5,
            ..LARGE
        };
        let listing = walk(dir.path(), &limits).unwrap();
        assert!(listing.markers.is_empty(), "{:?}", markers(&listing));
        assert_eq!(listing.gaps, [gap(GapKind::EntryLimit, "big")]);
    }

    #[test]
    fn det_05_root_over_budget_contributes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["Cargo.toml", "a", "b", "c", "d", "e"]);
        fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"a\"]\n",
        )
        .unwrap();
        let limits = Limits {
            entries: 3,
            ..LARGE
        };
        let listing = walk(dir.path(), &limits).unwrap();
        assert_eq!(
            listing,
            Listing {
                gaps: vec![gap(GapKind::EntryLimit, ".")],
                ..Listing::default()
            }
        );
    }

    #[test]
    fn det_05_unreadable_directory_is_a_gap() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["secret/Cargo.toml", "z/go.mod"]);
        let secret = dir.path().join("secret");
        fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();
        let readable = fs::read_dir(&secret).is_ok();
        let listing = walk(dir.path(), &LARGE);
        fs::set_permissions(&secret, fs::Permissions::from_mode(0o755)).unwrap();
        if readable {
            eprintln!("skipped: permissions do not stop this user (root?)");
            return;
        }
        let listing = listing.unwrap();
        assert_eq!(markers(&listing), ["z/go.mod"]);
        assert_eq!(listing.gaps, [gap(GapKind::Unreadable, "secret")]);
    }

    #[test]
    fn det_05_unlistable_root_is_an_error() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing");
        let error = walk(&missing, &LARGE).unwrap_err();
        assert!(
            matches!(error, Error::Io { action: "list", ref path, .. } if path == "the project directory"),
            "{error:?}"
        );
    }

    #[test]
    fn det_05_root_files_are_read_within_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["a/Cargo.toml", "a/package.json"]);
        fs::write(dir.path().join("Cargo.toml"), "[package]\n").unwrap();
        fs::write(dir.path().join("package.json"), "{}").unwrap();
        let listing = walk(dir.path(), &LARGE).unwrap();
        assert_eq!(
            listing.root_files,
            [
                (RootFile::CargoToml, b"[package]\n".to_vec()),
                (RootFile::PackageJson, b"{}".to_vec()),
            ]
        );
    }

    #[test]
    fn det_05_root_files_over_the_size_limit_are_a_gap() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join("Cargo.toml"), [b'#'; 9]).unwrap();
        fs::write(dir.path().join("package.json"), [b' '; 8]).unwrap();
        let limits = Limits {
            file_bytes: 8,
            ..LARGE
        };
        let listing = walk(dir.path(), &limits).unwrap();
        assert_eq!(markers(&listing), ["Cargo.toml", "package.json"]);
        assert_eq!(listing.root_files, [(RootFile::PackageJson, vec![b' '; 8])]);
        assert_eq!(listing.gaps, [gap(GapKind::TooLarge, "Cargo.toml")]);
    }

    #[test]
    fn det_05_unreadable_root_file_is_a_gap() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("package.json");
        fs::write(&file, "{}").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o000)).unwrap();
        let readable = fs::read(&file).is_ok();
        let listing = walk(dir.path(), &LARGE).unwrap();
        if readable {
            eprintln!("skipped: permissions do not stop this user (root?)");
            return;
        }
        assert_eq!(markers(&listing), ["package.json"]);
        assert!(listing.root_files.is_empty());
        assert_eq!(listing.gaps, [gap(GapKind::Unreadable, "package.json")]);
    }

    #[test]
    fn det_05_nested_root_file_names_are_not_read() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["a/Cargo.toml"]);
        assert!(walk(dir.path(), &LARGE).unwrap().root_files.is_empty());
    }

    #[test]
    fn det_06_case_insensitive_names_are_not_read_as_markers() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("cargo.toml"),
            "[workspace]\nmembers = [\"a\"]\n",
        )
        .unwrap();
        let listing = walk(dir.path(), &LARGE).unwrap();
        assert_eq!(listing, Listing::default());
    }

    const POOL: &[&str] = &[
        "Cargo.toml",
        "package.json",
        "pnpm-workspace.yaml",
        "a/package.json",
        "a/tsconfig.json",
        "a/b/c/go.mod",
        "-x/Cargo.toml",
        "x/main.tf",
        "x/vars.tf",
        "node_modules/y/package.json",
        ".git/Cargo.toml",
        "z/README.md",
    ];

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(16))]

        #[test]
        fn det_06_creation_order_does_not_change_the_listing(
            first in prop::sample::subsequence(POOL.to_vec(), 0..=POOL.len()).prop_shuffle(),
            seed in any::<u64>(),
        ) {
            let mut second = first.clone();
            // A different creation order from the same files.
            second.rotate_left(usize::try_from(seed % (first.len() as u64 + 1)).unwrap_or(0));
            second.reverse();
            let (a, b) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
            make(a.path(), &first);
            make(b.path(), &second);
            let (listing_a, listing_b) = (walk(a.path(), &LARGE).unwrap(), walk(b.path(), &LARGE).unwrap());
            prop_assert_eq!(analyze(&listing_a), analyze(&listing_b));
            prop_assert_eq!(listing_a, listing_b);
        }
    }
}
