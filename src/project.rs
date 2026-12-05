//! The application layer: what `vegapunk init` and `vegapunk project` do
//! (Spec 001), coordinating the manifest, the filesystem, detection, and the
//! report.

use std::ffi::{OsStr, OsString};
use std::io::Write;
use std::path::Path;

use crate::detect::{self, Detected, RelPath};
use crate::discover;
use crate::doctor::{self, ManifestState};
use crate::error::Error;
use crate::files;
use crate::interview::{self, Interview, Topic};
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
    /// `--interactive` (004-INT-01).
    pub interactive: bool,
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

/// `vegapunk init --interactive` (004-INT-01 to 004-INT-07, ADR-007): makes
/// the checks of `init`, asks only what the options and detection leave
/// open, then runs as the equivalent command.
///
/// # Errors
///
/// Those of `init`'s checks, before any question; those of the interview;
/// then those of the equivalent command.
pub fn init_interactive(
    root: &Path,
    options: &InitOptions,
    stdout: &mut dyn Write,
    questions: &mut Interview,
) -> Result<(), Error> {
    // The checks of `init`, in its order, before any question (004-INT-02).
    let given = options
        .name
        .as_ref()
        .map(|name| project_name(root, Some(name)))
        .transpose()?;
    let mut exclude = exclude_paths(&options.exclude)?;
    let default = project_name(root, None).ok();
    within_limit(manifest::render(&Manifest {
        name: given
            .clone()
            .or_else(|| default.clone())
            .unwrap_or_else(|| "x".to_owned()),
        layout: options.layout,
        exclude: exclude.clone(),
    }))?;
    files::ensure_absent(root)?;
    let mut detection = detect::analyze(&files::walk(root, &files::LIMITS, &exclude)?);
    // After the walk, which reports a directory that cannot be listed as
    // `init` does (004-INT-02).
    let identity = files::identity(root)?;

    // The name (004-INT-03).
    let name = match given {
        Some(name) => name,
        None => {
            let prompt = default.as_deref().map_or_else(
                || "Project name: ".to_owned(),
                |default| format!("Project name [{}]: ", escape(default)),
            );
            questions.ask(Topic::Name, &prompt, |answer| {
                interview::name(answer, default.as_deref())
            })?
        }
    };

    // The excluded directories (004-INT-04).
    let undecided = |detection: &detect::Detection| {
        options.layout.is_none() && matches!(detection.layout, Detected::Ambiguous(_))
    };
    let mut explained = false;
    let candidates: Vec<String> = detect::excludable(&detection.components)
        .into_iter()
        .map(str::to_owned)
        .collect();
    if undecided(&detection) && !candidates.is_empty() {
        let suggested = detect::suggested(&detection.components);
        let mut text = report::explanation(&detection, true);
        text.push_str(
            "Which of these directories are not part of the project, such as examples or test \
             fixtures?\n",
        );
        if !suggested.is_empty() {
            let numbers: Vec<String> = candidates
                .iter()
                .enumerate()
                .filter(|(_, path)| suggested.contains(&path.as_str()))
                .map(|(index, _)| (index + 1).to_string())
                .collect();
            text.push_str(&format!(
                "Suggested by their names: {}\n",
                numbers.join(" ")
            ));
        }
        questions.show(&text)?;
        let chosen = questions.ask(
            Topic::Exclusions,
            "Numbers separated by spaces, or nothing for none: ",
            |answer| interview::numbers(answer, candidates.len()),
        )?;
        explained = chosen.is_empty();
        if !explained {
            exclude.extend(
                chosen
                    .iter()
                    .filter_map(|number| number.checked_sub(1))
                    .filter_map(|index| candidates.get(index).cloned()),
            );
            exclude.sort_unstable();
            exclude.dedup();
            match files::walk(root, &files::LIMITS, &exclude) {
                Ok(listing) => detection = detect::analyze(&listing),
                // The equivalent command's checks decide the error (004-INT-07).
                Err(_) => {
                    return finish(
                        root, options, stdout, questions, &name, None, exclude, identity,
                    );
                }
            }
        }
    }

    // The layout (004-INT-05).
    let mut layout = options.layout;
    if undecided(&detection) {
        if !explained {
            questions.show(&report::explanation(&detection, false))?;
        }
        questions.show(
            "Is this one project or a monorepo?\n\
             \x20 1  single     one project\n\
             \x20 2  monorepo   several projects in one repository\n",
        )?;
        layout = Some(questions.ask(
            Topic::Layout,
            "Answer with a number or a name: ",
            interview::layout,
        )?);
    }

    finish(
        root, options, stdout, questions, &name, layout, exclude, identity,
    )
}

