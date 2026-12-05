//! The only module that touches the filesystem (Spec 001, plan D-05 and D-10).
//!
//! `clippy.toml` bans the standard library's file access everywhere else.
//! The exemption below also lifts its process and network bans in this
//! module, so a test checks that this module names neither. Review checks
//! that it never calls `remove_dir_all`, `File::create`, or `std::fs::write`,
//! which could delete or overwrite user files (001-FS-04).
#![allow(clippy::disallowed_types, clippy::disallowed_methods)]

use std::ffi::OsStr;
use std::fs;
use std::io::Read;
use std::io::Write;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::{FileTypeExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use crate::detect::{Gap, GapKind, HeadFile, Listing, RelPath, RootFile, is_marker};
use crate::discover::{self, Entry};
use crate::doctor::Temporary;
use crate::error::Error;
use crate::manifest::{MAX_BYTES, PATH};

const DIRECTORY: &str = ".vegapunk";
const TEMPORARY: &str = ".vegapunk/project.toml.tmp";

/// Reads the manifest's bytes: at most [`MAX_BYTES`] plus one, so that
/// `manifest::parse` can tell a file that is too large (plan D-02, step 1).
///
/// # Errors
///
/// [`Error::NoManifest`], [`Error::WrongFileType`] for anything that is not a
/// directory or a regular file where one is expected, or [`Error::Io`].
pub fn read_manifest(root: &Path) -> Result<Vec<u8>, Error> {
    let read_error = |source| Error::Io {
        action: "read",
        path: PATH.to_owned(),
        source,
    };
    // Both checks come before anything is opened, so neither a symbolic link
    // nor a FIFO is ever opened (001-FS-01, 001-FS-03).
    expect_type(root, DIRECTORY, "a directory", fs::FileType::is_dir, false)?;
    expect_type(root, PATH, "a regular file", fs::FileType::is_file, true)?;
    let file = fs::File::open(root.join(PATH)).map_err(read_error)?;
    let kind = file.metadata().map_err(read_error)?.file_type();
    if !kind.is_file() {
        return Err(Error::WrongFileType {
            path: PATH,
            expected: "a regular file",
            found: describe(kind),
        });
    }
    let mut contents = Vec::new();
    file.take(
        u64::try_from(MAX_BYTES)
            .unwrap_or(u64::MAX)
            .saturating_add(1),
    )
    .read_to_end(&mut contents)
    .map_err(read_error)?;
    Ok(contents)
}

/// Checks the type of `root/path` without following a symbolic link, and
/// returns its metadata. `in_directory` says whether `path` is inside
/// `.vegapunk`, so that a missing manifest can say that `.vegapunk` exists
/// (002-PRJ-03).
fn expect_type(
    root: &Path,
    path: &'static str,
    expected: &'static str,
    is_expected: fn(&fs::FileType) -> bool,
    in_directory: bool,
) -> Result<fs::Metadata, Error> {
    match fs::symlink_metadata(root.join(path)) {
        Ok(metadata) if is_expected(&metadata.file_type()) => Ok(metadata),
        Ok(metadata) => Err(Error::WrongFileType {
            path,
            expected,
            found: describe(metadata.file_type()),
        }),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Err(Error::NoManifest {
            directory: in_directory,
        }),
        Err(source) => Err(Error::Io {
            action: "read",
            path: path.to_owned(),
            source,
        }),
    }
}

fn describe(kind: fs::FileType) -> &'static str {
    if kind.is_symlink() {
        "a symbolic link"
    } else if kind.is_dir() {
        "a directory"
    } else if kind.is_file() {
        "a regular file"
    } else if kind.is_fifo() {
        "a FIFO"
    } else if kind.is_socket() {
        "a socket"
    } else if kind.is_block_device() || kind.is_char_device() {
        "a device"
    } else {
        "something else"
    }
}

/// Checks that nothing named `.vegapunk` exists, not even a dangling
/// symbolic link (001-INI-04).
///
/// # Errors
///
/// [`Error::AlreadyExists`], or [`Error::Io`] if the check itself fails.
pub fn ensure_absent(root: &Path) -> Result<(), Error> {
    match fs::symlink_metadata(root.join(DIRECTORY)) {
        Ok(_) => Err(Error::AlreadyExists),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(source) => Err(Error::Io {
            action: "check",
            path: DIRECTORY.to_owned(),
            source,
        }),
    }
}

/// What is at `.vegapunk/project.toml.tmp`, left by an interrupted
/// `vegapunk config` (005-CHK-02). Nothing is opened or followed: the path
/// is looked at only inside a `.vegapunk` that is a directory, never through
/// a symbolic link (001-FS-01).
#[must_use]
pub fn temporary(root: &Path) -> Temporary {
    match fs::symlink_metadata(root.join(DIRECTORY)) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Temporary::Absent,
        Err(error) => return Temporary::Unchecked(error.to_string()),
        Ok(metadata) if !metadata.file_type().is_dir() => {
            return Temporary::Unchecked(format!("{DIRECTORY} is not a directory"));
        }
        Ok(_) => {}
    }
    match fs::symlink_metadata(root.join(TEMPORARY)) {
        Ok(_) => Temporary::Present,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Temporary::Absent,
        Err(error) => Temporary::Unchecked(error.to_string()),
    }
}

/// Which directory a path names: its device and inode.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Identity {
    device: u64,
    inode: u64,
}

/// The identity of the entry at `root`, without following a symbolic link,
/// so that a later step can tell whether the directory was moved or replaced
/// (004-INT-07).
///
/// # Errors
///
/// [`Error::Io`] if it cannot be read.
pub fn identity(root: &Path) -> Result<Identity, Error> {
    fs::symlink_metadata(root)
        .map(|metadata| Identity {
            device: metadata.dev(),
            inode: metadata.ino(),
        })
        .map_err(|source| Error::Io {
            action: "read",
            path: "the project directory".to_owned(),
            source,
        })
}

/// The streams of an interview: answers in, questions out.
pub type Streams = (Box<dyn std::io::BufRead>, Box<dyn Write>);

/// Standard input and standard error for an interview, through duplicates
/// of their descriptors (004-INT-06, ADR-007 rule 2). The standard library
/// reads a descriptor that is not open for reading as ended input, and
/// discards writes to one that is not open for writing; these report both.
/// Opened only when an interview needs them, so that other commands keep
/// their diagnostics even when no descriptor is left to duplicate.
///
/// # Errors
///
/// [`Error::Io`] when a descriptor cannot be duplicated.
pub fn interview_streams() -> Result<Streams, Error> {
    use std::os::fd::AsFd;
    let open = |path: &str, source| Error::Io {
        action: "open",
        path: path.to_owned(),
        source,
    };
    let input = std::io::stdin()
        .as_fd()
        .try_clone_to_owned()
        .map_err(|source| open("standard input", source))?;
    let output = std::io::stderr()
        .as_fd()
        .try_clone_to_owned()
        .map_err(|source| open("standard error", source))?;
    Ok((
        Box::new(std::io::BufReader::new(fs::File::from(input))),
        Box::new(fs::File::from(output)),
    ))
}

/// What `init` created, so that it can be removed if a later step fails.
#[must_use = "a created manifest must be kept or undone"]
#[derive(Debug)]
pub struct Created {
    root: PathBuf,
    /// The file this invocation created inside `.vegapunk`, if any: the
    /// temporary file until it is renamed, then the manifest.
    file: Option<&'static str>,
}

/// Creates `.vegapunk/project.toml` with `contents` (plan D-04, steps 1 to 4).
/// If any step fails, it removes what it created before returning.
///
/// # Errors
///
/// [`Error::AlreadyExists`] if `.vegapunk` appeared since it was checked,
/// [`Error::Io`] for a failed step, or [`Error::LeftBehind`] if clean-up failed too.
pub fn create_manifest(root: &Path, contents: &[u8]) -> Result<Created, Error> {
    match fs::create_dir(root.join(DIRECTORY)) {
        Ok(()) => {}
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(Error::AlreadyExists);
        }
        Err(source) => {
            return Err(Error::Io {
                action: "create",
                path: DIRECTORY.to_owned(),
                source,
            });
        }
    }
    let mut created = Created {
        root: root.to_path_buf(),
        file: None,
    };
    match publish(root, contents, &mut created.file) {
        Ok(()) => Ok(created),
        Err(cause) => Err(match created.undo() {
            Ok(()) => cause,
            Err(left) => Error::LeftBehind {
                cause: Box::new(cause),
                left,
            },
        }),
    }
}

/// Plan D-04, steps 2 to 4: write a temporary file, rename it, and sync both
/// directories, so the manifest is never partial and survives a crash.
/// `created` records the file that exists at each point, for clean-up.
fn publish(root: &Path, contents: &[u8], created: &mut Option<&'static str>) -> Result<(), Error> {
    let step = |action: &'static str, path: &str| {
        let path = path.to_owned();
        move |source| Error::Io {
            action,
            path,
            source,
        }
    };
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(root.join(TEMPORARY))
        .map_err(step("create", TEMPORARY))?;
    *created = Some(TEMPORARY);
    file.write_all(contents).map_err(step("write", TEMPORARY))?;
    file.sync_all().map_err(step("write", TEMPORARY))?;
    fs::rename(root.join(TEMPORARY), root.join(PATH)).map_err(step("rename", TEMPORARY))?;
    *created = Some(PATH);
    sync_directory(&root.join(DIRECTORY)).map_err(step("sync", DIRECTORY))?;
    sync_directory(root).map_err(step("sync", "the project directory"))
}

