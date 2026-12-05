//! The project doctor (Spec 005): judges what Vegapunk sees of a project.
//! No I/O: `project::doctor` gathers the inputs.

use crate::detect::{Detected, Detection, Gap, GapKind, RelPath};
use crate::discover::{Category, Finding, GIT, GitHead};
use crate::manifest::{Layout, Manifest, PATH, SCHEMA};

/// What is at `.vegapunk/project.toml.tmp` (005-CHK-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Temporary {
    /// Nothing, or no `.vegapunk` directory.
    Absent,
    /// Something: a file, a directory, a link, or anything else.
    Present,
    /// It could not be checked, for this reason.
    Unchecked(String),
}

/// A check's verdict (005 section 4).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// Nothing to look at.
    Ok,
    /// Worth looking at; never changes the exit code.
    Warning,
    /// One of the conditions exit code 0 certifies is not met.
    Problem,
    /// The check cannot be judged.
    Unknown,
}

impl Status {
    /// The name used in reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::Warning => "warning",
            Self::Problem => "problem",
            Self::Unknown => "unknown",
        }
    }
}

/// One judgment (005-CHK-01 to 005-CHK-06). Text is raw: reports escape it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Check {
    /// The stable identifier, such as `layout`.
    pub id: &'static str,
    /// The title people read, such as `Layout`.
    pub title: &'static str,
    /// The verdict.
    pub status: Status,
    /// One line that says what was seen.
    pub message: String,
    /// What to do, one line each; empty when there is nothing to do.
    pub advice: Vec<String>,
    /// Every path the check rests on, sorted.
    pub evidence: Vec<RelPath>,
}

/// What reading the manifest gave (005 section 4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ManifestState {
    /// A valid manifest, and whether it is in the form Vegapunk writes.
    Valid {
        /// The manifest.
        manifest: Manifest,
        /// Whether its bytes are those Vegapunk writes (002-CMD-04).
        canonical: bool,
    },
    /// No `.vegapunk`.
    Missing {
        /// The error's first line.
        message: String,
        /// The error's other lines.
        advice: Vec<String>,
    },
    /// `.vegapunk` without a manifest.
    Interrupted {
        /// The error's first line.
        message: String,
        /// The error's other lines.
        advice: Vec<String>,
    },
    /// An invalid manifest, or `.vegapunk` or the manifest of the wrong type.
    Broken {
        /// The error's first line.
        message: String,
        /// The error's other lines.
        advice: Vec<String>,
    },
}

impl ManifestState {
    const fn valid(&self) -> Option<(&Manifest, bool)> {
        match self {
            Self::Valid {
                manifest,
                canonical,
            } => Some((manifest, *canonical)),
            _ => None,
        }
    }
}

/// Everything the checks judge.
pub struct Input<'a> {
    /// What reading the manifest gave.
    pub manifest: &'a ManifestState,
    /// What is at the temporary file's path.
    pub temporary: &'a Temporary,
    /// What detection found.
    pub detection: &'a Detection,
    /// Discovery's findings, sorted (003-DIS-06).
    pub findings: &'a [Finding],
    /// The excluded directories with an effect (005-DET-01).
    pub met_exclusions: &'a [RelPath],
    /// Each gap, worded as the project report words it.
    pub gap_lines: &'a [String],
    /// The regular files the walk took as project markers, which tells an
    /// unreadable root file from an unreadable directory of the same name.
    pub marker_files: &'a [RelPath],
    /// Whether the directory's name can be the project name (001-INI-02).
    pub default_name_valid: bool,
    /// Whether excluding this directory could ever change what the walk
    /// sees: one it would enter, or a directory marker of discovery.
    pub can_have_effect: &'a dyn Fn(&RelPath) -> bool,
}

/// Where a check looks (005-CHK-06): anywhere the walk goes outside hidden
/// directories, and these directories.
#[derive(Debug, Clone, Copy)]
struct Places {
    anywhere: bool,
    directories: &'static [&'static str],
    /// Directories that are themselves markers of the check, such as `.jj`.
    markers: &'static [&'static str],
}

const VERSION_CONTROL: Places = Places {
    anywhere: false,
    directories: &["."],
    markers: &[".git", ".hg", ".jj", ".svn"],
};
const README: Places = Places {
    anywhere: false,
    directories: &[".", ".github", "docs"],
    markers: &[],
};
const LICENSE: Places = Places {
    anywhere: false,
    directories: &["."],
    markers: &[],
};
const CI: Places = Places {
    anywhere: false,
    directories: &[".", ".github/workflows", ".circleci", ".buildkite"],
    markers: &[],
};
const AGENT_INSTRUCTIONS: Places = Places {
    anywhere: true,
    directories: &[".claude", ".cursor", ".github"],
    markers: &[".cursor/rules"],
};

/// How many evidence paths a message shows before it counts the rest.
const SHOWN_EVIDENCE: usize = 3;

/// The twelve checks, in the order of 005-CHK (005-DR-01).
#[must_use]
pub fn checks(input: &Input<'_>) -> Vec<Check> {
    vec![
        manifest(input),
        manifest_form(input),
        temporary(input),
        layout(input),
        layout_agreement(input),
        detection(input),
        exclusions(input),
        version_control(input),
        presence(
            input,
            ("readme", "README"),
            |finding| finding.category == Category::Documents && finding.name == "README",
            README,
            "none found in the project directory, .github, or docs",
            &[
                "Add a README that says what the project is and how to use it, unless it is \
               documented elsewhere, such as at the root of a larger repository.",
            ],
        ),
        presence(
            input,
            ("license", "License"),
            |finding| finding.category == Category::Documents && finding.name == "License",
            LICENSE,
            "none found in the project directory",
            &["Add a license file, such as LICENSE, unless the license is stated elsewhere."],
        ),
        presence(
            input,
            ("ci", "CI"),
            |finding| finding.category == Category::Ci,
            CI,
            "none found in the project directory, .github/workflows, .circleci, or .buildkite",
            &[
                "Add CI configuration, such as .github/workflows/ci.yml, unless CI is configured \
               outside the repository.",
            ],
        ),
        presence(
            input,
            ("agent_instructions", "Agent instructions"),
            |finding| finding.category == Category::AgentInstructions,
            AGENT_INSTRUCTIONS,
            "none found in the project's directories, .claude, .cursor, or .github",
            &[
                "Add an AGENTS.md that tells coding agents how to build, test, and change the \
               project, unless no coding agent works on it. The Vegapunk Agent Skill, \
               skills/vegapunk/SKILL.md in the Vegapunk repository, teaches them to use \
               Vegapunk.",
            ],
        ),
    ]
}

fn check(
    (id, title): (&'static str, &'static str),
    status: Status,
    message: impl Into<String>,
    advice: &[&str],
) -> Check {
    Check {
        id,
        title,
        status,
        message: message.into(),
        advice: advice.iter().map(|line| (*line).to_owned()).collect(),
        evidence: Vec::new(),
    }
}

const NO_VALID_MANIFEST: &str = "no valid manifest";

