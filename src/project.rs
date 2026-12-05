//! The application layer: what `vegapunk init` and `vegapunk project` do
//! (Spec 001), coordinating the manifest, the filesystem, detection, and the
//! report.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::Path;

use crate::detect::{self, Detected};
use crate::discover;
use crate::error::Error;
use crate::files;
use crate::manifest::{self, Change, Layout, Manifest, NameProblem};
use crate::report::{self, Report};
use crate::text::escape;

/// What `vegapunk init` was asked for.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct InitOptions {
    /// `--name`, if given.
    pub name: Option<OsString>,
    /// `--layout`, if given.
    pub layout: Option<Layout>,
    /// Every `--exclude`, in the order given.
    pub exclude: Vec<OsString>,
    /// `--json`.
    pub json: bool,
}

/// `vegapunk init`: creates `.vegapunk/project.toml` and prints the report
/// (001-INI-01 to 001-INI-08). All or nothing: on any failure it detects,
/// nothing is left behind, or the error names what is.
///
/// # Errors
///
/// In the order of 001-INI-08: an invalid name, an existing `.vegapunk`, a
/// project directory that cannot be listed, an undecided layout; then a failed
/// creation or a failed write of the report.
pub fn init(root: &Path, options: &InitOptions, stdout: &mut dyn Write) -> Result<(), Error> {
    let name = project_name(root, options.name.as_ref())?;
    let exclude = exclude_paths(&options.exclude)?;
    let contents = within_limit(manifest::render(&Manifest {
        name: name.clone(),
        layout: options.layout,
        exclude: exclude.clone(),
    }))?;
    files::ensure_absent(root)?;
    let listing = files::walk(root, &files::LIMITS, &exclude)?;
    let detection = detect::analyze(&listing);
    let findings = discover::findings(&listing);
    if options.layout.is_none() && matches!(detection.layout, Detected::Ambiguous(_)) {
        let repeated = options.name.as_ref().map(|_| name.as_str());
        return Err(Error::LayoutUndecided(report::undecided(
            &detection,
            repeated,
            &exclude,
            options.json,
        )));
    }
    let report = Report {
        name: &name,
        layout: report::layout_view(options.layout, &detection),
        detection: &detection,
        exclude: &exclude,
        findings: &findings,
    };
    let output = if options.json {
        report::json(&report)
    } else {
        format!("Created {}\n\n{}", manifest::PATH, report::text(&report))
    };
    let created = files::create_manifest(root, contents.as_bytes())?;
    match report::write(stdout, &output) {
        Ok(()) => {
            created.keep();
            Ok(())
        }
        Err(cause) => Err(match created.undo() {
            Ok(()) => cause,
            Err(left) => Error::LeftBehind {
                cause: Box::new(cause),
                left,
            },
        }),
    }
}

/// Every `--exclude`, checked in the order given, then sorted and each kept
/// once (002-INI-01).
fn exclude_paths(given: &[OsString]) -> Result<Vec<String>, Error> {
    let mut paths = given
        .iter()
        .map(|path| exclude_path(path))
        .collect::<Result<Vec<_>, _>>()?;
    paths.sort_unstable();
    paths.dedup();
    Ok(paths)
}

/// An excluded directory from the command line: UTF-8 and valid under
/// 002-CFG-02.
///
/// # Errors
///
/// [`Error::InvalidExclude`], a usage error.
pub fn exclude_path(path: &OsStr) -> Result<String, Error> {
    let invalid = |problem| Error::InvalidExclude {
        shown: escape(&path.to_string_lossy()),
        problem,
    };
    let text = path
        .to_str()
        .ok_or_else(|| invalid("it is not valid UTF-8"))?;
    manifest::validate_exclude(text).map_err(|problem| invalid(problem.describe()))?;
    Ok(text.to_owned())
}

/// A rendered manifest, if Vegapunk can read it back (002-CFG-04).
fn within_limit(contents: String) -> Result<String, Error> {
    if contents.len() > manifest::MAX_BYTES {
        return Err(Error::TooLarge {
            bytes: contents.len(),
        });
    }
    Ok(contents)
}

/// The name from `--name`, or else the directory's name (001-INI-02).
fn project_name(root: &Path, given: Option<&OsString>) -> Result<String, Error> {
    let invalid = |shown: String, problem| Error::InvalidName {
        shown: escape(&shown),
        problem,
    };
    let candidate = match given {
        Some(name) => name.as_os_str(),
        None => root
            .file_name()
            .ok_or_else(|| invalid(root.display().to_string(), NameProblem::NoName))?,
    };
    let name = candidate.to_str().ok_or_else(|| {
        invalid(
            candidate.to_string_lossy().into_owned(),
            NameProblem::NotUtf8,
        )
    })?;
    manifest::validate_name(name).map_err(|problem| invalid(name.to_owned(), problem))?;
    Ok(name.to_owned())
}