/// The end of the interview: checks the size of the manifest, shows the
/// equivalent command, checks that the project directory is still the one it
/// started in, and runs the command (004-INT-07).
#[allow(clippy::too_many_arguments)]
fn finish(
    root: &Path,
    options: &InitOptions,
    stdout: &mut dyn Write,
    questions: &mut Interview,
    name: &str,
    layout: Option<Layout>,
    exclude: Vec<String>,
    identity: files::Identity,
) -> Result<(), Error> {
    // A printed command always has a manifest Vegapunk can write, which also
    // keeps it short enough to run.
    within_limit(manifest::render(&Manifest {
        name: name.to_owned(),
        layout,
        exclude: exclude.clone(),
    }))?;
    if questions.asked() {
        questions.show(&format!(
            "Same as: {}\n",
            report::equivalent(layout, name, &exclude, options.json)
        ))?;
    }
    // Checked last, after any write that could wait, so that no person or
    // process controls the time between the check and the command. A path
    // that cannot be read is left to the command's own checks.
    if matches!(files::identity(root), Ok(now) if now != identity) {
        return Err(Error::Moved);
    }
    init(
        root,
        &InitOptions {
            name: Some(name.into()),
            layout,
            exclude: exclude.into_iter().map(Into::into).collect(),
            json: options.json,
            interactive: false,
        },
        stdout,
    )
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

/// How `vegapunk doctor` ended (005-DR-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// No check is a problem.
    Healthy,
    /// At least one check is a problem.
    Problems,
    /// The reader closed standard output early, which wins over the checks.
    Closed,
}

/// `vegapunk doctor`: reads what it can, runs detection, judges what it
/// sees, and prints the report. Changes nothing (005-DR-01, 005-DR-02).
///
/// # Errors
///
/// A manifest that cannot be read for another reason than its state, a
/// project directory that cannot be listed, or output that cannot be
/// written.
pub fn doctor(root: &Path, json: bool, stdout: &mut dyn Write) -> Result<Outcome, Error> {
    let state = manifest_state(root)?;
    let temporary = files::temporary(root);
    let exclude = match &state {
        ManifestState::Valid { manifest, .. } => manifest.exclude.clone(),
        _ => Vec::new(),
    };
    let listing = files::walk(root, &files::LIMITS, &exclude)?;
    let detection = detect::analyze(&listing);
    let findings = discover::findings(&listing);
    let gap_lines = report::gap_lines(&detection);
    let checks = doctor::checks(&doctor::Input {
        manifest: &state,
        temporary: &temporary,
        detection: &detection,
        findings: &findings,
        met_exclusions: &listing.excluded,
        gap_lines: &gap_lines,
        marker_files: &listing.markers,
        default_name_valid: project_name(root, None).is_ok(),
        can_have_effect: &|path: &RelPath| could_have_effect(&listing, &exclude, path),
    });
    let name = match &state {
        ManifestState::Valid { manifest, .. } => Some(manifest.name.as_str()),
        _ => None,
    };
    let output = if json {
        report::doctor_json(name, &checks)
    } else {
        report::doctor_text(name, &checks)
    };
    if !report::write_complete(stdout, &output)? {
        return Ok(Outcome::Closed);
    }
    Ok(
        if checks
            .iter()
            .any(|check| check.status == doctor::Status::Problem)
        {
            Outcome::Problems
        } else {
            Outcome::Healthy
        },
    )
}