fn manifest(input: &Input<'_>) -> Check {
    const ID: (&str, &str) = ("manifest", "Manifest");
    match input.manifest {
        ManifestState::Valid { .. } => Check {
            evidence: vec![RelPath::from_bytes(PATH.as_bytes().to_vec())],
            ..check(ID, Status::Ok, format!("valid, schema {SCHEMA}"), &[])
        },
        ManifestState::Missing { message, advice } => {
            let mut advice = advice.clone();
            if !input.default_name_valid {
                advice.push(
                    "The directory's name cannot be the project name: give one with \
                     --name=<name>."
                        .to_owned(),
                );
            }
            if matches!(input.detection.layout, Detected::Ambiguous(_)) {
                advice.push(
                    "The layout is undecided: give it to vegapunk init too (see the Layout check)."
                        .to_owned(),
                );
            }
            Check {
                advice,
                ..check(ID, Status::Problem, message.as_str(), &[])
            }
        }
        ManifestState::Interrupted { message, advice } => Check {
            advice: advice.clone(),
            ..check(ID, Status::Problem, message.as_str(), &[])
        },
        ManifestState::Broken { message, .. } => check(
            ID,
            Status::Problem,
            message.as_str(),
            &[
                "Fix it by hand, following docs/project.md in the Vegapunk repository, or move \
               .vegapunk aside and run vegapunk init again.",
            ],
        ),
    }
}

fn manifest_form(input: &Input<'_>) -> Check {
    const ID: (&str, &str) = ("manifest_form", "Manifest form");
    match input.manifest.valid() {
        None => check(ID, Status::Unknown, NO_VALID_MANIFEST, &[]),
        Some((_, true)) => check(ID, Status::Ok, "in the form vegapunk writes", &[]),
        Some((_, false)) => check(
            ID,
            Status::Warning,
            "differs from the form vegapunk writes, so vegapunk config will refuse to change it",
            &[
                "vegapunk config will print the edit to make by hand. To let it change the \
               manifest, remove what it does not write, such as comments.",
            ],
        ),
    }
}

const TEMPORARY_PATH: &str = ".vegapunk/project.toml.tmp";

fn temporary(input: &Input<'_>) -> Check {
    const ID: (&str, &str) = ("temporary", "Temporary file");
    match input.temporary {
        Temporary::Absent => check(ID, Status::Ok, "nothing at .vegapunk/project.toml.tmp", &[]),
        Temporary::Present => Check {
            evidence: vec![RelPath::from_bytes(TEMPORARY_PATH.as_bytes().to_vec())],
            ..check(
                ID,
                Status::Problem,
                "something is at .vegapunk/project.toml.tmp, so vegapunk config refuses to \
                 change the manifest",
                &[
                    "If an earlier vegapunk command was interrupted and none is running, remove \
                   it.",
                ],
            )
        },
        Temporary::Unchecked(reason) => check(
            ID,
            Status::Unknown,
            format!("could not check .vegapunk/project.toml.tmp: {reason}"),
            &[],
        ),
    }
}

/// Advice that runs `vegapunk config`: a present temporary file comes
/// first, since `config` refuses to change the manifest while it is there.
fn config_advice(input: &Input<'_>, lines: &[&str]) -> Vec<String> {
    let mut advice = Vec::new();
    if *input.temporary == Temporary::Present {
        advice.push(
            "First remove .vegapunk/project.toml.tmp, if no vegapunk command is running (see the \
             Temporary file check)."
                .to_owned(),
        );
    }
    advice.extend(lines.iter().map(|line| (*line).to_owned()));
    advice
}

fn manifest_path() -> RelPath {
    RelPath::from_bytes(PATH.as_bytes().to_vec())
}

/// The layout detection settled.
const fn detected(detection: &Detection) -> Option<Layout> {
    match detection.layout {
        Detected::Single => Some(Layout::Single),
        Detected::Monorepo => Some(Layout::Monorepo),
        Detected::NoProjects | Detected::Ambiguous(_) => None,
    }
}

fn layout(input: &Input<'_>) -> Check {
    const ID: (&str, &str) = ("layout", "Layout");
    let recorded = input
        .manifest
        .valid()
        .and_then(|(manifest, _)| manifest.layout);
    if let Some(layout) = recorded {
        return Check {
            evidence: vec![manifest_path()],
            ..check(
                ID,
                Status::Ok,
                format!("{}, recorded in {PATH}", layout.as_str()),
                &[],
            )
        };
    }
    let evidence = &input.detection.evidence;
    match (detected(input.detection), input.detection.layout) {
        (Some(layout), _) => Check {
            evidence: sorted(evidence.clone()),
            ..check(
                ID,
                Status::Ok,
                format!("{}, detected from {}", layout.as_str(), shortened(evidence)),
                &[],
            )
        },
        (None, Detected::Ambiguous(reason)) => {
            let message = format!("undecided: {}", reason.describe());
            let advice: Vec<String> = match input.manifest {
                ManifestState::Valid {
                    canonical: true, ..
                } => config_advice(
                    input,
                    &[
                        "To decide, run one of:",
                        "  vegapunk config set layout monorepo",
                        "  vegapunk config set layout single",
                        "Or exclude directories that are not part of the project:",
                        "  vegapunk config add exclude -- <directory>",
                    ],
                ),
                ManifestState::Valid { .. } => vec![
                    "Add layout = \"monorepo\" or layout = \"single\" under [project] in \
                     .vegapunk/project.toml, or exclude directories under [detection]."
                        .to_owned(),
                ],
                ManifestState::Missing { .. } => [
                    "To decide, run one of:",
                    "  vegapunk init --layout monorepo",
                    "  vegapunk init --layout single",
                    "Or exclude directories that are not part of the project:",
                    "  vegapunk init --exclude=<directory>",
                ]
                .iter()
                .map(|line| (*line).to_owned())
                .collect(),
                ManifestState::Interrupted { .. } | ManifestState::Broken { .. } => vec![
                    "Fix the manifest first (see the Manifest check); then decide the layout."
                        .to_owned(),
                ],
            };
            Check {
                advice,
                ..check(ID, Status::Problem, message, &[])
            }
        }
        (None, _) => check(
            ID,
            Status::Ok,
            "no projects found yet, nothing to decide",
            &[],
        ),
    }
}

fn layout_agreement(input: &Input<'_>) -> Check {
    const ID: (&str, &str) = ("layout_agreement", "Recorded layout");
    let Some((manifest, canonical)) = input.manifest.valid() else {
        return check(ID, Status::Unknown, NO_VALID_MANIFEST, &[]);
    };
    let Some(recorded) = manifest.layout else {
        return check(ID, Status::Ok, "no layout is recorded", &[]);
    };
    match detected(input.detection) {
        None => check(ID, Status::Ok, "detection does not settle it", &[]),
        Some(found) if found == recorded => check(ID, Status::Ok, "agrees with detection", &[]),
        Some(found) => {
            let message = format!(
                "{} is recorded, but detection finds {} from {}",
                recorded.as_str(),
                found.as_str(),
                shortened(&input.detection.evidence)
            );
            let advice = if canonical {
                config_advice(
                    input,
                    &[format!(
                        "If the recorded layout is wrong, run: vegapunk config set layout {}",
                        found.as_str()
                    )
                    .as_str()],
                )
            } else {
                vec![format!(
                    "If the recorded layout is wrong, change layout under [project] in \
                     .vegapunk/project.toml to \"{}\".",
                    found.as_str()
                )]
            };
            let mut evidence = input.detection.evidence.clone();
            evidence.push(manifest_path());
            Check {
                advice,
                evidence: sorted(evidence),
                ..check(ID, Status::Warning, message, &[])
            }
        }
    }
}