/// `vegapunk project`: reads and validates the manifest, runs detection, and
/// prints the report. Changes nothing (001-PRJ-01).
///
/// # Errors
///
/// A missing or invalid manifest, a project directory that cannot be listed,
/// or output that cannot be written.
pub fn show(root: &Path, json: bool, stdout: &mut dyn Write) -> Result<(), Error> {
    let bytes = files::read_manifest(root)?;
    let manifest = manifest::parse(&bytes).map_err(Error::InvalidManifest)?;
    let listing = files::walk(root, &files::LIMITS, &manifest.exclude)?;
    let detection = detect::analyze(&listing);
    let findings = discover::findings(&listing);
    let report = Report {
        name: &manifest.name,
        layout: report::layout_view(manifest.layout, &detection),
        detection: &detection,
        exclude: &manifest.exclude,
        findings: &findings,
    };
    let output = if json {
        report::json(&report)
    } else {
        report::text(&report)
    };
    report::write(stdout, &output)
}

/// A refusal of `config`, with the change to make by hand (002-CMD-04,
/// 002-CMD-06), also when its temporary file could not be removed. Any other
/// error is returned as it is.
fn with_edit(error: Error, change: &Change) -> Error {
    match error {
        Error::NotCanonical | Error::Unreplaceable(_) => Error::ByHand {
            cause: Box::new(error),
            edit: change.by_hand(),
        },
        Error::LeftBehind { cause, left } => Error::LeftBehind {
            cause: Box::new(with_edit(*cause, change)),
            left,
        },
        other => other,
    }
}

/// `vegapunk config`: makes one change to the manifest of the current
/// directory, in the order of checks of 002-CMD-09.
///
/// # Errors
///
/// A missing or invalid manifest, as for `vegapunk project`; a manifest that
/// would be too large; [`Error::ByHand`] for a manifest that is not canonical
/// or cannot be replaced; the errors of [`files::replace_manifest`]; and
/// [`Error::AfterChange`] if the success line cannot be written.
pub fn config(root: &Path, change: &Change, stdout: &mut dyn Write) -> Result<(), Error> {
    let bytes = files::read_manifest(root)?;
    let current = manifest::parse(&bytes).map_err(Error::InvalidManifest)?;
    let Some(next) = current.apply(change) else {
        return report::write(stdout, &format!("No change: {}\n", change.in_effect()));
    };
    let contents = within_limit(manifest::render(&next))?;
    if !manifest::is_canonical(&bytes, &current) {
        return Err(with_edit(Error::NotCanonical, change));
    }
    files::replace_manifest(root, contents.as_bytes()).map_err(|error| with_edit(error, change))?;
    report::write(
        stdout,
        &format!("Updated {}: {}\n", manifest::PATH, change.done()),
    )
    .map_err(|cause| Error::AfterChange {
        cause: Box::new(cause),
        durable: true,
    })
}

#[cfg(test)]
#[allow(clippy::disallowed_methods, clippy::disallowed_types)]
mod tests {
    use std::fs;
    use std::io;

    use super::*;
    use crate::manifest::Layout;

    /// Accepts `remaining` bytes, then fails every write.
    struct FailsAfter(usize);

    impl Write for FailsAfter {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            if self.0 == 0 {
                return Err(io::ErrorKind::StorageFull.into());
            }
            let accepted = buf.len().min(self.0);
            self.0 -= accepted;
            Ok(accepted)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn cmd_08_failing_writer_after_the_change() {
        let dir = tempfile::tempdir().unwrap();
        init(dir.path(), &named("acme"), &mut Vec::new()).unwrap();
        let error = config(
            dir.path(),
            &Change::SetLayout(Layout::Single),
            &mut FailsAfter(0),
        )
        .unwrap_err();
        assert!(
            matches!(error, Error::AfterChange { durable: true, .. }),
            "{error:?}"
        );
        let manifest = fs::read(dir.path().join(".vegapunk/project.toml")).unwrap();
        assert_eq!(
            manifest::parse(&manifest).map(|manifest| manifest.layout),
            Ok(Some(Layout::Single))
        );
        // A no-op that cannot report itself changed nothing, so it is an
        // ordinary output error.
        let error = config(
            dir.path(),
            &Change::SetLayout(Layout::Single),
            &mut FailsAfter(0),
        )
        .unwrap_err();
        assert!(matches!(error, Error::Output(_)), "{error:?}");
    }

    #[test]
    fn cmd_06_refusals_carry_the_edit() {
        let change = Change::SetLayout(Layout::Single);
        let edit = "in the project table, set layout = \"single\"";
        match with_edit(Error::Unreplaceable(files::Refusal::Owner), &change) {
            Error::ByHand { cause, edit: given } => {
                assert!(matches!(*cause, Error::Unreplaceable(_)));
                assert_eq!(given, edit);
            }
            other => assert!(matches!(other, Error::ByHand { .. }), "{other:?}"),
        }
        // A refusal whose temporary file could not be removed keeps the edit.
        let left = Error::LeftBehind {
            cause: Box::new(Error::Unreplaceable(files::Refusal::Owner)),
            left: vec![".vegapunk/project.toml.tmp".to_owned()],
        };
        let shown = with_edit(left, &change).to_string();
        assert!(
            shown.contains(&format!("Make the change by hand: {edit}\n")),
            "{shown}"
        );
        assert!(
            shown.ends_with("left behind: .vegapunk/project.toml.tmp\n"),
            "{shown}"
        );
        // Other errors pass unchanged.
        assert!(matches!(
            with_edit(Error::StaleTemporary, &change),
            Error::StaleTemporary
        ));
    }