fn sync_directory(directory: &Path) -> std::io::Result<()> {
    fs::File::open(directory)?.sync_all()
}

impl Created {
    /// Keeps the manifest: `init` succeeded.
    pub fn keep(self) {
        let _ = self;
    }

    /// Removes the manifest and the `.vegapunk` directory, never recursively
    /// (001-FS-04).
    ///
    /// # Errors
    ///
    /// The names of what could not be removed.
    pub fn undo(self) -> Result<(), Vec<String>> {
        let mut left = Vec::new();
        // Only the file this invocation created: a failure before it existed
        // must not claim that something was left behind.
        if let Some(file) = self.file {
            match fs::remove_file(self.root.join(file)) {
                Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                    left.push(file.to_owned());
                }
                _ => {}
            }
        }
        // `remove_dir` removes only an empty directory, so it can never
        // delete something `init` did not create (001-FS-04).
        match fs::remove_dir(self.root.join(DIRECTORY)) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => {
                left.push(DIRECTORY.to_owned());
            }
            _ => {}
        }
        if left.is_empty() { Ok(()) } else { Err(left) }
    }
}

/// The owner and group of a file (002-CMD-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Owner {
    /// The user ID.
    pub user: u32,
    /// The group ID.
    pub group: u32,
}

/// Why `vegapunk config` does not replace the manifest (002-CMD-06).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// The manifest has other hard links, which a rename would separate.
    Links,
    /// The manifest's owner or group differs from that of a new file, which
    /// a rename would change.
    Owner,
}

/// Whether the manifest's owner and group are those of a new file, so that
/// replacing it changes neither (002-CMD-06). A new file's are known only
/// once it exists.
///
/// # Errors
///
/// [`Refusal::Owner`].
pub fn check_owner(manifest: Owner, temporary: Owner) -> Result<(), Refusal> {
    if manifest == temporary {
        Ok(())
    } else {
        Err(Refusal::Owner)
    }
}

/// Replaces `.vegapunk/project.toml` with `contents` through a new temporary
/// file and a rename, keeping the manifest's permission bits (plan D-04).
///
/// # Errors
///
/// Before the rename, the manifest is unchanged and the temporary file
/// removed: [`Error::NoManifest`] or [`Error::WrongFileType`] for the checks
/// of 001-FS-01, [`Error::StaleTemporary`] if anything is at the temporary
/// path, [`Error::Unreplaceable`], [`Error::Io`], or [`Error::LeftBehind`] if
/// the temporary file could not be removed. After the rename,
/// [`Error::AfterChange`] if `.vegapunk` could not be flushed to disk.
pub fn replace_manifest(root: &Path, contents: &[u8]) -> Result<(), Error> {
    expect_type(root, DIRECTORY, "a directory", fs::FileType::is_dir, false)?;
    let manifest = expect_type(root, PATH, "a regular file", fs::FileType::is_file, true)?;
    if manifest.nlink() > 1 {
        return Err(Error::Unreplaceable(Refusal::Links));
    }
    // `create_new` fails on any existing entry, dangling links included, so
    // nothing found there is ever opened or removed. Mode 0600 until the
    // manifest's own bits are set, so the file is never more open than both.
    let file = match fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(root.join(TEMPORARY))
    {
        Ok(file) => file,
        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
            return Err(Error::StaleTemporary);
        }
        Err(source) => {
            return Err(Error::Io {
                action: "create",
                path: TEMPORARY.to_owned(),
                source,
            });
        }
    };
    if let Err(cause) = publish_replacement(root, file, &manifest, contents) {
        return Err(after_cleanup(cause, fs::remove_file(root.join(TEMPORARY))));
    }
    sync_directory(&root.join(DIRECTORY)).map_err(|source| Error::AfterChange {
        cause: Box::new(Error::Io {
            action: "sync",
            path: DIRECTORY.to_owned(),
            source,
        }),
        durable: false,
    })
}

/// The error for a failure before the rename, once the temporary file was
/// removed, or not (002-CMD-08). Apart from the filesystem, so that tests
/// can give it a removal that fails.
fn after_cleanup(cause: Error, removal: std::io::Result<()>) -> Error {
    match removal {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Error::LeftBehind {
            cause: Box::new(cause),
            left: vec![TEMPORARY.to_owned()],
        },
        _ => cause,
    }
}

/// Plan D-04, steps 3 to 5, on the temporary file this invocation created.
fn publish_replacement(
    root: &Path,
    mut file: fs::File,
    manifest: &fs::Metadata,
    contents: &[u8],
) -> Result<(), Error> {
    let step = |action: &'static str| {
        move |source| Error::Io {
            action,
            path: TEMPORARY.to_owned(),
            source,
        }
    };
    let temporary = file.metadata().map_err(step("create"))?;
    let owner = |metadata: &fs::Metadata| Owner {
        user: metadata.uid(),
        group: metadata.gid(),
    };
    check_owner(owner(manifest), owner(&temporary)).map_err(Error::Unreplaceable)?;
    file.set_permissions(fs::Permissions::from_mode(manifest.mode() & 0o777))
        .map_err(step("create"))?;
    file.write_all(contents).map_err(step("write"))?;
    file.sync_all().map_err(step("write"))?;
    // A new file can get access rules the old one lacks, such as an access
    // control list `.vegapunk` passes to new files. Vegapunk never publishes
    // a manifest it cannot read back.
    fs::File::open(root.join(TEMPORARY)).map_err(step("read back"))?;
    fs::rename(root.join(TEMPORARY), root.join(PATH)).map_err(step("rename"))
}

/// How much detection may read (001-DET-05, 003-DIS-05).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Limits {
    /// Directory entries the walk lists, every entry counted.
    pub entries: usize,
    /// Bytes read from a file whose contents are checked.
    pub file_bytes: u64,
    /// Entries listed in each listed hidden directory, counted apart from
    /// the walk's.
    pub hidden_entries: usize,
}

/// The limits documented in `docs/project.md`.
pub const LIMITS: Limits = Limits {
    entries: 100_000,
    file_bytes: 1024 * 1024,
    hidden_entries: 1_000,
};

/// The most Vegapunk reads of `.git/HEAD` (003-VCS-02).
pub const HEAD_BYTES: usize = 1024;