fn detection(input: &Input<'_>) -> Check {
    const ID: (&str, &str) = ("detection", "Detection");
    if input.detection.complete() {
        return check(ID, Status::Ok, "complete", &[]);
    }
    let mut advice = input.gap_lines.to_vec();
    let gaps = &input.detection.gaps;
    if gaps.iter().any(|gap| !at_a_file(input, gap)) {
        advice.push(
            "A gap at a directory can hide projects and findings. Make an unreadable directory \
             readable, or exclude a directory that is not part of the project."
                .to_owned(),
        );
    }
    if gaps.iter().any(|gap| at_a_file(input, gap)) {
        advice.push(
            "A root file that is too large, unreadable, or not valid can hide a workspace \
             declaration: fix the file. Excluding applies to directories only."
                .to_owned(),
        );
    }
    Check {
        advice,
        evidence: sorted(gaps.iter().map(|gap| gap.path.clone()).collect()),
        ..check(ID, Status::Warning, "incomplete", &[])
    }
}

fn exclusions(input: &Input<'_>) -> Check {
    const ID: (&str, &str) = ("exclusions", "Excluded directories");
    let Some((manifest, canonical)) = input.manifest.valid() else {
        return check(ID, Status::Unknown, NO_VALID_MANIFEST, &[]);
    };
    if manifest.exclude.is_empty() {
        return check(ID, Status::Ok, "none", &[]);
    }
    let all: Vec<RelPath> = manifest
        .exclude
        .iter()
        .map(|path| RelPath::from_bytes(path.as_bytes().to_vec()))
        .collect();
    let without: Vec<RelPath> = all
        .iter()
        .filter(|path| !input.met_exclusions.contains(path))
        .cloned()
        .collect();
    if without.is_empty() {
        let message = match all.len() {
            1 => "1 excluded, with an effect".to_owned(),
            count => format!("{count} excluded, all with an effect"),
        };
        return Check {
            evidence: sorted(all),
            ..check(ID, Status::Ok, message, &[])
        };
    }
    // One that could matter, in a directory a gap could hide, may simply
    // not have been met; the others are known to have no effect.
    let hiding = |path: &RelPath| -> Vec<RelPath> {
        if !(input.can_have_effect)(path) {
            return Vec::new();
        }
        input
            .detection
            .gaps
            .iter()
            .filter(|gap| hides_directory(input, gap, &path.parent()))
            .map(|gap| gap.path.clone())
            .collect()
    };
    let (hidden, known): (Vec<RelPath>, Vec<RelPath>) = without
        .iter()
        .cloned()
        .partition(|path| !hiding(path).is_empty());
    let gaps: Vec<RelPath> = hidden.iter().flat_map(hiding).collect();
    let mut advice: Vec<String> = Vec::new();
    if !known.is_empty() {
        advice.push(
            "Detection never meets those with no effect where excluding them would change \
             anything: they do not exist, are not directories, or are inside a directory it \
             skips or excludes."
                .to_owned(),
        );
        if canonical {
            advice.extend(config_advice(
                input,
                &["Remove one with: vegapunk config remove exclude -- <directory>"],
            ));
        } else {
            advice.push(
                "Remove them from exclude under [detection] in .vegapunk/project.toml.".to_owned(),
            );
        }
    }
    let no_effect = format!("no effect: {}", quoted_list(&known));
    let (status, message) = match (hidden.is_empty(), known.is_empty()) {
        (true, _) => (Status::Warning, no_effect),
        (false, true) => (
            Status::Unknown,
            format!("{} may be hidden by a detection gap", quoted_list(&hidden)),
        ),
        (false, false) => (
            Status::Unknown,
            format!(
                "{} may be hidden by a detection gap; {no_effect}",
                quoted_list(&hidden)
            ),
        ),
    };
    let mut evidence = without;
    evidence.extend(gaps);
    Check {
        advice,
        evidence: sorted(evidence),
        ..check(ID, status, message, &[])
    }
}

fn version_control(input: &Input<'_>) -> Check {
    const ID: (&str, &str) = ("version_control", "Version control");
    let found: Vec<&Finding> = input
        .findings
        .iter()
        .filter(|finding| finding.category == Category::VersionControl)
        .collect();
    if found.is_empty() {
        return absent(
            input,
            ID,
            VERSION_CONTROL,
            "none found in the project directory",
            &[
                "Put the project under version control, such as Git. If it is inside a larger \
               repository, this is expected: Vegapunk does not look above the project \
               directory.",
            ],
        );
    }
    let unverified = found
        .iter()
        .any(|finding| finding.head == Some(GitHead::Unknown));
    let (status, advice): (Status, &[&str]) = if unverified {
        (
            Status::Warning,
            &[
                "Git's head could not be verified: .git/HEAD is missing, unreadable, or does not \
               name a branch or a commit Vegapunk recognizes.",
            ],
        )
    } else {
        (Status::Ok, &[])
    };
    Check {
        evidence: evidence_of(&found),
        ..check(ID, status, describe(&found), advice)
    }
}

fn presence(
    input: &Input<'_>,
    id: (&'static str, &'static str),
    belongs: impl Fn(&Finding) -> bool,
    places: Places,
    looked: &str,
    advice: &[&str],
) -> Check {
    let found: Vec<&Finding> = input
        .findings
        .iter()
        .filter(|finding| belongs(finding))
        .collect();
    if found.is_empty() {
        return absent(input, id, places, looked, advice);
    }
    Check {
        evidence: evidence_of(&found),
        ..check(id, Status::Ok, describe(&found), &[])
    }
}