/// Whether excluding `path` could ever change what the walk sees
/// (005-DET-01, 005-CHK-06): not a file the walk saw, below directories the
/// walk enters and does not exclude, and a directory it would enter or take
/// as evidence.
fn could_have_effect(listing: &detect::Listing, exclude: &[String], path: &RelPath) -> bool {
    let seen_as_a_file = listing.markers.contains(path)
        || listing
            .discovered
            .iter()
            .any(|(found, entry)| *entry == discover::Entry::File && found == path);
    if seen_as_a_file {
        return false;
    }
    let mut ancestor = path.parent();
    while !ancestor.is_root() {
        let excluded = exclude
            .iter()
            .any(|excluded| excluded.as_bytes() == ancestor.as_bytes());
        if excluded || !files::entered(&ancestor) {
            return false;
        }
        ancestor = ancestor.parent();
    }
    files::entered(path)
        || discover::marker(&path.parent(), path.file_name(), discover::Entry::Directory).is_some()
}

/// The manifest's state for the doctor: a project's defect becomes a state,
/// and any other failure stays an error (005-DR-02).
fn manifest_state(root: &Path) -> Result<ManifestState, Error> {
    let error = match files::read_manifest(root) {
        Ok(bytes) => match manifest::parse(&bytes) {
            Ok(manifest) => {
                let canonical = manifest::is_canonical(&bytes, &manifest);
                return Ok(ManifestState::Valid {
                    manifest,
                    canonical,
                });
            }
            Err(invalid) => Error::InvalidManifest(invalid),
        },
        Err(error) => error,
    };
    // The error's first line, without `error: `, and its other lines.
    let shown = error.to_string();
    let mut lines = shown.lines();
    let message = lines
        .next()
        .unwrap_or_default()
        .trim_start_matches("error: ")
        .to_owned();
    let advice: Vec<String> = lines.map(str::to_owned).collect();
    Ok(match error {
        Error::NoManifest { directory: false } => ManifestState::Missing { message, advice },
        Error::NoManifest { directory: true } => ManifestState::Interrupted { message, advice },
        Error::InvalidManifest(_) | Error::WrongFileType { .. } => {
            ManifestState::Broken { message, advice }
        }
        other => return Err(other),
    })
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
    use crate::interview::Interview;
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

    /// Answers that record whether they were read.
    struct Answers<'a> {
        bytes: &'a [u8],
        read: bool,
    }

    impl io::Read for Answers<'_> {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            self.read = true;
            self.bytes.read(buf)
        }
    }

    /// Runs `init --interactive` with `input`; returns the result, what the
    /// interview showed, and whether any answer was read.
    fn interactive(
        root: &Path,
        options: &InitOptions,
        input: &[u8],
    ) -> (Result<(), Error>, String, bool) {
        let mut answers = Answers {
            bytes: input,
            read: false,
        };
        let mut shown = Vec::new();
        let result = {
            let mut reader = io::BufReader::new(&mut answers);
            let mut questions = Interview::new(&mut reader, &mut shown);
            init_interactive(root, options, &mut Vec::new(), &mut questions)
        };
        (result, String::from_utf8(shown).unwrap(), answers.read)
    }

    fn undecided_tree(root: &Path) {
        fs::create_dir(root.join("a")).unwrap();
        fs::write(root.join("pyproject.toml"), "").unwrap();
        fs::write(root.join("a/package.json"), "{}").unwrap();
    }

    /// Whether an error is the expected one.
    type Expected = fn(&Error) -> bool;

    #[test]
    fn int_02_checks_come_before_questions() {
        let dir = tempfile::tempdir().unwrap();
        undecided_tree(dir.path());
        let answers = b"acme\n1\nsingle\n";
        let options = |name: Option<&str>, exclude: Vec<String>| InitOptions {
            name: name.map(Into::into),
            exclude: exclude.into_iter().map(Into::into).collect(),
            interactive: true,
            ..InitOptions::default()
        };
        let long: Vec<String> = (0..300)
            .map(|index| format!("{index:03}{}", "x".repeat(240)))
            .collect();
        let cases: Vec<(&Path, InitOptions, Expected)> = vec![
            (dir.path(), options(Some(" x"), Vec::new()), |error| {
                matches!(error, Error::InvalidName { .. })
            }),
            (dir.path(), options(None, vec!["/a".to_owned()]), |error| {
                matches!(error, Error::InvalidExclude { .. })
            }),
            (dir.path(), options(None, long), |error| {
                matches!(error, Error::TooLarge { .. })
            }),
        ];
        for (root, options, expected) in cases {
            let (result, shown, read) = interactive(root, &options, answers);
            let error = result.unwrap_err();
            assert!(expected(&error), "{error:?}");
            assert_eq!((shown.as_str(), read), ("", false), "{error:?}");
        }
        let missing = dir.path().join("missing");
        let (result, shown, read) = interactive(&missing, &options(None, Vec::new()), answers);
        assert!(matches!(result, Err(Error::Io { action: "list", .. })));
        assert_eq!((shown.as_str(), read), ("", false));
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        let (result, shown, read) = interactive(dir.path(), &options(None, Vec::new()), answers);
        assert!(matches!(result, Err(Error::AlreadyExists)));
        assert_eq!((shown.as_str(), read), ("", false));
    }

    #[test]
    fn int_02_invalid_directory_name_is_asked() {
        let parent = tempfile::tempdir().unwrap();
        let root = parent.path().join(" x");
        fs::create_dir(&root).unwrap();
        project(&root);
        let options = InitOptions {
            interactive: true,
            ..InitOptions::default()
        };
        let (result, shown, _) = interactive(&root, &options, b"\nacme\n");
        result.unwrap();
        assert_eq!(
            shown,
            "Project name: Invalid answer: \"\" cannot be the project name: it is empty\n\
             Project name: Same as: vegapunk init --name='acme'\n"
        );
        let manifest = fs::read_to_string(root.join(".vegapunk/project.toml")).unwrap();
        assert!(manifest.contains("name = \"acme\""), "{manifest}");
    }

    #[test]
    fn int_07_size_is_checked_before_same_as() {
        let dir = tempfile::tempdir().unwrap();
        project(dir.path());
        let long = |index: usize| format!("{index:03}{}", "y".repeat(247));
        for index in 0..3 {
            let component = dir.path().join(long(index));
            fs::create_dir(&component).unwrap();
            fs::write(component.join("package.json"), "{}").unwrap();
        }
        // Given exclusions that nearly fill the manifest, and match nothing.
        let options = InitOptions {
            name: Some("acme".into()),
            exclude: (0..262)
                .map(|index| format!("x{index:03}{}", "z".repeat(240)).into())
                .collect(),
            interactive: true,
            ..InitOptions::default()
        };
        let (result, shown, _) = interactive(dir.path(), &options, b"1 2 3\nsingle\n");
        assert!(matches!(result, Err(Error::TooLarge { .. })), "{result:?}");
        assert!(!shown.contains("Same as:"), "{shown}");
        assert_eq!(entries(dir.path()).len(), 4);
    }

    #[test]
    fn int_07_ends_as_the_equivalent_command() {
        /// Creates `.vegapunk` when the first answer is read, as another
        /// process could while a person thinks.
        struct Racing(std::path::PathBuf, &'static [u8]);
        impl io::Read for Racing {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                let _ = fs::create_dir(self.0.join(".vegapunk"));
                self.1.read(buf)
            }
        }
        let dir = tempfile::tempdir().unwrap();
        project(dir.path());
        let options = InitOptions {
            interactive: true,
            ..InitOptions::default()
        };
        let mut reader = io::BufReader::new(Racing(dir.path().to_path_buf(), b"acme\n"));
        let mut shown = Vec::new();
        let result = init_interactive(
            dir.path(),
            &options,
            &mut Vec::new(),
            &mut Interview::new(&mut reader, &mut shown),
        );
        assert!(matches!(result, Err(Error::AlreadyExists)), "{result:?}");
        let shown = String::from_utf8(shown).unwrap();
        assert!(
            shown.ends_with("Same as: vegapunk init --name='acme'\n"),
            "{shown}"
        );
        assert_eq!(entries(&dir.path().join(".vegapunk")), Vec::<String>::new());
    }

    fn doctor_text(root: &Path) -> (Result<Outcome, Error>, String) {
        let mut out = Vec::new();
        let result = doctor(root, false, &mut out);
        (result, String::from_utf8(out).unwrap())
    }

    fn check_line<'a>(text: &'a str, title: &str) -> &'a str {
        text.lines()
            .find(|line| line.get(12..).is_some_and(|rest| rest.starts_with(title)))
            .unwrap_or_default()
    }

    #[test]
    fn dr_02_manifest_errors_become_a_check() {
        let dir = tempfile::tempdir().unwrap();
        project(dir.path());
        let (result, text) = doctor_text(dir.path());
        assert!(matches!(result, Ok(Outcome::Problems)), "{result:?}");
        assert!(
            check_line(&text, "Manifest ").contains(
                "problem   Manifest               no Vegapunk project here: .vegapunk/project.toml \
                 was not found"
            ),
            "{text}"
        );
        assert!(text.contains("Run vegapunk init to create one."), "{text}");
        assert!(text.starts_with("Project:   no valid manifest\n"));
        fs::create_dir(dir.path().join(".vegapunk")).unwrap();
        let (_, text) = doctor_text(dir.path());
        assert!(text.contains(".vegapunk exists, but .vegapunk/project.toml was not found"));
        fs::write(dir.path().join(".vegapunk/project.toml"), "schema = 0\n").unwrap();
        let (result, text) = doctor_text(dir.path());
        assert!(matches!(result, Ok(Outcome::Problems)));
        assert!(
            text.contains("problem   Manifest               invalid manifest"),
            "{text}"
        );
        assert!(text.contains("Fix it by hand"), "{text}");
        fs::remove_file(dir.path().join(".vegapunk/project.toml")).unwrap();
        std::os::unix::fs::symlink("elsewhere", dir.path().join(".vegapunk/project.toml")).unwrap();
        let (result, text) = doctor_text(dir.path());
        assert!(matches!(result, Ok(Outcome::Problems)));
        assert!(
            text.contains(".vegapunk/project.toml is a symbolic link"),
            "{text}"
        );
    }

    #[test]
    fn dr_02_vegapunk_as_a_file() {
        let dir = tempfile::tempdir().unwrap();
        project(dir.path());
        fs::write(dir.path().join(".vegapunk"), "").unwrap();
        let (result, text) = doctor_text(dir.path());
        assert!(matches!(result, Ok(Outcome::Problems)));
        assert!(
            text.contains(".vegapunk is a regular file, not a directory"),
            "{text}"
        );
        assert!(
            check_line(&text, "Temporary file").contains(
                "unknown   Temporary file         could not check .vegapunk/project.toml.tmp: \
                 .vegapunk is not a directory"
            ),
            "{text}"
        );
    }

    #[test]
    fn dr_02_read_failures_stay_runtime_errors() {
        let dir = tempfile::tempdir().unwrap();
        project(dir.path());
        init(dir.path(), &named("acme"), &mut Vec::new()).unwrap();
        let manifest = dir.path().join(".vegapunk/project.toml");
        fs::set_permissions(
            &manifest,
            std::os::unix::fs::PermissionsExt::from_mode(0o000),
        )
        .unwrap();
        let readable = fs::read(&manifest).is_ok();
        let (result, _) = doctor_text(dir.path());
        fs::set_permissions(
            &manifest,
            std::os::unix::fs::PermissionsExt::from_mode(0o644),
        )
        .unwrap();
        if !readable {
            assert!(
                matches!(result, Err(Error::Io { action: "read", .. })),
                "{result:?}"
            );
        }
    }

    #[test]
    fn dr_03_closed_output_exits_with_0() {
        let dir = tempfile::tempdir().unwrap();
        project(dir.path());
        assert!(matches!(
            doctor(dir.path(), false, &mut BrokenPipe),
            Ok(Outcome::Closed)
        ));
        assert!(matches!(
            doctor(dir.path(), true, &mut FailsAfter(10)),
            Err(Error::Output(_))
        ));
    }

    #[test]
    fn dr_01_doctor_changes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        project(dir.path());
        init(dir.path(), &named("acme"), &mut Vec::new()).unwrap();
        let before = entries(dir.path());
        let manifest = fs::read(dir.path().join(".vegapunk/project.toml")).unwrap();
        let (result, text) = doctor_text(dir.path());
        assert!(matches!(result, Ok(Outcome::Healthy)), "{result:?}");
        assert!(text.starts_with("Project:   acme\n"));
        assert_eq!(entries(dir.path()), before);
        assert_eq!(entries(&dir.path().join(".vegapunk")), ["project.toml"]);
        assert_eq!(
            fs::read(dir.path().join(".vegapunk/project.toml")).unwrap(),
            manifest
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
