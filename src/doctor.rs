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
#[derive(Debug)]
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
}

/// Where a repository check looks (005-CHK-06).
#[derive(Debug, Clone, Copy)]
enum Places {
    /// These directories only.
    In(&'static [&'static str]),
    /// Anywhere the walk goes.
    Anywhere,
}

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
            Places::In(&[".", ".github", "docs"]),
            "none found in the project directory, .github, or docs",
            "Add a README that says what the project is and how to use it.",
        ),
        presence(
            input,
            ("license", "License"),
            |finding| finding.category == Category::Documents && finding.name == "License",
            Places::In(&["."]),
            "none found in the project directory",
            "Add a license file, such as LICENSE, unless the license is stated elsewhere.",
        ),
        presence(
            input,
            ("ci", "CI"),
            |finding| finding.category == Category::Ci,
            Places::In(&[".", ".github/workflows", ".circleci", ".buildkite"]),
            "none found in the project directory, .github/workflows, .circleci, or .buildkite",
            "Add CI configuration, such as .github/workflows/ci.yml, unless CI is configured \
             outside the repository.",
        ),
        presence(
            input,
            ("agent_instructions", "Agent instructions"),
            |finding| finding.category == Category::AgentInstructions,
            Places::Anywhere,
            "none found",
            "Add an AGENTS.md that tells coding agents how to build, test, and change the \
             project. The Vegapunk Agent Skill, skills/vegapunk/SKILL.md in the Vegapunk \
             repository, teaches them to use Vegapunk.",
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
        ManifestState::Valid { .. } => {
            check(ID, Status::Ok, format!("valid, schema {SCHEMA}"), &[])
        }
        ManifestState::Missing { message, advice }
        | ManifestState::Interrupted { message, advice } => Check {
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

fn temporary(input: &Input<'_>) -> Check {
    const ID: (&str, &str) = ("temporary", "Temporary file");
    match input.temporary {
        Temporary::Absent => check(ID, Status::Ok, "nothing at .vegapunk/project.toml.tmp", &[]),
        Temporary::Present => check(
            ID,
            Status::Problem,
            "something is at .vegapunk/project.toml.tmp, so vegapunk config refuses to change \
             the manifest",
            &["If an earlier vegapunk command was interrupted and none is running, remove it."],
        ),
        Temporary::Unchecked(reason) => check(
            ID,
            Status::Unknown,
            format!("could not check .vegapunk/project.toml.tmp: {reason}"),
            &[],
        ),
    }
}

/// The layout detection settled, with its evidence.
fn detected(detection: &Detection) -> Option<Layout> {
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
        return check(
            ID,
            Status::Ok,
            format!("{}, recorded in {PATH}", layout.as_str()),
            &[],
        );
    }
    let evidence = &input.detection.evidence;
    match (detected(input.detection), input.detection.layout) {
        (Some(layout), _) => Check {
            evidence: evidence.clone(),
            ..check(
                ID,
                Status::Ok,
                format!("{}, detected from {}", layout.as_str(), list(evidence)),
                &[],
            )
        },
        (None, Detected::Ambiguous(reason)) => {
            let message = format!("undecided: {}", reason.describe());
            let advice: &[&str] = match input.manifest {
                ManifestState::Valid {
                    canonical: true, ..
                } => &[
                    "To decide, run one of:",
                    "  vegapunk config set layout monorepo",
                    "  vegapunk config set layout single",
                    "Or exclude directories that are not part of the project:",
                    "  vegapunk config add exclude <directory>",
                ],
                ManifestState::Valid { .. } => &[
                    "Add layout = \"monorepo\" or layout = \"single\" under [project] in \
                     .vegapunk/project.toml, or exclude directories under [detection].",
                ],
                ManifestState::Missing { .. } => &[
                    "To decide, run one of:",
                    "  vegapunk init --layout monorepo",
                    "  vegapunk init --layout single",
                    "Or exclude directories that are not part of the project:",
                    "  vegapunk init --exclude <directory>",
                ],
                ManifestState::Interrupted { .. } | ManifestState::Broken { .. } => {
                    &["Fix the manifest first (see the Manifest check); then decide the layout."]
                }
            };
            check(ID, Status::Problem, message, advice)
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
    let Some((manifest, _)) = input.manifest.valid() else {
        return check(ID, Status::Unknown, NO_VALID_MANIFEST, &[]);
    };
    let Some(recorded) = manifest.layout else {
        return check(ID, Status::Ok, "no layout is recorded", &[]);
    };
    match detected(input.detection) {
        None => check(ID, Status::Ok, "detection does not settle it", &[]),
        Some(found) if found == recorded => check(ID, Status::Ok, "agrees with detection", &[]),
        Some(found) => {
            let evidence = input.detection.evidence.clone();
            let message = format!(
                "{} is recorded, but detection finds {} from {}",
                recorded.as_str(),
                found.as_str(),
                list(&evidence)
            );
            let advice = format!(
                "If the recorded layout is wrong, run: vegapunk config set layout {}",
                found.as_str()
            );
            Check {
                evidence,
                ..check(ID, Status::Warning, message, &[advice.as_str()])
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
    advice.push(
        "A gap can hide projects and findings. Make the directory readable, or exclude it if \
         it is not part of the project."
            .to_owned(),
    );
    Check {
        advice,
        evidence: input
            .detection
            .gaps
            .iter()
            .map(|gap| gap.path.clone())
            .collect(),
        ..check(ID, Status::Warning, "incomplete", &[])
    }
}

fn exclusions(input: &Input<'_>) -> Check {
    const ID: (&str, &str) = ("exclusions", "Excluded directories");
    let Some((manifest, _)) = input.manifest.valid() else {
        return check(ID, Status::Unknown, NO_VALID_MANIFEST, &[]);
    };
    if manifest.exclude.is_empty() {
        return check(ID, Status::Ok, "none", &[]);
    }
    let without: Vec<&String> = manifest
        .exclude
        .iter()
        .filter(|path| {
            !input
                .met_exclusions
                .iter()
                .any(|met| met.as_bytes() == path.as_bytes())
        })
        .collect();
    if without.is_empty() {
        let message = match manifest.exclude.len() {
            1 => "1 excluded, with an effect".to_owned(),
            count => format!("{count} excluded, all with an effect"),
        };
        return check(ID, Status::Ok, message, &[]);
    }
    let evidence: Vec<RelPath> = without
        .iter()
        .map(|path| RelPath::from_bytes(path.as_bytes().to_vec()))
        .collect();
    let hidden: Vec<&RelPath> = evidence
        .iter()
        .filter(|path| input.detection.gaps.iter().any(|gap| hides(gap, path)))
        .collect();
    if !hidden.is_empty() {
        let paths: Vec<String> = hidden.iter().map(|path| quote(&path.display())).collect();
        return Check {
            evidence: hidden.into_iter().cloned().collect(),
            ..check(
                ID,
                Status::Unknown,
                format!("{} may be hidden by a detection gap", paths.join(", ")),
                &[],
            )
        };
    }
    let paths: Vec<String> = without.iter().map(|path| quote(path)).collect();
    Check {
        evidence,
        ..check(
            ID,
            Status::Warning,
            format!("no effect: {}", paths.join(", ")),
            &[
                "Detection never meets these where excluding them would change anything: they \
               do not exist, are not directories, or are inside a directory it skips or \
               excludes. Remove one with: vegapunk config remove exclude <directory>",
            ],
        )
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
            Places::In(&["."]),
            "none found in the project directory",
            "Put the project under version control, such as Git. If it is inside a larger \
             repository, this is expected: Vegapunk does not look above the project directory.",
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
    advice: &str,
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
/// gap could hide it (005-CHK-06).
fn absent(
    input: &Input<'_>,
    id: (&'static str, &'static str),
    places: Places,
    looked: &str,
    advice: &str,
) -> Check {
    let hidden = input.detection.gaps.iter().any(|gap| match places {
        Places::Anywhere => hides_anything(gap),
        Places::In(directories) => directories
            .iter()
            .any(|place| hides(gap, &RelPath::from_bytes(place.as_bytes().to_vec()))),
    });
    if hidden {
        check(
            id,
            Status::Unknown,
            format!("{looked}, but a detection gap could hide one"),
            &[],
        )
    } else {
        check(id, Status::Warning, looked, &[advice])
    }
}

/// Whether a gap names a file, which hides no directory (005-CHK-06).
fn at_a_file(gap: &Gap) -> bool {
    match gap.kind {
        GapKind::TooLarge | GapKind::Unparsable => true,
        GapKind::Unreadable => {
            gap.path.as_bytes() == b"Cargo.toml" || gap.path.as_bytes() == b"package.json"
        }
        GapKind::EntryLimit => false,
    }
}

/// Whether the walk stopped at this gap, leaving later directories unvisited.
fn stopped_the_walk(gap: &Gap) -> bool {
    gap.kind == GapKind::EntryLimit && !gap.path.has_hidden_component()
}

/// Whether a gap could hide something anywhere.
fn hides_anything(gap: &Gap) -> bool {
    !at_a_file(gap)
}

/// Whether a gap could hide what is at `place`, or below it.
fn hides(gap: &Gap, place: &RelPath) -> bool {
    if stopped_the_walk(gap) {
        return true;
    }
    if at_a_file(gap) {
        return false;
    }
    let directory = gap.path.as_bytes();
    let place = place.as_bytes();
    gap.path.is_root()
        || place == directory
        || place
            .strip_prefix(directory)
            .is_some_and(|rest| rest.first() == Some(&b'/'))
}

/// Findings as `<name> (<evidence>)`, separated by `, `.
fn describe(found: &[&Finding]) -> String {
    found
        .iter()
        .map(|finding| format!("{} ({})", name(finding), shortened(&finding.evidence)))
        .collect::<Vec<_>>()
        .join(", ")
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
    let mut evidence: Vec<RelPath> = found
        .iter()
        .flat_map(|finding| finding.evidence.iter().cloned())
        .collect();
    evidence.sort();
    evidence.dedup();
    evidence
}

/// Up to three paths, then a count, as in the project report.
fn shortened(paths: &[RelPath]) -> String {
    let shown: Vec<String> = paths
        .iter()
        .take(SHOWN_EVIDENCE)
        .map(RelPath::display)
        .collect();
    let rest = paths.len().saturating_sub(SHOWN_EVIDENCE);
    if rest == 0 {
        shown.join(", ")
    } else {
        format!("{} (+{rest} more)", shown.join(", "))
    }
}

fn list(paths: &[RelPath]) -> String {
    paths
        .iter()
        .map(RelPath::display)
        .collect::<Vec<_>>()
        .join(", ")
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
                "  vegapunk config add exclude <directory>",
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
                "  vegapunk init --exclude <directory>",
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
        assert_eq!(check.evidence, [path("Cargo.toml")]);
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
                "A gap can hide projects and findings. Make the directory readable, or exclude \
                 it if it is not part of the project.",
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
                "\"secret/x\" may be hidden by a detection gap"
            )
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
                "Git, branch main (.git)",
                "README (README.md)",
                "License (LICENSE)",
                "GitHub Actions (.github/workflows/ci.yml)",
                "AGENTS.md (AGENTS.md)",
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
                ("agent_instructions", Status::Warning, "none found"),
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
            (Status::Warning, "Git, head unknown (.git)")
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
            (Status::Ok, "Git, detached HEAD (.git), Jujutsu (.jj)")
        );
        let unknown = Case {
            findings: vec![git(GitHead::Unknown), jujutsu],
            ..Case::healthy()
        };
        let check = unknown.check("version_control");
        assert_eq!(
            status_and_message(&check),
            (Status::Warning, "Git, head unknown (.git), Jujutsu (.jj)")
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
            "License (LICENSE, LICENSE-APACHE, LICENSE-MIT (+1 more))"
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
        assert_eq!(
            statuses(&[(GapKind::EntryLimit, ".github/workflows")]),
            [
                ("version_control", Status::Warning),
                ("readme", Status::Warning),
                ("license", Status::Warning),
                ("ci", Status::Unknown),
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
}