/// A check for something discovery did not see: a warning, or unknown when a
/// gap could hide it (005-CHK-06). A place inside an excluded directory can
/// hold nothing, so no gap hides it; the advice names the exclusions that
/// hide places the check looks at.
fn absent(
    input: &Input<'_>,
    id: (&'static str, &'static str),
    places: Places,
    looked: &str,
    advice: &[&str],
) -> Check {
    let excluded: Vec<RelPath> = input
        .manifest
        .valid()
        .map(|(manifest, _)| manifest.exclude.as_slice())
        .unwrap_or_default()
        .iter()
        .map(|path| RelPath::from_bytes(path.as_bytes().to_vec()))
        .collect();
    let blocked = |place: &RelPath| excluded.iter().any(|path| within(place, path));
    let hiding: Vec<RelPath> = input
        .detection
        .gaps
        .iter()
        .filter(|gap| {
            stopped_the_walk(gap)
                || (!at_a_file(input, gap)
                    && ((places.anywhere && !gap.path.has_hidden_component())
                        || places.directories.iter().any(|place| {
                            let place = RelPath::from_bytes(place.as_bytes().to_vec());
                            !blocked(&place) && within(&place, &gap.path)
                        })))
        })
        .map(|gap| gap.path.clone())
        .collect();
    if !hiding.is_empty() {
        return Check {
            evidence: sorted(hiding),
            ..check(
                id,
                Status::Unknown,
                format!("{looked}, but a detection gap could hide one"),
                &[],
            )
        };
    }
    let mut advice: Vec<String> = advice.iter().map(|line| (*line).to_owned()).collect();
    let relevant: Vec<RelPath> = excluded
        .iter()
        .filter(|path| {
            (places.anywhere && !path.has_hidden_component())
                || places
                    .markers
                    .iter()
                    .any(|marker| path.as_bytes() == marker.as_bytes())
                || places.directories.iter().any(|place| {
                    !path.is_root() && within(&RelPath::from_bytes(place.as_bytes().to_vec()), path)
                })
        })
        .cloned()
        .collect();
    if !relevant.is_empty() {
        advice.push(format!(
            "Detection does not look in excluded directories: {}. Put the file where it looks, \
             or stop excluding the directory.",
            quoted_list(&relevant)
        ));
    }
    Check {
        advice,
        ..check(id, Status::Warning, looked, &[])
    }
}

/// Whether a gap names a file, which hides no directory (005-CHK-06).
fn at_a_file(input: &Input<'_>, gap: &Gap) -> bool {
    match gap.kind {
        GapKind::TooLarge | GapKind::Unparsable => true,
        // Only a root file is read, so only a gap in the project directory
        // can be at one; the walk took it as a project marker.
        GapKind::Unreadable => {
            gap.path.parent().is_root() && input.marker_files.contains(&gap.path)
        }
        GapKind::EntryLimit => false,
    }
}

/// Whether the walk stopped at this gap, leaving later directories unvisited.
fn stopped_the_walk(gap: &Gap) -> bool {
    gap.kind == GapKind::EntryLimit && !gap.path.has_hidden_component()
}

/// Whether a gap could hide what is in `directory`.
fn hides_directory(input: &Input<'_>, gap: &Gap, directory: &RelPath) -> bool {
    stopped_the_walk(gap) || (!at_a_file(input, gap) && within(directory, &gap.path))
}

/// Whether `path` is `directory` or below it.
fn within(path: &RelPath, directory: &RelPath) -> bool {
    let (path, directory_bytes) = (path.as_bytes(), directory.as_bytes());
    directory.is_root()
        || path == directory_bytes
        || path
            .strip_prefix(directory_bytes)
            .is_some_and(|rest| rest.first() == Some(&b'/'))
}

/// Findings as `<names>: <paths>`, with at most three paths in all.
fn describe(found: &[&Finding]) -> String {
    let names: Vec<String> = found.iter().map(|finding| name(finding)).collect();
    format!("{}: {}", names.join(", "), shortened(&evidence_of(found)))
}

/// A finding's name; Git's says its head, as in the project report.
fn name(finding: &Finding) -> String {
    match &finding.head {
        Some(GitHead::Branch(branch)) => format!("{GIT}, branch {branch}"),
        Some(GitHead::Detached) => format!("{GIT}, detached HEAD"),
        Some(GitHead::Unknown) => format!("{GIT}, head unknown"),
        Some(GitHead::File) => format!("{GIT}, .git is a file"),
        None => finding.name.to_owned(),
    }
}

/// Every evidence path of these findings, sorted and each once.
fn evidence_of(found: &[&Finding]) -> Vec<RelPath> {
    sorted(
        found
            .iter()
            .flat_map(|finding| finding.evidence.iter().cloned())
            .collect(),
    )
}

fn sorted(mut paths: Vec<RelPath>) -> Vec<RelPath> {
    paths.sort();
    paths.dedup();
    paths
}

/// Up to three paths, then a count, as in the project report (005-RPT-01).
fn shortened(paths: &[RelPath]) -> String {
    let shown: Vec<String> = paths
        .iter()
        .take(SHOWN_EVIDENCE)
        .map(RelPath::display)
        .collect();
    with_count(&shown, paths.len())
}

/// Up to three paths in double quotes, then a count.
fn quoted_list(paths: &[RelPath]) -> String {
    let shown: Vec<String> = paths
        .iter()
        .take(SHOWN_EVIDENCE)
        .map(|path| quote(&path.display()))
        .collect();
    with_count(&shown, paths.len())
}

fn with_count(shown: &[String], total: usize) -> String {
    let rest = total.saturating_sub(SHOWN_EVIDENCE);
    if rest == 0 {
        shown.join(", ")
    } else {
        format!("{} (+{rest} more)", shown.join(", "))
    }
}