    /// Accepts everything, then fails to flush.
    struct FailsOnFlush;

    impl Write for FailsOnFlush {
        fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
            Ok(buf.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::StorageFull.into())
        }
    }

    struct BrokenPipe;

    impl Write for BrokenPipe {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::ErrorKind::BrokenPipe.into())
        }

        fn flush(&mut self) -> io::Result<()> {
            Err(io::ErrorKind::BrokenPipe.into())
        }
    }

    fn named(name: &str) -> InitOptions {
        InitOptions {
            name: Some(name.into()),
            ..InitOptions::default()
        }
    }

    fn entries(root: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(root)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    fn project(root: &Path) {
        fs::write(root.join("Cargo.toml"), "[package]\n").unwrap();
    }

    #[test]
    fn ini_06_failed_report_write_removes_everything() {
        let dir = tempfile::tempdir().unwrap();
        project(dir.path());
        let error = init(dir.path(), &named("acme"), &mut FailsAfter(10)).unwrap_err();
        assert!(matches!(error, Error::Output(_)), "{error:?}");
        assert_eq!(entries(dir.path()), ["Cargo.toml"]);
    }

    #[test]
    fn ini_06_failed_flush_removes_everything() {
        let dir = tempfile::tempdir().unwrap();
        project(dir.path());
        let error = init(dir.path(), &named("acme"), &mut FailsOnFlush).unwrap_err();
        assert!(matches!(error, Error::Output(_)), "{error:?}");
        assert_eq!(entries(dir.path()), ["Cargo.toml"]);
    }

    #[test]
    fn ini_06_broken_pipe_keeps_the_manifest() {
        let dir = tempfile::tempdir().unwrap();
        project(dir.path());
        init(dir.path(), &named("acme"), &mut BrokenPipe).unwrap();
        assert_eq!(
            fs::read_to_string(dir.path().join(".vegapunk/project.toml")).unwrap(),
            manifest::render(&manifest::Manifest {
                name: "acme".to_owned(),
                layout: None,
                exclude: Vec::new(),
            })
        );
    }

    #[test]
    fn ini_08_name_is_checked_before_existing_dir() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        let error = init(dir.path(), &named(" x"), &mut Vec::new()).unwrap_err();
        assert!(matches!(error, Error::InvalidName { .. }), "{error:?}");
    }

    #[test]
    fn ini_08_existing_dir_is_checked_before_layout() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        fs::create_dir(dir.path().join("a")).unwrap();
        fs::write(dir.path().join("pyproject.toml"), "").unwrap();
        fs::write(dir.path().join("a/package.json"), "{}").unwrap();
        let error = init(dir.path(), &named("acme"), &mut Vec::new()).unwrap_err();
        assert!(matches!(error, Error::AlreadyExists), "{error:?}");
    }

    #[test]
    fn ini_08_unlistable_directory_is_checked_before_layout() {
        let dir = tempfile::tempdir().unwrap();
        let missing = dir.path().join("missing");
        let error = init(&missing, &named("acme"), &mut Vec::new()).unwrap_err();
        assert!(
            matches!(error, Error::Io { action: "list", .. }),
            "{error:?}"
        );
    }

    #[test]
    fn ini_02_name_comes_from_the_directory() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().join("Mi proyecto");
        fs::create_dir(&root).unwrap();
        let options = InitOptions {
            layout: Some(Layout::Single),
            ..InitOptions::default()
        };
        init(&root, &options, &mut Vec::new()).unwrap();
        let written = fs::read_to_string(root.join(".vegapunk/project.toml")).unwrap();
        assert!(
            written.contains("name = \"Mi proyecto\"\nlayout = \"single\"\n"),
            "{written}"
        );
    }

    #[test]
    fn ini_02_name_that_is_not_utf8_is_invalid() {
        use std::os::unix::ffi::OsStringExt;
        let dir = tempfile::tempdir().unwrap();
        let options = InitOptions {
            name: Some(OsString::from_vec(b"a\xffb".to_vec())),
            ..InitOptions::default()
        };
        let error = init(dir.path(), &options, &mut Vec::new()).unwrap_err();
        assert!(
            matches!(
                &error,
                Error::InvalidName { shown, problem: NameProblem::NotUtf8 } if shown == "a\u{fffd}b"
            ),
            "{error:?}"
        );
        assert!(entries(dir.path()).is_empty());
    }

    #[test]
    fn ini_02_root_directory_has_no_name() {
        let error = init(
            Path::new("/"),
            &InitOptions {
                ..InitOptions::default()
            },
            &mut Vec::new(),
        )
        .unwrap_err();
        assert!(
            matches!(
                error,
                Error::InvalidName {
                    problem: manifest::NameProblem::NoName,
                    ..
                }
            ),
            "{error:?}"
        );
    }
}