/// Directories that are never entered, besides hidden ones (001-DET-01).
pub(crate) const SKIPPED: &[&[u8]] = &[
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

/// Lists the markers below `root`, within `limits` (plan D-05), without
/// entering the directories in `exclude`, which must be sorted (002-DET-01).
/// It also lists the listed hidden directories, collects the entries that
/// match a discovery marker, and reads `.git/HEAD` (Spec 003, plan D-02).
///
/// # Errors
///
/// Only when `root` itself cannot be listed: then detection has nothing to
/// report (001-DET-05).
pub fn walk(root: &Path, limits: &Limits, exclude: &[String]) -> Result<Listing, Error> {
    let mut listing = Listing::default();
    let mut remaining = limits.entries;
    let mut pending = vec![RelPath::root()];
    // Set when the walk's budget runs out: from then on, only the listed
    // hidden directories already found are listed, with their own budget.
    let mut stopped = false;
    while let Some(directory) = pending.pop() {
        // A listed hidden directory has a budget of its own, and the walk
        // goes on past it (003-DIS-05, 003-DET-01).
        let hidden = directory.has_hidden_component();
        if stopped && !hidden {
            continue;
        }
        let budget = if hidden {
            limits.hidden_entries
        } else {
            remaining
        };
        let entries = match list(&absolute(root, &directory), budget, directory.is_root()) {
            Listed::Entries(entries) => entries,
            Listed::OverBudget => {
                listing.gaps.push(Gap {
                    kind: GapKind::EntryLimit,
                    path: directory,
                });
                stopped |= !hidden;
                continue;
            }
            Listed::Failed(source, _) if directory.is_root() => {
                return Err(Error::Io {
                    action: "list",
                    path: "the project directory".to_owned(),
                    source,
                });
            }
            Listed::Failed(_, listed) => {
                // The entries listed before the failure were work done, so
                // they count, even though none of them is used.
                remaining = remaining.saturating_sub(cost(hidden, listed));
                listing.gaps.push(Gap {
                    kind: GapKind::Unreadable,
                    path: directory,
                });
                continue;
            }
        };
        remaining = remaining.saturating_sub(cost(hidden, entries.len()));
        let mut subdirectories = Vec::new();
        for entry in entries {
            let path = join(&directory, &entry.name);
            match entry.kind {
                EntryKind::Directory if !excluded(exclude, &path) => {
                    if discover::marker(&directory, &entry.name, Entry::Directory).is_some() {
                        listing.discovered.push((path.clone(), Entry::Directory));
                    }
                    if enter(&path, &entry.name) {
                        subdirectories.push(path);
                    }
                }
                EntryKind::File => {
                    // Spec 001's markers never count in a hidden directory.
                    if !hidden && is_marker(&entry.name) {
                        if directory.is_root() {
                            read_root_file(root, &entry.name, limits, &mut listing);
                        }
                        listing.markers.push(path.clone());
                    }
                    if discover::marker(&directory, &entry.name, Entry::File).is_some() {
                        listing.discovered.push((path.clone(), Entry::File));
                    }
                    if directory.as_bytes() == b".git" && entry.name == b"HEAD" {
                        listing.head = read_head(&absolute(root, &path));
                    }
                }
                // An exclusion has an effect only where the walk would have
                // entered the directory or taken it as evidence (005-DET-01).
                EntryKind::Directory
                    if enter(&path, &entry.name)
                        || discover::marker(&directory, &entry.name, Entry::Directory)
                            .is_some() =>
                {
                    listing.excluded.push(path);
                }
                EntryKind::Directory | EntryKind::Other => {}
            }
        }
        // Visit subdirectories in sorted order: the stack pops the last first.
        pending.extend(subdirectories.into_iter().rev());
    }
    Ok(listing)
}

/// What listing a directory of `listed` entries costs the walk's budget:
/// nothing for a listed hidden directory, which has a limit of its own
/// (003-DIS-05).
const fn cost(hidden: bool, listed: usize) -> usize {
    if hidden { 0 } else { listed }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EntryKind {
    Directory,
    File,
    Other,
}

struct Named {
    name: Vec<u8>,
    kind: EntryKind,
}

enum Listed {
    /// Every entry, sorted by name bytes.
    Entries(Vec<Named>),
    /// The directory has more entries than the budget left.
    OverBudget,
    /// Listing failed, at the start or partway, after listing this many entries.
    Failed(std::io::Error, usize),
}

/// Lists a whole directory, or nothing: a partial listing would depend on the
/// order the operating system returns entries in. To learn that a directory
/// has more entries than `budget`, it reads one more.
///
/// In the project directory, `.vegapunk` is not counted: `init` reports a
/// detection made before creating it, and `project` must find the same.
fn list(directory: &Path, budget: usize, is_root: bool) -> Listed {
    match fs::read_dir(directory) {
        Ok(reader) => collect(
            reader.map(|entry| {
                entry.map(|entry| {
                    // `DirEntry::file_type` does not follow symbolic links.
                    let kind = entry.file_type().map(|kind| {
                        if kind.is_dir() {
                            EntryKind::Directory
                        } else if kind.is_file() {
                            EntryKind::File
                        } else {
                            EntryKind::Other
                        }
                    });
                    (entry.file_name().into_vec(), kind)
                })
            }),
            budget,
            is_root,
        ),
        Err(error) => Listed::Failed(error, 0),
    }
}

/// A listed name and its type, or the error reading the type.
type RawEntry = (Vec<u8>, std::io::Result<EntryKind>);

/// The counting part of [`list`], apart from the filesystem so that tests
/// can inject errors.
fn collect(
    raw: impl Iterator<Item = std::io::Result<RawEntry>>,
    budget: usize,
    is_root: bool,
) -> Listed {
    let mut entries = Vec::new();
    let mut listed = 0;
    let mut failure = None;
    for entry in raw {
        let (name, kind) = match entry {
            Ok(entry) => entry,
            // The listing itself broke off: nothing after it can be read.
            Err(error) => return Listed::Failed(error, listed),
        };
        if is_root && name == DIRECTORY.as_bytes() {
            continue;
        }
        if listed == budget {
            return Listed::OverBudget;
        }
        listed += 1;
        match kind {
            Ok(kind) => entries.push(Named { name, kind }),
            // The directory fails, but listing goes on, so that the budget it
            // uses does not depend on where this entry came (001-DET-06).
            Err(error) => {
                failure.get_or_insert(error);
            }
        }
    }
    if let Some(error) = failure {
        return Listed::Failed(error, listed);
    }
    entries.sort_by(|a, b| a.name.cmp(&b.name));
    Listed::Entries(entries)
}

/// Whether `path` is one of the sorted `exclude` paths, compared as bytes
/// (002-DET-01). A file is never looked up, so an excluded name never hides
/// a file (002-DET-02).
fn excluded(exclude: &[String], path: &RelPath) -> bool {
    exclude
        .binary_search_by(|excluded| excluded.as_bytes().cmp(path.as_bytes()))
        .is_ok()
}

/// Whether the walk would enter the directory at `path` (005-DET-01).
#[must_use]
pub fn entered(path: &RelPath) -> bool {
    enter(path, path.file_name())
}

/// Whether the walk enters the directory at `path`, named `name`: a listed
/// hidden directory, or a directory with no hidden component whose name is
/// not skipped (001-DET-01, 003-DIS-05).
fn enter(path: &RelPath, name: &[u8]) -> bool {
    if discover::LISTED_HIDDEN
        .iter()
        .any(|listed| listed.as_bytes() == path.as_bytes())
    {
        return true;
    }
    !path.has_hidden_component() && !SKIPPED.contains(&name)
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

/// Reads `.git/HEAD`: a regular file with one link, checked on the open
/// handle, of at most [`HEAD_BYTES`] (003-VCS-02, 003-FS-01).
fn read_head(path: &Path) -> HeadFile {
    let read = || -> std::io::Result<Vec<u8>> {
        let file = fs::File::open(path)?;
        let metadata = file.metadata()?;
        if !metadata.is_file() || metadata.nlink() != 1 {
            return Err(std::io::Error::other("not a regular file with one link"));
        }
        let mut contents = Vec::new();
        let limit = u64::try_from(HEAD_BYTES).unwrap_or(u64::MAX);
        file.take(limit.saturating_add(1))
            .read_to_end(&mut contents)?;
        Ok(contents)
    };
    match read() {
        Ok(contents) if contents.len() <= HEAD_BYTES => HeadFile::Read(contents),
        Ok(_) | Err(_) => HeadFile::Unusable,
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
    use std::process::Command;

    use proptest::prelude::*;

    use super::*;
    use crate::detect::analyze;

    const LARGE: Limits = Limits {
        entries: 1_000,
        file_bytes: 1024,
        hidden_entries: 1_000,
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
        let listing = walk(dir.path(), &LARGE, &[]).unwrap();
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
        let listing = walk(dir.path(), &LARGE, &[]).unwrap();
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
        let listing = walk(dir.path(), &LARGE, &[]).unwrap();
        // No marker counts; `.git` itself is now Git's evidence (Spec 003).
        assert_eq!(
            listing,
            Listing {
                discovered: vec![(RelPath::from_bytes(b".git".to_vec()), Entry::Directory)],
                ..Listing::default()
            }
        );
    }

    #[test]
    fn det_01_hidden_files_are_still_examined() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &[".tf", "x/.tf"]);
        assert!(walk(dir.path(), &LARGE, &[]).unwrap().markers.is_empty());
    }

    #[test]
    fn det_01_deep_markers_are_found() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["a/b/c/d/e/f/Cargo.toml"]);
        let listing = walk(dir.path(), &LARGE, &[]).unwrap();
        assert_eq!(markers(&listing), ["a/b/c/d/e/f/Cargo.toml"]);
    }

    #[test]
    fn det_02_only_regular_files_are_markers() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("package.json")).unwrap();
        mkfifo(&dir.path().join("Cargo.toml"));
        let listing = walk(dir.path(), &LARGE, &[]).unwrap();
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
        let listing = walk(dir.path(), &limits, &[]).unwrap();
        assert!(listing.markers.is_empty());
        assert_eq!(listing.gaps, [gap(GapKind::EntryLimit, "a")]);
    }

    fn good(name: &str) -> std::io::Result<RawEntry> {
        Ok((name.as_bytes().to_vec(), Ok(EntryKind::File)))
    }

    fn broken(name: &str) -> std::io::Result<RawEntry> {
        Ok((
            name.as_bytes().to_vec(),
            Err(std::io::Error::other("vanished")),
        ))
    }

    #[test]
    fn det_06_an_entry_whose_type_fails_counts_wherever_it_comes() {
        // The budget a failing directory uses must not depend on where the
        // bad entry came in the listing (001-DET-06).
        for order in [
            [broken("x"), good("a"), good("b")],
            [good("a"), broken("x"), good("b")],
            [good("a"), good("b"), broken("x")],
        ] {
            assert!(matches!(
                collect(order.into_iter(), 10, false),
                Listed::Failed(_, 3)
            ));
        }
        for order in [
            [broken("x"), good("a"), good("b")],
            [good("a"), good("b"), broken("x")],
        ] {
            assert!(matches!(
                collect(order.into_iter(), 2, false),
                Listed::OverBudget
            ));
        }
    }

    #[test]
    fn det_05_own_directory_does_not_count() {
        // `init` reports a detection made before `.vegapunk` exists; `project`
        // must see the same result afterwards (AC-006).
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["Cargo.toml", "a/package.json"]);
        let limits = Limits {
            entries: 3,
            ..LARGE
        };
        let before = walk(dir.path(), &limits, &[]).unwrap();
        assert!(before.gaps.is_empty());
        make(dir.path(), &[".vegapunk/project.toml"]);
        assert_eq!(walk(dir.path(), &limits, &[]).unwrap(), before);
    }

    #[test]
    fn det_05_budget_allows_exactly_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["node_modules/x", "a/Cargo.toml"]);
        let limits = Limits {
            entries: 3,
            ..LARGE
        };
        let listing = walk(dir.path(), &limits, &[]).unwrap();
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
        let listing = walk(dir.path(), &limits, &[]).unwrap();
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
        let listing = walk(dir.path(), &limits, &[]).unwrap();
        assert_eq!(
            listing,
            Listing {
                gaps: vec![gap(GapKind::EntryLimit, ".")],
                ..Listing::default()
            }
        );
    }

    fn excluded(paths: &[&str]) -> Vec<String> {
        let mut paths: Vec<String> = paths.iter().map(|path| (*path).to_owned()).collect();
        paths.sort_unstable();
        paths
    }

    fn sorted_markers(listing: &Listing) -> Vec<String> {
        let mut found = markers(listing);
        found.sort_unstable();
        found
    }

    fn met(listing: &Listing) -> Vec<String> {
        listing.excluded.iter().map(RelPath::display).collect()
    }

    #[test]
    fn s005_det_01_met_exclusions() {
        let dir = tempfile::tempdir().unwrap();
        make(
            dir.path(),
            &[
                "Cargo.toml",
                "tests/fixtures/a/package.json",
                "node_modules/x/y",
                ".vscode/settings.json",
                ".github/workflows/ci.yml",
                ".jj/repo",
            ],
        );
        let exclude = excluded(&[
            ".github",
            ".jj",
            ".vscode",
            "Cargo.toml",
            "missing",
            "node_modules",
            "node_modules/x",
            "tests/fixtures",
        ]);
        let listing = walk(dir.path(), &LARGE, &exclude).unwrap();
        // `.github` is entered, `.jj` is evidence, `tests/fixtures` is
        // entered; the rest would never have been entered.
        assert_eq!(met(&listing), [".github", ".jj", "tests/fixtures"]);
        // What the walk saw otherwise, stated independently of the walk.
        assert_eq!(markers(&listing), ["Cargo.toml"]);
        let discovered: Vec<String> = listing
            .discovered
            .iter()
            .map(|(path, _)| path.display())
            .collect();
        assert!(discovered.is_empty(), "{discovered:?}");
        // Nothing else changes.
        let mut plain = walk(dir.path(), &LARGE, &exclude).unwrap();
        plain.excluded.clear();
        let mut expected = listing.clone();
        expected.excluded.clear();
        assert_eq!(plain, expected);
    }

    #[test]
    fn s005_det_01_nested_exclusion_is_never_met() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["a/b/package.json"]);
        let listing = walk(dir.path(), &LARGE, &excluded(&["a", "a/b"])).unwrap();
        assert_eq!(met(&listing), ["a"]);
    }

    #[test]
    fn s005_det_01_entered() {
        let entered = |text: &str| super::entered(&RelPath::from_bytes(text.as_bytes().to_vec()));
        for path in [".github", ".github/workflows", ".git", "src", "a/b"] {
            assert!(entered(path), "{path}");
        }
        for path in [
            ".vscode",
            ".github/workflows/x",
            "node_modules",
            "a/target",
            "a/.x",
        ] {
            assert!(!entered(path), "{path}");
        }
    }

    #[test]
    fn chk_02_temporary() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(temporary(dir.path()), Temporary::Absent);
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        assert_eq!(temporary(dir.path()), Temporary::Absent);
        let path = dir.path().join(TEMPORARY);
        fs::write(&path, "").unwrap();
        assert_eq!(temporary(dir.path()), Temporary::Present);
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        assert_eq!(temporary(dir.path()), Temporary::Present);
        fs::remove_dir(&path).unwrap();
        std::os::unix::fs::symlink("nowhere", &path).unwrap();
        assert_eq!(temporary(dir.path()), Temporary::Present);
        fs::remove_file(&path).unwrap();
        mkfifo(&path);
        let root = dir.path().to_path_buf();
        assert_eq!(
            within_five_seconds(move || temporary(&root)),
            Temporary::Present
        );
    }

    #[test]
    fn chk_02_temporary_that_cannot_be_checked() {
        if !permissions_apply() {
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        let vegapunk = dir.path().join(".vegapunk");
        fs::create_dir(&vegapunk).unwrap();
        fs::set_permissions(&vegapunk, fs::Permissions::from_mode(0o600)).unwrap();
        let inside = temporary(dir.path());
        fs::set_permissions(&vegapunk, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(inside, Temporary::Unchecked(_)), "{inside:?}");
        let project = dir.path().join("project");
        fs::create_dir(&project).unwrap();
        fs::set_permissions(&project, fs::Permissions::from_mode(0o600)).unwrap();
        let outside = temporary(&project);
        fs::set_permissions(&project, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(matches!(outside, Temporary::Unchecked(_)), "{outside:?}");
    }

    #[test]
    fn chk_02_temporary_never_follows_vegapunk() {
        let dir = tempfile::tempdir().unwrap();
        let elsewhere = dir.path().join("elsewhere");
        make(&elsewhere, &["project.toml.tmp"]);
        let project = dir.path().join("project");
        fs::create_dir(&project).unwrap();
        std::os::unix::fs::symlink(&elsewhere, project.join(".vegapunk")).unwrap();
        assert_eq!(
            temporary(&project),
            Temporary::Unchecked(".vegapunk is not a directory".to_owned())
        );
        fs::remove_file(project.join(".vegapunk")).unwrap();
        fs::write(project.join(".vegapunk"), "").unwrap();
        assert_eq!(
            temporary(&project),
            Temporary::Unchecked(".vegapunk is not a directory".to_owned())
        );
    }

    #[test]
    fn s002_det_01_excluded_directory_is_not_entered() {
        let dir = tempfile::tempdir().unwrap();
        make(
            dir.path(),
            &[
                "Cargo.toml",
                "tests/fixtures/app/package.json",
                "tests/unit/go.mod",
            ],
        );
        let listing = walk(dir.path(), &LARGE, &excluded(&["tests/fixtures"])).unwrap();
        assert_eq!(
            sorted_markers(&listing),
            ["Cargo.toml", "tests/unit/go.mod"]
        );
        assert!(listing.gaps.is_empty());
    }

    #[test]
    fn s002_det_01_budget_pair() {
        // The root lists `Cargo.toml` and `fixtures`; the 50 entries inside
        // `fixtures` are never listed, so they cost nothing.
        let dir = tempfile::tempdir().unwrap();
        let mut files = vec!["Cargo.toml".to_owned()];
        files.extend((0..50).map(|n| format!("fixtures/f{n}")));
        make(
            dir.path(),
            &files.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        let limits = Limits {
            entries: 2,
            ..LARGE
        };
        let exclude = excluded(&["fixtures"]);
        let at_budget = walk(dir.path(), &limits, &exclude).unwrap();
        assert_eq!(markers(&at_budget), ["Cargo.toml"]);
        assert!(at_budget.gaps.is_empty());
        // One more root entry: `fixtures` still counts once, so this is over.
        make(dir.path(), &["one-more"]);
        let over = walk(dir.path(), &limits, &exclude).unwrap();
        assert_eq!(over.gaps, [gap(GapKind::EntryLimit, ".")]);
        assert!(over.markers.is_empty());
    }

    #[test]
    fn s002_det_01_unreadable_excluded_directory_is_no_gap() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["secret/Cargo.toml", "z/go.mod"]);
        let secret = dir.path().join("secret");
        fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();
        let readable = fs::read_dir(&secret).is_ok();
        let listing = walk(dir.path(), &LARGE, &excluded(&["secret"]));
        fs::set_permissions(&secret, fs::Permissions::from_mode(0o755)).unwrap();
        if readable {
            eprintln!("skipped: permissions do not stop this user (root?)");
            return;
        }
        let listing = listing.unwrap();
        assert_eq!(markers(&listing), ["z/go.mod"]);
        assert!(listing.gaps.is_empty());
    }

    #[test]
    fn s002_det_01_prefix_of_a_sibling_is_not_excluded() {
        let dir = tempfile::tempdir().unwrap();
        make(
            dir.path(),
            &[
                "app/package.json",
                "app2/package.json",
                "app-x/go.mod",
                "ap/go.mod",
            ],
        );
        let listing = walk(dir.path(), &LARGE, &excluded(&["app"])).unwrap();
        assert_eq!(
            sorted_markers(&listing),
            ["ap/go.mod", "app-x/go.mod", "app2/package.json"]
        );
    }

    #[test]
    fn s002_det_01_nested_path_is_excluded() {
        let dir = tempfile::tempdir().unwrap();
        make(
            dir.path(),
            &["a/b/go.mod", "a/c/go.mod", "b/go.mod", "a/b2/go.mod"],
        );
        let listing = walk(dir.path(), &LARGE, &excluded(&["a/b", "zzz"])).unwrap();
        assert_eq!(
            sorted_markers(&listing),
            ["a/b2/go.mod", "a/c/go.mod", "b/go.mod"]
        );
    }

    #[test]
    fn s002_det_01_case_must_match() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["fixtures/go.mod"]);
        let listing = walk(dir.path(), &LARGE, &excluded(&["Fixtures"])).unwrap();
        assert_eq!(markers(&listing), ["fixtures/go.mod"]);
    }

    #[test]
    fn s002_det_02_missing_path_and_file_are_no_op() {
        let dir = tempfile::tempdir().unwrap();
        make(
            dir.path(),
            &["a/go.mod", "b/package.json", "node_modules/x/go.mod"],
        );
        let plain = walk(dir.path(), &LARGE, &[]).unwrap();
        let exclude = excluded(&["missing", "a/go.mod", "node_modules", ".git"]);
        assert_eq!(walk(dir.path(), &LARGE, &exclude).unwrap(), plain);
    }

    #[test]
    fn s002_det_02_excluded_file_name_is_still_read() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["Cargo.toml", "a/Cargo.toml"]);
        fs::write(
            dir.path().join("Cargo.toml"),
            "[workspace]\nmembers = [\"a\"]\n",
        )
        .unwrap();
        let plain = walk(dir.path(), &LARGE, &[]).unwrap();
        assert_eq!(plain.root_files.len(), 1);
        let exclude = excluded(&["Cargo.toml"]);
        assert_eq!(walk(dir.path(), &LARGE, &exclude).unwrap(), plain);
    }

    /// A project directory with `.vegapunk/project.toml` holding `contents`.
    fn with_manifest(contents: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(DIRECTORY)).unwrap();
        fs::write(dir.path().join(PATH), contents).unwrap();
        dir
    }

    fn temporary_is_absent(root: &Path) -> bool {
        fs::symlink_metadata(root.join(TEMPORARY)).is_err()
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

    #[test]
    fn cmd_06_check_owner() {
        let me = Owner {
            user: 501,
            group: 20,
        };
        assert_eq!(check_owner(me, me), Ok(()));
        for other in [
            Owner { user: 0, ..me },
            Owner { group: 0, ..me },
            Owner { user: 0, group: 0 },
        ] {
            assert_eq!(check_owner(other, me), Err(Refusal::Owner), "{other:?}");
            assert_eq!(check_owner(me, other), Err(Refusal::Owner), "{other:?}");
        }
    }

    #[test]
    fn cmd_08_cleanup_outcomes() {
        let cause = || Error::StaleTemporary;
        assert!(matches!(
            after_cleanup(cause(), Ok(())),
            Error::StaleTemporary
        ));
        let gone = std::io::Error::from(std::io::ErrorKind::NotFound);
        assert!(matches!(
            after_cleanup(cause(), Err(gone)),
            Error::StaleTemporary
        ));
        let denied = std::io::Error::from(std::io::ErrorKind::PermissionDenied);
        match after_cleanup(cause(), Err(denied)) {
            Error::LeftBehind { cause, left } => {
                assert!(matches!(*cause, Error::StaleTemporary));
                assert_eq!(left, [TEMPORARY]);
            }
            other => assert!(matches!(other, Error::LeftBehind { .. }), "{other:?}"),
        }
    }

    #[test]
    fn cmd_05_replaces_atomically() {
        let dir = with_manifest("old\n");
        let inode = |dir: &Path| fs::metadata(dir.join(PATH)).unwrap().ino();
        let before = inode(dir.path());
        replace_manifest(dir.path(), b"new\n").unwrap();
        assert_eq!(fs::read(dir.path().join(PATH)).unwrap(), b"new\n");
        // A new file was renamed into place; the old one was not rewritten.
        assert_ne!(inode(dir.path()), before);
        assert!(temporary_is_absent(dir.path()));
        let names: Vec<_> = fs::read_dir(dir.path().join(DIRECTORY))
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(names, ["project.toml"]);
    }

    #[test]
    fn cmd_05_keeps_the_permission_bits() {
        // 0o664 and 0o777 would lose bits to a typical umask if the mode were
        // set at creation; it is set on the open file instead.
        for mode in [0o600, 0o640, 0o664, 0o777, 0o400] {
            let dir = with_manifest("old\n");
            let manifest = dir.path().join(PATH);
            fs::set_permissions(&manifest, fs::Permissions::from_mode(mode)).unwrap();
            replace_manifest(dir.path(), b"new\n").unwrap();
            let after = fs::metadata(&manifest).unwrap().permissions().mode() & 0o777;
            assert_eq!(after, mode, "{mode:o}");
            assert_eq!(fs::read(&manifest).unwrap(), b"new\n");
        }
    }

    #[test]
    fn cmd_05_temporary_path_taken() {
        let dir = with_manifest("old\n");
        let temporary = dir.path().join(TEMPORARY);
        let check = |describe: &str| {
            let error = replace_manifest(dir.path(), b"new\n").unwrap_err();
            assert!(
                matches!(error, Error::StaleTemporary),
                "{describe}: {error:?}"
            );
            assert_eq!(
                fs::read(dir.path().join(PATH)).unwrap(),
                b"old\n",
                "{describe}"
            );
        };
        fs::write(&temporary, b"someone's").unwrap();
        check("a file");
        assert_eq!(fs::read(&temporary).unwrap(), b"someone's");
        fs::remove_file(&temporary).unwrap();
        fs::create_dir(&temporary).unwrap();
        fs::write(temporary.join("inside"), b"x").unwrap();
        check("a directory");
        assert_eq!(fs::read(temporary.join("inside")).unwrap(), b"x");
        fs::remove_dir_all(&temporary).unwrap();
        std::os::unix::fs::symlink(dir.path().join("nowhere"), &temporary).unwrap();
        check("a dangling link");
        assert!(
            fs::symlink_metadata(&temporary)
                .unwrap()
                .file_type()
                .is_symlink()
        );
        assert!(!dir.path().join("nowhere").exists());
    }

    #[test]
    fn cmd_06_hard_link_is_refused() {
        let dir = with_manifest("old\n");
        let other = dir.path().join("other.toml");
        fs::hard_link(dir.path().join(PATH), &other).unwrap();
        let error = replace_manifest(dir.path(), b"new\n").unwrap_err();
        assert!(
            matches!(error, Error::Unreplaceable(Refusal::Links)),
            "{error:?}"
        );
        assert_eq!(fs::read(dir.path().join(PATH)).unwrap(), b"old\n");
        assert_eq!(fs::read(&other).unwrap(), b"old\n");
        assert!(temporary_is_absent(dir.path()));
    }

    #[test]
    fn cmd_08_failure_before_the_temporary_file_creates_nothing() {
        let dir = with_manifest("old\n");
        let vegapunk = dir.path().join(DIRECTORY);
        fs::set_permissions(&vegapunk, fs::Permissions::from_mode(0o555)).unwrap();
        let result = replace_manifest(dir.path(), b"new\n");
        fs::set_permissions(&vegapunk, fs::Permissions::from_mode(0o755)).unwrap();
        if !permissions_apply() {
            eprintln!("skipped: permissions do not stop this user (root?)");
            return;
        }
        let error = result.unwrap_err();
        assert!(
            error
                .to_string()
                .starts_with("error: could not create .vegapunk/project.toml.tmp: "),
            "{error}"
        );
        assert_eq!(fs::read(dir.path().join(PATH)).unwrap(), b"old\n");
        assert!(temporary_is_absent(dir.path()));
    }

    #[test]
    fn cmd_08_failed_directory_sync_reports_the_change() {
        // Without read permission, `.vegapunk` can still be written to, but
        // not opened to sync it.
        let dir = with_manifest("old\n");
        let vegapunk = dir.path().join(DIRECTORY);
        fs::set_permissions(&vegapunk, fs::Permissions::from_mode(0o333)).unwrap();
        let result = replace_manifest(dir.path(), b"new\n");
        fs::set_permissions(&vegapunk, fs::Permissions::from_mode(0o755)).unwrap();
        if !permissions_apply() {
            eprintln!("skipped: permissions do not stop this user (root?)");
            return;
        }
        let error = result.unwrap_err();
        assert!(
            matches!(error, Error::AfterChange { durable: false, .. }),
            "{error:?}"
        );
        assert_eq!(fs::read(dir.path().join(PATH)).unwrap(), b"new\n");
        assert!(temporary_is_absent(dir.path()));
    }

    #[test]
    fn s002_fs_01_wrong_types_are_refused() {
        let target = with_manifest("old\n");
        // `.vegapunk` as a symbolic link to a real project's.
        let dir = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(target.path().join(DIRECTORY), dir.path().join(DIRECTORY))
            .unwrap();
        let error = replace_manifest(dir.path(), b"new\n").unwrap_err();
        assert!(matches!(error, Error::WrongFileType { .. }), "{error:?}");
        // The manifest as a symbolic link.
        let linked = tempfile::tempdir().unwrap();
        fs::create_dir(linked.path().join(DIRECTORY)).unwrap();
        std::os::unix::fs::symlink(target.path().join(PATH), linked.path().join(PATH)).unwrap();
        let error = replace_manifest(linked.path(), b"new\n").unwrap_err();
        assert!(matches!(error, Error::WrongFileType { .. }), "{error:?}");
        assert!(temporary_is_absent(linked.path()));
        // `.vegapunk` as a file.
        let file = tempfile::tempdir().unwrap();
        fs::write(file.path().join(DIRECTORY), b"").unwrap();
        let error = replace_manifest(file.path(), b"new\n").unwrap_err();
        assert!(matches!(error, Error::WrongFileType { .. }), "{error:?}");
        assert_eq!(fs::read(target.path().join(PATH)).unwrap(), b"old\n");
        assert!(temporary_is_absent(target.path()));
    }

    #[test]
    fn s002_prj_03_vegapunk_without_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let error = read_manifest(dir.path()).unwrap_err();
        assert!(
            matches!(error, Error::NoManifest { directory: false }),
            "{error:?}"
        );
        fs::create_dir(dir.path().join(DIRECTORY)).unwrap();
        let error = read_manifest(dir.path()).unwrap_err();
        assert!(
            matches!(error, Error::NoManifest { directory: true }),
            "{error:?}"
        );
    }

    #[test]
    fn s002_det_01_only_the_exact_vegapunk_name_is_exempt() {
        // `.Vegapunk` is not the project's own `.vegapunk`, even where the
        // filesystem would find one by the other's name.
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &[".Vegapunk/project.toml", "Cargo.toml"]);
        let limits = Limits {
            entries: 1,
            ..LARGE
        };
        let listing = walk(dir.path(), &limits, &[]).unwrap();
        assert_eq!(listing.gaps, [gap(GapKind::EntryLimit, ".")]);
    }

    #[test]
    fn det_05_unreadable_directory_is_a_gap() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["secret/Cargo.toml", "z/go.mod"]);
        let secret = dir.path().join("secret");
        fs::set_permissions(&secret, fs::Permissions::from_mode(0o000)).unwrap();
        let readable = fs::read_dir(&secret).is_ok();
        let listing = walk(dir.path(), &LARGE, &[]);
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
        let error = walk(&missing, &LARGE, &[]).unwrap_err();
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
        let listing = walk(dir.path(), &LARGE, &[]).unwrap();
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
        let listing = walk(dir.path(), &limits, &[]).unwrap();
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
        let listing = walk(dir.path(), &LARGE, &[]).unwrap();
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
        assert!(walk(dir.path(), &LARGE, &[]).unwrap().root_files.is_empty());
    }

    #[test]
    fn det_06_case_insensitive_names_are_not_read_as_markers() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(
            dir.path().join("cargo.toml"),
            "[workspace]\nmembers = [\"a\"]\n",
        )
        .unwrap();
        let listing = walk(dir.path(), &LARGE, &[]).unwrap();
        assert_eq!(listing, Listing::default());
    }

    fn tree(root: &Path) -> Vec<String> {
        let mut entries = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(directory) = pending.pop() {
            for entry in fs::read_dir(&directory).unwrap() {
                let path = entry.unwrap().path();
                let relative = path.strip_prefix(root).unwrap().display().to_string();
                if fs::symlink_metadata(&path).unwrap().is_dir() {
                    entries.push(format!("{relative}/"));
                    pending.push(path);
                } else {
                    entries.push(relative);
                }
            }
        }
        entries.sort();
        entries
    }

    fn wrong_type(error: &Error) -> Option<(&'static str, &'static str, &'static str)> {
        match error {
            Error::WrongFileType {
                path,
                expected,
                found,
            } => Some((path, expected, found)),
            _ => None,
        }
    }

    #[test]
    fn s001_cli_04_files_module_starts_no_process_and_uses_no_network() {
        // The lint exemption at the top of this module also covers the
        // process and network bans of clippy.toml (001-CLI-04).
        let source = include_str!("files.rs");
        // Everything except this test module, wherever other test-only items are.
        let marker = "#[cfg(test)]\nmod tests {";
        assert_eq!(source.matches(marker).count(), 1);
        // Code after the test module would escape this scan. Clippy's
        // items-after-test-module lint, an error under `-D warnings`, forbids
        // such code, so this module must never silence that lint or its group.
        let lint = concat!("items_after", "_test_module");
        assert!(!source.contains(lint), "src/files.rs silences {lint}");
        let group = concat!("clippy::", "style");
        assert!(!source.contains(group), "src/files.rs silences {group}");
        let code = source.split(marker).next().unwrap_or(source);
        for banned in [
            "process::",
            "Command",
            "abort",
            "net::",
            "TcpStream",
            "TcpListener",
            "UdpSocket",
            "UnixStream",
            "UnixListener",
            "UnixDatagram",
            "to_socket_addrs",
        ] {
            assert!(!code.contains(banned), "src/files.rs names {banned}");
        }
    }

    #[test]
    fn fs_01_devices_are_named() {
        let null = fs::symlink_metadata("/dev/null").unwrap();
        assert_eq!(describe(null.file_type()), "a device");
    }

    fn discovered(listing: &Listing) -> Vec<String> {
        listing
            .discovered
            .iter()
            .map(|(path, entry)| match entry {
                Entry::File => path.display(),
                Entry::Directory => format!("{}/", path.display()),
            })
            .collect()
    }

    fn mkdirs(root: &Path, directories: &[&str]) {
        for directory in directories {
            fs::create_dir_all(root.join(directory)).expect("a directory");
        }
    }

    #[test]
    fn dis_05_listed_hidden_directories_are_listed() {
        let dir = tempfile::tempdir().unwrap();
        make(
            dir.path(),
            &[
                ".git/HEAD",
                ".github/workflows/ci.yml",
                ".github/CODEOWNERS",
                ".circleci/config.yml",
                ".buildkite/pipeline.yml",
                ".claude/CLAUDE.md",
            ],
        );
        mkdirs(dir.path(), &[".cursor/rules"]);
        let listing = walk(dir.path(), &LARGE, &[]).unwrap();
        assert_eq!(
            discovered(&listing),
            [
                ".git/",
                ".buildkite/pipeline.yml",
                ".circleci/config.yml",
                ".claude/CLAUDE.md",
                ".cursor/rules/",
                ".github/CODEOWNERS",
                ".github/workflows/ci.yml",
            ]
        );
        assert!(listing.gaps.is_empty(), "{:?}", listing.gaps);
        assert_eq!(listing.head, HeadFile::Read(Vec::new()));
    }

    #[test]
    fn dis_05_nothing_below_is_listed() {
        let dir = tempfile::tempdir().unwrap();
        make(
            dir.path(),
            &[
                ".github/ISSUE_TEMPLATE/AGENTS.md",
                ".git/AGENTS.md",
                ".git/hooks/pre-commit",
                ".config/jest.config.js",
                ".vscode/AGENTS.md",
                ".cursor/rules/AGENTS.md",
            ],
        );
        let listing = walk(dir.path(), &LARGE, &[]).unwrap();
        assert_eq!(discovered(&listing), [".git/", ".cursor/rules/"]);
        assert!(listing.gaps.is_empty());
        if !permissions_apply() {
            eprintln!("skipped: permissions do not stop this user (root?)");
            return;
        }
        let unreadable = [".git/hooks", ".github/ISSUE_TEMPLATE", ".cursor/rules"];
        for path in unreadable {
            fs::set_permissions(dir.path().join(path), fs::Permissions::from_mode(0o000)).unwrap();
        }
        let listing = walk(dir.path(), &LARGE, &[]);
        for path in unreadable {
            fs::set_permissions(dir.path().join(path), fs::Permissions::from_mode(0o755)).unwrap();
        }
        // A listing would have failed, so no gap shows that none was tried.
        assert!(listing.unwrap().gaps.is_empty());
    }

    #[test]
    fn dis_05_listed_hidden_file_is_not_listed() {
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &[".github", ".cursor", ".git/HEAD/x"]);
        let listing = walk(dir.path(), &LARGE, &[]).unwrap();
        assert_eq!(discovered(&listing), [".git/"]);
        assert!(listing.gaps.is_empty());
        assert_eq!(
            listing.head,
            HeadFile::NotRead,
            "a HEAD directory is not read"
        );
    }

    #[test]
    fn dis_05_hidden_budget_is_separate() {
        let dir = tempfile::tempdir().unwrap();
        make(
            dir.path(),
            &[
                "Cargo.toml",
                "z/go.mod",
                ".git/HEAD",
                ".github/workflows/a.yml",
                ".github/workflows/b.yml",
                ".github/workflows/c.yml",
            ],
        );
        // The walk lists five entries: four at the root and one in `z`. The
        // hidden directories list five more, against their own limit.
        let limits = Limits {
            entries: 5,
            hidden_entries: 3,
            ..LARGE
        };
        let at_budget = walk(dir.path(), &limits, &[]).unwrap();
        assert!(at_budget.gaps.is_empty(), "{:?}", at_budget.gaps);
        assert_eq!(markers(&at_budget), ["Cargo.toml", "z/go.mod"]);
        assert_eq!(discovered(&at_budget).len(), 4);
        let one_less = Limits {
            entries: 4,
            ..limits
        };
        let over = walk(dir.path(), &one_less, &[]).unwrap();
        assert_eq!(over.gaps, [gap(GapKind::EntryLimit, "z")]);
        // A fourth workflow passes the hidden limit: a gap there, and the walk
        // goes on to `z`.
        make(dir.path(), &[".github/workflows/d.yml"]);
        let hidden_over = walk(dir.path(), &limits, &[]).unwrap();
        assert_eq!(
            hidden_over.gaps,
            [gap(GapKind::EntryLimit, ".github/workflows")]
        );
        assert_eq!(markers(&hidden_over), ["Cargo.toml", "z/go.mod"]);
        assert_eq!(discovered(&hidden_over), [".git/"]);
    }

    #[test]
    fn dis_05_hidden_directories_are_listed_after_the_walk_stops() {
        // `!early` sorts before `.git` and uses up the walk's budget; the
        // listed hidden directories have their own and are still listed.
        let dir = tempfile::tempdir().unwrap();
        make(
            dir.path(),
            &[
                "!early/a",
                "!early/b",
                "!early/c",
                "Cargo.toml",
                ".git/HEAD",
                ".github/workflows/ci.yml",
            ],
        );
        fs::write(dir.path().join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
        let limits = Limits {
            entries: 5,
            ..LARGE
        };
        let listing = walk(dir.path(), &limits, &[]).unwrap();
        assert_eq!(listing.gaps, [gap(GapKind::EntryLimit, "!early")]);
        assert_eq!(markers(&listing), ["Cargo.toml"]);
        assert_eq!(
            listing.head,
            HeadFile::Read(b"ref: refs/heads/main\n".to_vec())
        );
        assert_eq!(discovered(&listing), [".git/", ".github/workflows/ci.yml"]);
    }

    #[test]
    fn dis_05_excluded_hidden_directory_is_not_entered() {
        let dir = tempfile::tempdir().unwrap();
        make(
            dir.path(),
            &[".github/workflows/ci.yml", ".github/CODEOWNERS"],
        );
        let none = walk(dir.path(), &LARGE, &excluded(&[".github"])).unwrap();
        assert!(none.discovered.is_empty());
        let some = walk(dir.path(), &LARGE, &excluded(&[".github/workflows"])).unwrap();
        assert_eq!(discovered(&some), [".github/CODEOWNERS"]);
    }

    #[test]
    fn dis_03_excluded_directory_marker_is_no_evidence() {
        let dir = tempfile::tempdir().unwrap();
        mkdirs(dir.path(), &["docs/adr", ".cursor/rules"]);
        make(dir.path(), &["AGENTS.md"]);
        let all = walk(dir.path(), &LARGE, &[]).unwrap();
        assert_eq!(
            discovered(&all),
            ["AGENTS.md", ".cursor/rules/", "docs/adr/"]
        );
        for (exclude, left) in [
            ("docs/adr", vec!["AGENTS.md", ".cursor/rules/"]),
            ("docs", vec!["AGENTS.md", ".cursor/rules/"]),
            (".cursor/rules", vec!["AGENTS.md", "docs/adr/"]),
            // Exclusion applies to directories only (002-DET-02).
            (
                "AGENTS.md",
                vec!["AGENTS.md", ".cursor/rules/", "docs/adr/"],
            ),
        ] {
            let listing = walk(dir.path(), &LARGE, &excluded(&[exclude])).unwrap();
            assert_eq!(discovered(&listing), left, "{exclude}");
        }
    }

    #[test]
    fn dis_03_symbolic_links_prove_nothing() {
        let outside = tempfile::tempdir().unwrap();
        make(
            outside.path(),
            &[
                "github/workflows/ci.yml",
                "git/HEAD",
                "workflows/ci.yml",
                "README.md",
                "AGENTS.md",
            ],
        );
        mkdirs(outside.path(), &["adr"]);
        fs::write(outside.path().join("git/HEAD"), "ref: refs/heads/main\n").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let link = |target: &str, at: &str| {
            std::os::unix::fs::symlink(outside.path().join(target), dir.path().join(at)).unwrap();
        };
        link("github", ".github");
        link("git", ".git");
        link("README.md", "README.md");
        link("AGENTS.md", "AGENTS.md");
        mkdirs(dir.path(), &["docs"]);
        link("adr", "docs/adr");
        let listing = walk(dir.path(), &LARGE, &[]).unwrap();
        assert!(listing.discovered.is_empty(), "{:?}", discovered(&listing));
        assert_eq!(listing.head, HeadFile::NotRead);
        // A real `.github` with a linked `workflows`.
        let other = tempfile::tempdir().unwrap();
        mkdirs(other.path(), &[".github"]);
        std::os::unix::fs::symlink(
            outside.path().join("workflows"),
            other.path().join(".github/workflows"),
        )
        .unwrap();
        assert!(
            walk(other.path(), &LARGE, &[])
                .unwrap()
                .discovered
                .is_empty()
        );
    }

    /// Runs `work` on another thread and fails if it takes longer than five
    /// seconds, so that a special file opened by mistake fails the test
    /// instead of hanging it.
    fn within_five_seconds<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> T {
        let (sender, receiver) = std::sync::mpsc::channel();
        std::thread::spawn(move || sender.send(work()));
        receiver
            .recv_timeout(std::time::Duration::from_secs(5))
            .expect("the walk ended within five seconds")
    }

    /// The head the walk reads from a `.git` set up by `prepare`.
    fn head_of(prepare: impl FnOnce(&Path)) -> HeadFile {
        let dir = tempfile::tempdir().unwrap();
        mkdirs(dir.path(), &[".git"]);
        prepare(&dir.path().join(".git"));
        walk(dir.path(), &LARGE, &[]).unwrap().head
    }

    #[test]
    fn vcs_02_read_head() {
        let valid = b"ref: refs/heads/main\n".to_vec();
        assert_eq!(
            head_of(|git| fs::write(git.join("HEAD"), &valid).unwrap()),
            HeadFile::Read(valid.clone())
        );
        assert_eq!(head_of(|_| {}), HeadFile::NotRead, "missing");
        assert_eq!(
            head_of(|git| fs::write(git.join("head"), &valid).unwrap()),
            HeadFile::NotRead,
            "case"
        );
        assert_eq!(
            within_five_seconds(|| head_of(|git| mkfifo(&git.join("HEAD")))),
            HeadFile::NotRead,
            "a FIFO is never opened"
        );
        assert_eq!(
            head_of(|git| {
                fs::write(git.join("real"), &valid).unwrap();
                std::os::unix::fs::symlink(git.join("real"), git.join("HEAD")).unwrap();
            }),
            HeadFile::NotRead,
            "a symbolic link is never followed"
        );
        assert_eq!(
            head_of(|git| {
                fs::write(git.join("HEAD"), &valid).unwrap();
                fs::hard_link(git.join("HEAD"), git.join("alias")).unwrap();
            }),
            HeadFile::Unusable,
            "a second hard link"
        );
        let full = vec![b'a'; HEAD_BYTES];
        assert_eq!(
            head_of(|git| fs::write(git.join("HEAD"), &full).unwrap()),
            HeadFile::Read(full.clone())
        );
        let over = vec![b'a'; HEAD_BYTES + 1];
        assert_eq!(
            head_of(|git| fs::write(git.join("HEAD"), &over).unwrap()),
            HeadFile::Unusable
        );
        if permissions_apply() {
            assert_eq!(
                head_of(|git| {
                    fs::write(git.join("HEAD"), &valid).unwrap();
                    fs::set_permissions(git.join("HEAD"), fs::Permissions::from_mode(0o000))
                        .unwrap();
                }),
                HeadFile::Unusable,
                "unreadable"
            );
        }
        // HEAD is read only in the root `.git`.
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["sub/.git/HEAD", ".github/HEAD"]);
        assert_eq!(
            walk(dir.path(), &LARGE, &[]).unwrap().head,
            HeadFile::NotRead
        );
    }

    #[test]
    fn s003_det_01_unreadable_git_is_a_discovery_gap() {
        if !permissions_apply() {
            eprintln!("skipped: permissions do not stop this user (root?)");
            return;
        }
        let dir = tempfile::tempdir().unwrap();
        make(dir.path(), &["Cargo.toml", ".git/HEAD"]);
        let git = dir.path().join(".git");
        fs::set_permissions(&git, fs::Permissions::from_mode(0o000)).unwrap();
        let listing = walk(dir.path(), &LARGE, &[]);
        fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
        let listing = listing.unwrap();
        assert_eq!(listing.gaps, [gap(GapKind::Unreadable, ".git")]);
        assert_eq!(discovered(&listing), [".git/"]);
        assert_eq!(listing.head, HeadFile::NotRead);
        let detection = analyze(&listing);
        assert_eq!(detection.layout, crate::detect::Detected::Single);
        assert!(!detection.complete());
    }

    #[test]
    fn s003_fs_01_hidden_project_markers_are_ignored() {
        let dir = tempfile::tempdir().unwrap();
        make(
            dir.path(),
            &[
                "Cargo.toml",
                ".github/workflows/Cargo.toml",
                ".github/package.json",
                ".git/go.mod",
            ],
        );
        let listing = walk(dir.path(), &LARGE, &[]).unwrap();
        assert_eq!(markers(&listing), ["Cargo.toml"]);
        assert_eq!(listing.root_files.len(), 1);
    }

    #[test]
    fn det_05_limits_match_the_documentation() {
        assert_eq!(
            LIMITS,
            Limits {
                entries: 100_000,
                file_bytes: 1_048_576,
                hidden_entries: 1_000,
            }
        );
        assert_eq!(HEAD_BYTES, 1024);
    }

    /// Runs `check` with `dir`'s permissions set to `mode`, then restores them.
    /// `None` if permissions do not stop this user (root).
    fn with_mode<T>(dir: &Path, mode: u32, check: impl FnOnce() -> T) -> Option<T> {
        fs::set_permissions(dir, fs::Permissions::from_mode(mode)).unwrap();
        let blocked = fs::symlink_metadata(dir.join("probe"))
            .is_err_and(|error| error.kind() == std::io::ErrorKind::PermissionDenied);
        let result = check();
        fs::set_permissions(dir, fs::Permissions::from_mode(0o755)).unwrap();
        if blocked {
            Some(result)
        } else {
            eprintln!("skipped: permissions do not stop this user (root?)");
            None
        }
    }

    #[test]
    fn prj_04_unsearchable_vegapunk_dir_is_an_io_error() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        fs::write(dir.path().join(PATH), "schema = 0\n").unwrap();
        let vegapunk = dir.path().join(".vegapunk");
        if let Some(result) = with_mode(&vegapunk, 0o000, || read_manifest(dir.path())) {
            let error = result.unwrap_err();
            assert!(
                matches!(error, Error::Io { action: "read", .. }),
                "{error:?}"
            );
        }
    }

    #[test]
    fn ini_04_failed_check_is_an_error() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join("project");
        fs::create_dir(&root).unwrap();
        if let Some(result) = with_mode(&root, 0o000, || ensure_absent(&root)) {
            let error = result.unwrap_err();
            assert!(
                matches!(
                    error,
                    Error::Io {
                        action: "check",
                        ..
                    }
                ),
                "{error:?}"
            );
        }
    }

    #[test]
    fn fs_04_undo_names_files_it_could_not_remove() {
        let dir = tempfile::tempdir().unwrap();
        let created = create_manifest(dir.path(), b"schema = 0\n").unwrap();
        fs::remove_file(dir.path().join(PATH)).unwrap();
        fs::create_dir(dir.path().join(PATH)).unwrap();
        assert_eq!(
            created.undo(),
            Err(vec![PATH.to_owned(), ".vegapunk".to_owned()])
        );
    }

    #[test]
    fn fs_04_undo_tolerates_entries_already_gone() {
        let dir = tempfile::tempdir().unwrap();
        let created = create_manifest(dir.path(), b"schema = 0\n").unwrap();
        fs::remove_file(dir.path().join(PATH)).unwrap();
        fs::remove_dir(dir.path().join(".vegapunk")).unwrap();
        assert_eq!(created.undo(), Ok(()));
    }

    #[test]
    fn fs_01_symlinked_manifest_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("project.toml"), "schema = 0\n").unwrap();
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        std::os::unix::fs::symlink(
            outside.path().join("project.toml"),
            dir.path().join(".vegapunk/project.toml"),
        )
        .unwrap();
        let error = read_manifest(dir.path()).unwrap_err();
        assert_eq!(
            wrong_type(&error),
            Some((
                ".vegapunk/project.toml",
                "a regular file",
                "a symbolic link"
            ))
        );
    }

    #[test]
    fn fs_01_symlinked_vegapunk_dir_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        fs::write(outside.path().join("project.toml"), "schema = 0\n").unwrap();
        std::os::unix::fs::symlink(outside.path(), dir.path().join(".vegapunk")).unwrap();
        let error = read_manifest(dir.path()).unwrap_err();
        assert_eq!(
            wrong_type(&error),
            Some((".vegapunk", "a directory", "a symbolic link"))
        );
    }

    #[test]
    fn fs_01_file_named_vegapunk_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(".vegapunk"), "").unwrap();
        let error = read_manifest(dir.path()).unwrap_err();
        assert_eq!(
            wrong_type(&error),
            Some((".vegapunk", "a directory", "a regular file"))
        );
    }

    #[test]
    fn fs_03_fifo_manifest_is_refused_without_blocking() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        mkfifo(&dir.path().join(".vegapunk/project.toml"));
        let error = read_manifest(dir.path()).unwrap_err();
        assert_eq!(
            wrong_type(&error),
            Some((".vegapunk/project.toml", "a regular file", "a FIFO"))
        );
    }

    #[test]
    fn fs_01_directory_at_manifest_path_is_refused() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir_all(dir.path().join(".vegapunk/project.toml")).unwrap();
        let error = read_manifest(dir.path()).unwrap_err();
        assert_eq!(
            wrong_type(&error),
            Some((".vegapunk/project.toml", "a regular file", "a directory"))
        );
    }

    #[test]
    fn prj_04_missing_manifest() {
        let dir = tempfile::tempdir().unwrap();
        assert!(matches!(
            read_manifest(dir.path()),
            Err(Error::NoManifest { .. })
        ));
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        assert!(matches!(
            read_manifest(dir.path()),
            Err(Error::NoManifest { .. })
        ));
    }

    #[test]
    fn man_01_read_returns_the_file() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        fs::write(dir.path().join(PATH), "schema = 0\n").unwrap();
        assert_eq!(read_manifest(dir.path()).unwrap(), b"schema = 0\n");
    }

    #[test]
    fn man_01_read_stops_after_the_limit() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        fs::write(dir.path().join(PATH), vec![b'#'; 1024 * 1024]).unwrap();
        assert_eq!(read_manifest(dir.path()).unwrap().len(), MAX_BYTES + 1);
    }

    #[test]
    fn ini_04_anything_named_vegapunk_blocks() {
        let empty = tempfile::tempdir().unwrap();
        assert!(ensure_absent(empty.path()).is_ok());

        let directory = tempfile::tempdir().unwrap();
        fs::create_dir(directory.path().join(".vegapunk")).unwrap();
        let file = tempfile::tempdir().unwrap();
        fs::write(file.path().join(".vegapunk"), "").unwrap();
        let dangling = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(
            dangling.path().join("missing"),
            dangling.path().join(".vegapunk"),
        )
        .unwrap();
        for dir in [&directory, &file, &dangling] {
            assert!(matches!(
                ensure_absent(dir.path()),
                Err(Error::AlreadyExists)
            ));
        }
    }

    #[test]
    fn ini_05_creates_exactly_two_entries() {
        let dir = tempfile::tempdir().unwrap();
        let created = create_manifest(dir.path(), b"schema = 0\n").unwrap();
        assert_eq!(tree(dir.path()), [".vegapunk/", ".vegapunk/project.toml"]);
        assert_eq!(fs::read(dir.path().join(PATH)).unwrap(), b"schema = 0\n");
        drop(created);
    }

    #[test]
    fn ini_05_create_refuses_an_existing_dir() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        fs::write(dir.path().join(".vegapunk/keep"), "x").unwrap();
        let error = create_manifest(dir.path(), b"schema = 0\n").unwrap_err();
        assert!(matches!(error, Error::AlreadyExists), "{error:?}");
        assert_eq!(tree(dir.path()), [".vegapunk/", ".vegapunk/keep"]);
    }

    #[test]
    fn fs_04_undo_leaves_an_empty_tree() {
        let dir = tempfile::tempdir().unwrap();
        let created = create_manifest(dir.path(), b"schema = 0\n").unwrap();
        assert_eq!(created.undo(), Ok(()));
        assert!(tree(dir.path()).is_empty());
    }

    #[test]
    fn fs_04_undo_removes_only_what_it_created() {
        let dir = tempfile::tempdir().unwrap();
        let created = create_manifest(dir.path(), b"schema = 0\n").unwrap();
        fs::write(dir.path().join(".vegapunk/other.txt"), "keep").unwrap();
        assert_eq!(created.undo(), Err(vec![".vegapunk".to_owned()]));
        assert_eq!(tree(dir.path()), [".vegapunk/", ".vegapunk/other.txt"]);
    }

    #[test]
    fn ini_06_failed_creation_leaves_nothing() {
        let dir = tempfile::tempdir().unwrap();
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o555)).unwrap();
        let writable = fs::create_dir(dir.path().join("probe")).is_ok();
        let result = create_manifest(dir.path(), b"schema = 0\n");
        fs::set_permissions(dir.path(), fs::Permissions::from_mode(0o755)).unwrap();
        if writable {
            eprintln!("skipped: permissions do not stop this user (root?)");
            return;
        }
        let error = result.unwrap_err();
        assert!(
            matches!(
                error,
                Error::Io {
                    action: "create",
                    ..
                }
            ),
            "{error:?}"
        );
        assert!(tree(dir.path()).is_empty());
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
        // Discovery markers, at their places and elsewhere (003-DIS-06).
        ".git/HEAD",
        ".github/workflows/ci.yml",
        ".github/workflows/notes.txt",
        ".github/ISSUE_TEMPLATE/AGENTS.md",
        ".cursor/rules/x.md",
        "docs/adr/0001.md",
        "AGENTS.md",
        "a/AGENTS.md",
        "README.md",
        "Jenkinsfile",
        "a/Jenkinsfile",
        "a/eslint.config.js",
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
            let (listing_a, listing_b) = (walk(a.path(), &LARGE, &[]).unwrap(), walk(b.path(), &LARGE, &[]).unwrap());
            prop_assert_eq!(analyze(&listing_a), analyze(&listing_b));
            // The findings and both reports too (003-DIS-06, AC-009).
            let reports = |listing: &Listing| {
                let detection = analyze(listing);
                let findings = discover::findings(listing);
                let report = crate::report::Report {
                    name: "acme",
                    layout: crate::report::layout_view(None, &detection),
                    detection: &detection,
                    exclude: &[],
                    findings: &findings,
                };
                (findings.clone(), crate::report::text(&report), crate::report::json(&report))
            };
            prop_assert_eq!(reports(&listing_a), reports(&listing_b));
            prop_assert_eq!(listing_a, listing_b);
        }
    }
}