/// `text` in double quotes, with `"` and `\` escaped by a backslash.
fn quote(text: &str) -> String {
    format!("\"{}\"", text.replace('\\', "\\\\").replace('"', "\\\""))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::{Gap, GapKind, Listing, RelPath, analyze};
    use crate::discover::{Category, Finding, GitHead};
    use crate::manifest::{Layout, Manifest};

    fn path(text: &str) -> RelPath {
        RelPath::from_bytes(text.as_bytes().to_vec())
    }

    fn detection(markers: &[&str], gaps: &[(GapKind, &str)]) -> Detection {
        analyze(&Listing {
            markers: markers.iter().map(|marker| path(marker)).collect(),
            gaps: gaps
                .iter()
                .map(|(kind, at)| Gap {
                    kind: *kind,
                    path: path(at),
                })
                .collect(),
            ..Listing::default()
        })
    }

    fn finding(category: Category, name: &'static str, evidence: &[&str]) -> Finding {
        Finding {
            category,
            name,
            evidence: evidence.iter().map(|at| path(at)).collect(),
            head: None,
        }
    }

    fn git(head: GitHead) -> Finding {
        Finding {
            head: Some(head),
            ..finding(Category::VersionControl, "Git", &[".git"])
        }
    }

    /// Discovery's findings for a healthy project.
    fn healthy() -> Vec<Finding> {
        vec![
            git(GitHead::Branch("main".to_owned())),
            finding(
                Category::Ci,
                "GitHub Actions",
                &[".github/workflows/ci.yml"],
            ),
            finding(Category::AgentInstructions, "AGENTS.md", &["AGENTS.md"]),
            finding(Category::Documents, "License", &["LICENSE"]),
            finding(Category::Documents, "README", &["README.md"]),
        ]
    }

    fn valid(layout: Option<Layout>, exclude: &[&str], canonical: bool) -> ManifestState {
        ManifestState::Valid {
            manifest: Manifest {
                name: "acme".to_owned(),
                layout,
                exclude: exclude.iter().map(|path| (*path).to_owned()).collect(),
            },
            canonical,
        }
    }

    fn broken() -> ManifestState {
        ManifestState::Broken {
            message: "invalid manifest .vegapunk/project.toml:1:1: expected a table".to_owned(),
            advice: Vec::new(),
        }
    }

    struct Case {
        manifest: ManifestState,
        temporary: Temporary,
        detection: Detection,
        findings: Vec<Finding>,
        met: Vec<RelPath>,
        gap_lines: Vec<String>,
        files: Vec<RelPath>,
        default_name_valid: bool,
        effect: fn(&RelPath) -> bool,
    }

    impl Case {
        fn healthy() -> Self {
            Self {
                manifest: valid(None, &[], true),
                temporary: Temporary::Absent,
                detection: detection(&["Cargo.toml"], &[]),
                findings: healthy(),
                met: Vec::new(),
                gap_lines: Vec::new(),
                files: vec![path("Cargo.toml")],
                default_name_valid: true,
                effect: |_| true,
            }
        }

        fn checks(&self) -> Vec<Check> {
            checks(&Input {
                manifest: &self.manifest,
                temporary: &self.temporary,
                detection: &self.detection,
                findings: &self.findings,
                met_exclusions: &self.met,
                gap_lines: &self.gap_lines,
                marker_files: &self.files,
                default_name_valid: self.default_name_valid,
                can_have_effect: &self.effect,
            })
        }

        fn check(&self, id: &str) -> Check {
            self.checks()
                .into_iter()
                .find(|check| check.id == id)
                .expect("a check with that identifier")
        }
    }

    fn status_and_message(check: &Check) -> (Status, &str) {
        (check.status, check.message.as_str())
    }

    #[test]
    fn s005_doc_01_cli_doc_lists_every_check() {
        let doc = include_str!("../docs/cli.md");
        let section = doc
            .split_once("\n### `vegapunk doctor`\n")
            .map(|(_, rest)| {
                rest.split_once("\n### ")
                    .map_or(rest, |(section, _)| section)
            })
            .unwrap_or_default();
        let rows: Vec<(String, String)> = section
            .lines()
            .filter_map(|line| {
                let mut cells = line.strip_prefix("| `")?.splitn(2, "` | ");
                let id = cells.next()?.to_owned();
                let title = cells.next()?.split(" | ").next()?.to_owned();
                Some((id, title))
            })
            .collect();
        let code: Vec<(String, String)> = Case::healthy()
            .checks()
            .iter()
            .map(|check| (check.id.to_owned(), check.title.to_owned()))
            .collect();
        assert_eq!(rows, code);
    }

    #[test]
    fn chk_01_order_and_identifiers() {
        let checks = Case::healthy().checks();
        let ids: Vec<(&str, &str)> = checks.iter().map(|check| (check.id, check.title)).collect();
        assert_eq!(
            ids,
            [
                ("manifest", "Manifest"),
                ("manifest_form", "Manifest form"),
                ("temporary", "Temporary file"),
                ("layout", "Layout"),
                ("layout_agreement", "Recorded layout"),
                ("detection", "Detection"),
                ("exclusions", "Excluded directories"),
                ("version_control", "Version control"),
                ("readme", "README"),
                ("license", "License"),
                ("ci", "CI"),
                ("agent_instructions", "Agent instructions"),
            ]
        );
        assert!(
            checks.iter().all(|check| check.status == Status::Ok),
            "{checks:?}"
        );
    }

    #[test]
    fn chk_01_manifest() {
        let case = Case::healthy();
        assert_eq!(
            status_and_message(&case.check("manifest")),
            (Status::Ok, "valid, schema 0")
        );
        let case = Case {
            manifest: ManifestState::Missing {
                message: "no Vegapunk project here: .vegapunk/project.toml was not found"
                    .to_owned(),
                advice: vec!["Run vegapunk init to create one.".to_owned()],
            },
            ..Case::healthy()
        };
        let check = case.check("manifest");
        assert_eq!(check.status, Status::Problem);
        assert_eq!(check.advice, ["Run vegapunk init to create one."]);
        let case = Case {
            manifest: broken(),
            ..Case::healthy()
        };
        let check = case.check("manifest");
        assert_eq!(
            status_and_message(&check),
            (
                Status::Problem,
                "invalid manifest .vegapunk/project.toml:1:1: expected a table"
            )
        );
        assert_eq!(
            check.advice,
            [
                "Fix it by hand, following docs/project.md in the Vegapunk repository, or move \
                 .vegapunk aside and run vegapunk init again."
            ]
        );
        for id in ["manifest_form", "layout_agreement", "exclusions"] {
            assert_eq!(
                status_and_message(&case.check(id)),
                (Status::Unknown, "no valid manifest"),
                "{id}"
            );
        }
    }

    #[test]
    fn chk_02_manifest_form() {
        let case = Case {
            manifest: valid(None, &[], false),
            ..Case::healthy()
        };
        let check = case.check("manifest_form");
        assert_eq!(
            status_and_message(&check),
            (
                Status::Warning,
                "differs from the form vegapunk writes, so vegapunk config will refuse to change it"
            )
        );
        assert_eq!(check.advice.len(), 1);
        assert_eq!(
            status_and_message(&Case::healthy().check("manifest_form")),
            (Status::Ok, "in the form vegapunk writes")
        );
    }

    #[test]
    fn chk_02_temporary() {
        assert_eq!(
            status_and_message(&Case::healthy().check("temporary")),
            (Status::Ok, "nothing at .vegapunk/project.toml.tmp")
        );
        let case = Case {
            temporary: Temporary::Present,
            ..Case::healthy()
        };
        let check = case.check("temporary");
        assert_eq!(
            status_and_message(&check),
            (
                Status::Problem,
                "something is at .vegapunk/project.toml.tmp, so vegapunk config refuses to change \
                 the manifest"
            )
        );
        assert_eq!(
            check.advice,
            ["If an earlier vegapunk command was interrupted and none is running, remove it."]
        );
        let case = Case {
            temporary: Temporary::Unchecked(".vegapunk is not a directory".to_owned()),
            ..Case::healthy()
        };
        assert_eq!(
            status_and_message(&case.check("temporary")),
            (
                Status::Unknown,
                "could not check .vegapunk/project.toml.tmp: .vegapunk is not a directory"
            )
        );
    }

    #[test]
    fn chk_03_layout() {
        let recorded = Case {
            manifest: valid(Some(Layout::Monorepo), &[], true),
            ..Case::healthy()
        };
        assert_eq!(
            status_and_message(&recorded.check("layout")),
            (Status::Ok, "monorepo, recorded in .vegapunk/project.toml")
        );
        assert_eq!(
            status_and_message(&Case::healthy().check("layout")),
            (Status::Ok, "single, detected from Cargo.toml")
        );
        assert_eq!(
            Case::healthy().check("layout").evidence,
            [path("Cargo.toml")]
        );
        let none = Case {
            detection: detection(&[], &[]),
            ..Case::healthy()
        };
        assert_eq!(
            status_and_message(&none.check("layout")),
            (Status::Ok, "no projects found yet, nothing to decide")
        );
        let undecided = Case {
            detection: detection(&["a/Cargo.toml", "b/go.mod"], &[]),
            ..Case::healthy()
        };
        let check = undecided.check("layout");
        assert_eq!(
            status_and_message(&check),
            (
                Status::Problem,
                "undecided: projects were found in more than one directory, and no workspace \
                 file declares them"
            )
        );
        assert_eq!(
            check.advice,
            [
                "To decide, run one of:",
                "  vegapunk config set layout monorepo",
                "  vegapunk config set layout single",
                "Or exclude directories that are not part of the project:",
                "  vegapunk config add exclude -- <directory>",
            ]
        );
        let missing = Case {
            manifest: ManifestState::Missing {
                message: String::new(),
                advice: Vec::new(),
            },
            ..undecided
        };
        assert_eq!(
            missing.check("layout").advice,
            [
                "To decide, run one of:",
                "  vegapunk init --layout monorepo",
                "  vegapunk init --layout single",
                "Or exclude directories that are not part of the project:",
                "  vegapunk init --exclude=<directory>",
            ]
        );
        let broken = Case {
            manifest: broken(),
            ..missing
        };
        assert_eq!(
            broken.check("layout").advice,
            ["Fix the manifest first (see the Manifest check); then decide the layout."]
        );
    }

    #[test]
    fn chk_03_advice_with_a_non_canonical_manifest() {
        let case = Case {
            manifest: valid(None, &[], false),
            detection: detection(&["a/Cargo.toml", "b/go.mod"], &[]),
            ..Case::healthy()
        };
        assert_eq!(
            case.check("layout").advice,
            [
                "Add layout = \"monorepo\" or layout = \"single\" under [project] in \
                 .vegapunk/project.toml, or exclude directories under [detection]."
            ]
        );
    }

    #[test]
    fn chk_03_layout_agreement() {
        assert_eq!(
            status_and_message(&Case::healthy().check("layout_agreement")),
            (Status::Ok, "no layout is recorded")
        );
        let disagrees = Case {
            manifest: valid(Some(Layout::Monorepo), &[], true),
            ..Case::healthy()
        };
        let check = disagrees.check("layout_agreement");
        assert_eq!(
            status_and_message(&check),
            (
                Status::Warning,
                "monorepo is recorded, but detection finds single from Cargo.toml"
            )
        );
        assert_eq!(
            check.advice,
            ["If the recorded layout is wrong, run: vegapunk config set layout single"]
        );
        assert_eq!(
            check.evidence,
            [path(".vegapunk/project.toml"), path("Cargo.toml")]
        );
        let agrees = Case {
            manifest: valid(Some(Layout::Single), &[], true),
            ..Case::healthy()
        };
        assert_eq!(
            status_and_message(&agrees.check("layout_agreement")),
            (Status::Ok, "agrees with detection")
        );
        let unsettled = Case {
            manifest: valid(Some(Layout::Single), &[], true),
            detection: detection(&["a/Cargo.toml", "b/go.mod"], &[]),
            ..Case::healthy()
        };
        assert_eq!(
            status_and_message(&unsettled.check("layout_agreement")),
            (Status::Ok, "detection does not settle it")
        );
    }

    #[test]
    fn chk_04_detection() {
        assert_eq!(
            status_and_message(&Case::healthy().check("detection")),
            (Status::Ok, "complete")
        );
        let case = Case {
            detection: detection(&["Cargo.toml"], &[(GapKind::Unreadable, "secret")]),
            gap_lines: vec!["could not read: secret".to_owned()],
            ..Case::healthy()
        };
        let check = case.check("detection");
        assert_eq!(status_and_message(&check), (Status::Warning, "incomplete"));
        assert_eq!(
            check.advice,
            [
                "could not read: secret",
                "A gap at a directory can hide projects and findings. Make an unreadable \
                 directory readable, or exclude a directory that is not part of the project.",
            ]
        );
    }

    #[test]
    fn chk_04_exclusions() {
        assert_eq!(
            status_and_message(&Case::healthy().check("exclusions")),
            (Status::Ok, "none")
        );
        let all = Case {
            manifest: valid(None, &["a", "b"], true),
            met: vec![path("a"), path("b")],
            ..Case::healthy()
        };
        assert_eq!(
            status_and_message(&all.check("exclusions")),
            (Status::Ok, "2 excluded, all with an effect")
        );
        let one = Case {
            manifest: valid(None, &["a"], true),
            met: vec![path("a")],
            ..Case::healthy()
        };
        assert_eq!(
            status_and_message(&one.check("exclusions")),
            (Status::Ok, "1 excluded, with an effect")
        );
        let some = Case {
            manifest: valid(None, &["a", "missing", "x\"y"], true),
            met: vec![path("a")],
            ..Case::healthy()
        };
        let check = some.check("exclusions");
        assert_eq!(
            status_and_message(&check),
            (Status::Warning, "no effect: \"missing\", \"x\\\"y\"")
        );
        assert_eq!(check.evidence, [path("missing"), path("x\"y")]);
        let hidden = Case {
            manifest: valid(None, &["secret/x", "missing"], true),
            detection: detection(&["Cargo.toml"], &[(GapKind::Unreadable, "secret")]),
            ..Case::healthy()
        };
        assert_eq!(
            status_and_message(&hidden.check("exclusions")),
            (
                Status::Unknown,
                "\"secret/x\" may be hidden by a detection gap; no effect: \"missing\""
            )
        );
        assert_eq!(
            hidden.check("exclusions").evidence,
            [path("missing"), path("secret"), path("secret/x")]
        );
    }

    #[test]
    fn chk_05_repository_checks() {
        let checks = Case::healthy().checks();
        let messages: Vec<&str> = checks
            .iter()
            .skip(7)
            .map(|check| check.message.as_str())
            .collect();
        assert_eq!(
            messages,
            [
                "Git, branch main: .git",
                "README: README.md",
                "License: LICENSE",
                "GitHub Actions: .github/workflows/ci.yml",
                "AGENTS.md: AGENTS.md",
            ]
        );
        let empty = Case {
            findings: Vec::new(),
            ..Case::healthy()
        };
        let checks = empty.checks();
        let warnings: Vec<(&str, Status, &str)> = checks
            .iter()
            .skip(7)
            .map(|check| (check.id, check.status, check.message.as_str()))
            .collect();
        assert_eq!(
            warnings,
            [
                (
                    "version_control",
                    Status::Warning,
                    "none found in the project directory"
                ),
                (
                    "readme",
                    Status::Warning,
                    "none found in the project directory, .github, or docs"
                ),
                (
                    "license",
                    Status::Warning,
                    "none found in the project directory"
                ),
                (
                    "ci",
                    Status::Warning,
                    "none found in the project directory, .github/workflows, .circleci, or \
                     .buildkite"
                ),
                (
                    "agent_instructions",
                    Status::Warning,
                    "none found in the project's directories, .claude, .cursor, or .github"
                ),
            ]
        );
        assert!(checks.iter().skip(7).all(|check| !check.advice.is_empty()));
        assert!(
            checks
                .iter()
                .find(|check| check.id == "agent_instructions")
                .is_some_and(|check| check.advice.iter().any(|line| line.contains("AGENTS.md")))
        );
    }

    #[test]
    fn chk_05_unknown_git_head() {
        let case = Case {
            findings: vec![git(GitHead::Unknown)],
            ..Case::healthy()
        };
        let check = case.check("version_control");
        assert_eq!(
            status_and_message(&check),
            (Status::Warning, "Git, head unknown: .git")
        );
        assert!(
            check
                .advice
                .iter()
                .any(|line| line.contains("could not be verified"))
        );
    }

    #[test]
    fn chk_05_several_version_controls() {
        let jujutsu = finding(Category::VersionControl, "Jujutsu", &[".jj"]);
        let both = Case {
            findings: vec![git(GitHead::Detached), jujutsu.clone()],
            ..Case::healthy()
        };
        assert_eq!(
            status_and_message(&both.check("version_control")),
            (Status::Ok, "Git, detached HEAD, Jujutsu: .git, .jj")
        );
        let unknown = Case {
            findings: vec![git(GitHead::Unknown), jujutsu],
            ..Case::healthy()
        };
        let check = unknown.check("version_control");
        assert_eq!(
            status_and_message(&check),
            (Status::Warning, "Git, head unknown, Jujutsu: .git, .jj")
        );
        assert_eq!(check.evidence, [path(".git"), path(".jj")]);
    }

    #[test]
    fn chk_05_evidence_is_shortened_in_the_message_only() {
        let case = Case {
            findings: vec![finding(
                Category::Documents,
                "License",
                &["LICENSE", "LICENSE-APACHE", "LICENSE-MIT", "LICENSE.txt"],
            )],
            ..Case::healthy()
        };
        let check = case.check("license");
        assert_eq!(
            check.message,
            "License: LICENSE, LICENSE-APACHE, LICENSE-MIT (+1 more)"
        );
        assert_eq!(check.evidence.len(), 4);
    }

    #[test]
    fn chk_06_gaps_hide_only_their_places() {
        let statuses = |gaps: &[(GapKind, &str)]| -> Vec<(&'static str, Status)> {
            Case {
                findings: Vec::new(),
                detection: detection(&["Cargo.toml"], gaps),
                ..Case::healthy()
            }
            .checks()
            .into_iter()
            .skip(7)
            .map(|check| (check.id, check.status))
            .collect()
        };
        let all_unknown = [
            ("version_control", Status::Unknown),
            ("readme", Status::Unknown),
            ("license", Status::Unknown),
            ("ci", Status::Unknown),
            ("agent_instructions", Status::Unknown),
        ];
        assert_eq!(statuses(&[(GapKind::EntryLimit, "a")]), all_unknown);
        assert_eq!(statuses(&[(GapKind::Unreadable, ".")]), all_unknown);
        assert_eq!(
            statuses(&[(GapKind::Unreadable, "secret")]),
            [
                ("version_control", Status::Warning),
                ("readme", Status::Warning),
                ("license", Status::Warning),
                ("ci", Status::Warning),
                ("agent_instructions", Status::Unknown),
            ]
        );
        assert_eq!(
            statuses(&[(GapKind::Unreadable, ".github")]),
            [
                ("version_control", Status::Warning),
                ("readme", Status::Unknown),
                ("license", Status::Warning),
                ("ci", Status::Unknown),
                ("agent_instructions", Status::Unknown),
            ]
        );
        // A full `.github/workflows` can hide CI, but no agent instructions.
        assert_eq!(
            statuses(&[(GapKind::EntryLimit, ".github/workflows")]),
            [
                ("version_control", Status::Warning),
                ("readme", Status::Warning),
                ("license", Status::Warning),
                ("ci", Status::Unknown),
                ("agent_instructions", Status::Warning),
            ]
        );
        assert_eq!(
            statuses(&[(GapKind::Unreadable, ".claude")]),
            [
                ("version_control", Status::Warning),
                ("readme", Status::Warning),
                ("license", Status::Warning),
                ("ci", Status::Warning),
                ("agent_instructions", Status::Unknown),
            ]
        );
        for file in [
            (GapKind::Unparsable, "Cargo.toml"),
            (GapKind::TooLarge, "package.json"),
            (GapKind::Unreadable, "Cargo.toml"),
        ] {
            assert!(
                statuses(&[file])
                    .iter()
                    .all(|(_, status)| *status == Status::Warning),
                "{file:?}"
            );
        }
        // A found item stays `ok` whatever the gaps.
        let found = Case {
            detection: detection(&["Cargo.toml"], &[(GapKind::EntryLimit, "a")]),
            ..Case::healthy()
        };
        assert!(
            found
                .checks()
                .iter()
                .skip(7)
                .all(|check| check.status == Status::Ok)
        );
    }

    #[test]
    fn chk_06_an_unreadable_directory_named_like_a_root_file_is_a_directory() {
        let case = |files: Vec<RelPath>| Case {
            findings: Vec::new(),
            detection: detection(&[], &[(GapKind::Unreadable, "Cargo.toml")]),
            files,
            ..Case::healthy()
        };
        assert_eq!(
            case(vec![path("Cargo.toml")])
                .check("agent_instructions")
                .status,
            Status::Warning
        );
        assert_eq!(
            case(Vec::new()).check("agent_instructions").status,
            Status::Unknown
        );
    }

    #[test]
    fn chk_04_an_exclusion_that_cannot_matter_is_never_hidden() {
        let case = Case {
            manifest: valid(None, &[".github/workflows/no-effect"], true),
            detection: detection(
                &["Cargo.toml"],
                &[(GapKind::EntryLimit, ".github/workflows")],
            ),
            effect: |path| !path.has_hidden_component(),
            ..Case::healthy()
        };
        assert_eq!(case.check("exclusions").status, Status::Warning);
    }

    #[test]
    fn chk_03_advice_follows_the_manifest() {
        let non_canonical = Case {
            manifest: valid(Some(Layout::Monorepo), &["missing"], false),
            ..Case::healthy()
        };
        assert_eq!(
            non_canonical.check("layout_agreement").advice,
            [
                "If the recorded layout is wrong, change layout under [project] in \
                 .vegapunk/project.toml to \"single\"."
            ]
        );
        assert_eq!(
            non_canonical
                .check("exclusions")
                .advice
                .get(1)
                .map(String::as_str),
            Some("Remove them from exclude under [detection] in .vegapunk/project.toml.")
        );
        let canonical = Case {
            manifest: valid(None, &["missing"], true),
            ..Case::healthy()
        };
        assert_eq!(
            canonical
                .check("exclusions")
                .advice
                .get(1)
                .map(String::as_str),
            Some("Remove one with: vegapunk config remove exclude -- <directory>")
        );
        let blocked = Case {
            temporary: Temporary::Present,
            detection: detection(&["a/Cargo.toml", "b/go.mod"], &[]),
            ..Case::healthy()
        };
        assert_eq!(
            blocked.check("layout").advice.first().map(String::as_str),
            Some(
                "First remove .vegapunk/project.toml.tmp, if no vegapunk command is running (see \
                 the Temporary file check)."
            )
        );
    }

    #[test]
    fn chk_01_missing_manifest_advice() {
        let case = Case {
            manifest: ManifestState::Missing {
                message: String::new(),
                advice: vec!["Run vegapunk init to create one.".to_owned()],
            },
            detection: detection(&["a/Cargo.toml", "b/go.mod"], &[]),
            default_name_valid: false,
            ..Case::healthy()
        };
        assert_eq!(
            case.check("manifest").advice,
            [
                "Run vegapunk init to create one.",
                "The directory's name cannot be the project name: give one with --name=<name>.",
                "The layout is undecided: give it to vegapunk init too (see the Layout check).",
            ]
        );
    }

    #[test]
    fn chk_04_detection_advice_by_gap_kind() {
        let case = Case {
            detection: detection(&["Cargo.toml"], &[(GapKind::Unparsable, "Cargo.toml")]),
            gap_lines: vec!["could not parse: Cargo.toml".to_owned()],
            ..Case::healthy()
        };
        assert_eq!(
            case.check("detection").advice,
            [
                "could not parse: Cargo.toml",
                "A root file that is too large, unreadable, or not valid can hide a workspace \
                 declaration: fix the file. Excluding applies to directories only.",
            ]
        );
        let both = Case {
            detection: detection(
                &["Cargo.toml"],
                &[
                    (GapKind::Unreadable, "z"),
                    (GapKind::Unparsable, "Cargo.toml"),
                ],
            ),
            ..Case::healthy()
        };
        let check = both.check("detection");
        assert_eq!(check.advice.len(), 2);
        assert_eq!(check.evidence, [path("Cargo.toml"), path("z")]);
    }

    #[test]
    fn chk_05_advice_names_excluded_places() {
        let case = Case {
            manifest: valid(None, &[".github"], true),
            findings: Vec::new(),
            ..Case::healthy()
        };
        let check = case.check("ci");
        assert_eq!(
            check.advice.last().map(String::as_str),
            Some(
                "Detection does not look in excluded directories: \".github\". Put the file where \
                 it looks, or stop excluding the directory."
            )
        );
        assert!(
            !case
                .check("license")
                .advice
                .iter()
                .any(|line| line.contains("excluded"))
        );
    }

    #[test]
    fn chk_02_evidence() {
        let case = Case {
            temporary: Temporary::Present,
            ..Case::healthy()
        };
        assert_eq!(
            case.check("temporary").evidence,
            [path(".vegapunk/project.toml.tmp")]
        );
        assert_eq!(
            Case::healthy().check("manifest").evidence,
            [path(".vegapunk/project.toml")]
        );
    }

    #[test]
    fn chk_04_effective_exclusions_are_evidence() {
        let case = Case {
            manifest: valid(None, &["src"], true),
            met: vec![path("src")],
            ..Case::healthy()
        };
        assert_eq!(case.check("exclusions").evidence, [path("src")]);
        let recorded = Case {
            manifest: valid(Some(Layout::Single), &[], true),
            ..Case::healthy()
        };
        assert_eq!(
            recorded.check("layout").evidence,
            [path(".vegapunk/project.toml")]
        );
    }

    #[test]
    fn chk_06_an_excluded_place_is_not_hidden() {
        let case = Case {
            manifest: valid(None, &[".github/workflows"], true),
            findings: Vec::new(),
            detection: detection(&["Cargo.toml"], &[(GapKind::Unreadable, ".github")]),
            ..Case::healthy()
        };
        // `.github/workflows` is excluded, so `.github` hides no CI file.
        assert_eq!(case.check("ci").status, Status::Warning);
        let unknown = Case {
            findings: Vec::new(),
            detection: detection(&["Cargo.toml"], &[(GapKind::Unreadable, "secret")]),
            ..Case::healthy()
        };
        assert_eq!(
            unknown.check("agent_instructions").evidence,
            [path("secret")]
        );
    }

    #[test]
    fn chk_05_exclusion_notices_follow_the_rules() {
        let case = Case {
            manifest: valid(None, &[".jj", "src"], true),
            findings: Vec::new(),
            ..Case::healthy()
        };
        let notice = |id: &str| -> String {
            case.check(id)
                .advice
                .iter()
                .find(|line| line.starts_with("Detection does not look"))
                .cloned()
                .unwrap_or_default()
        };
        assert!(
            notice("version_control").contains("\".jj\""),
            "{}",
            notice("version_control")
        );
        assert!(!notice("version_control").contains("src"));
        assert!(notice("agent_instructions").contains("\"src\""));
        assert!(!notice("agent_instructions").contains(".jj"));
        assert_eq!(notice("license"), "");
    }

    #[test]
    fn chk_03_temporary_file_comes_first_in_every_config_advice() {
        let case = Case {
            manifest: valid(Some(Layout::Monorepo), &["missing"], true),
            temporary: Temporary::Present,
            ..Case::healthy()
        };
        for id in ["layout_agreement", "exclusions"] {
            assert!(
                case.check(id)
                    .advice
                    .iter()
                    .any(|line| line.starts_with("First remove .vegapunk/project.toml.tmp")),
                "{id}"
            );
        }
    }

    #[test]
    fn chk_05_advice_says_when_absence_is_expected() {
        let case = Case {
            findings: Vec::new(),
            ..Case::healthy()
        };
        for (id, expected) in [
            ("readme", "unless it is documented elsewhere"),
            ("license", "unless the license is stated elsewhere"),
            ("ci", "unless CI is configured outside the repository"),
            ("agent_instructions", "unless no coding agent works on it"),
            (
                "version_control",
                "If it is inside a larger repository, this is expected",
            ),
        ] {
            assert!(
                case.check(id)
                    .advice
                    .iter()
                    .any(|line| line.contains(expected)),
                "{id}"
            );
        }
    }

    #[test]
    fn rpt_01_three_paths_in_all() {
        let case = Case {
            findings: vec![
                finding(
                    Category::AgentInstructions,
                    "AGENTS.md",
                    &["AGENTS.md", "a/AGENTS.md"],
                ),
                finding(
                    Category::AgentInstructions,
                    "Claude Code",
                    &["CLAUDE.md", "b/CLAUDE.md"],
                ),
            ],
            detection: detection(
                &["Cargo.toml", "go.mod", "package.json", "pyproject.toml"],
                &[],
            ),
            ..Case::healthy()
        };
        assert_eq!(
            case.check("agent_instructions").message,
            "AGENTS.md, Claude Code: AGENTS.md, CLAUDE.md, a/AGENTS.md (+1 more)"
        );
        assert_eq!(case.check("agent_instructions").evidence.len(), 4);
        assert_eq!(
            case.check("layout").message,
            "single, detected from Cargo.toml, go.mod, package.json (+1 more)"
        );
    }
}
