//! The project report, as text for people and JSON for tools (Spec 001,
//! plan D-11), and the message for an undecided layout (001-INI-03).

use std::io::{self, Write};

use serde::Serialize;

use crate::detect::{
    Component, Detected, Detection, GapKind, Reason, RelPath, excludable, is_pattern_marker,
    suggested,
};
use crate::discover::{Category, Finding, GIT, GitHead};
use crate::doctor::{Check, Status as DoctorStatus};
use crate::error::Error;
use crate::files::LIMITS;
use crate::manifest::{Layout, PATH, SCHEMA};
use crate::text::{escape, quoted};

/// The version of the JSON report (001-PRJ-03, ADR-004).
const JSON_VERSION: u32 = 0;

/// Where a decided layout comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    /// The manifest: someone decided it.
    Manifest,
    /// Detection settled it.
    Detection,
}

/// The layout as the report shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LayoutView {
    /// A layout, decided or detected.
    Decided {
        /// The layout.
        layout: Layout,
        /// Where it comes from.
        source: Source,
        /// The files that prove a detected layout; empty for a decision.
        evidence: Vec<RelPath>,
    },
    /// No project markers yet: nothing to decide.
    NoProjects,
    /// Detection cannot decide, and nobody has.
    Ambiguous(Reason),
}

/// The layout to show: a decision wins over detection (001-INI-03).
#[must_use]
pub fn layout_view(decision: Option<Layout>, detection: &Detection) -> LayoutView {
    let detected = |layout| LayoutView::Decided {
        layout,
        source: Source::Detection,
        evidence: detection.evidence.clone(),
    };
    match (decision, detection.layout) {
        (Some(layout), _) => LayoutView::Decided {
            layout,
            source: Source::Manifest,
            evidence: Vec::new(),
        },
        (None, Detected::Monorepo) => detected(Layout::Monorepo),
        (None, Detected::Single) => detected(Layout::Single),
        (None, Detected::NoProjects) => LayoutView::NoProjects,
        (None, Detected::Ambiguous(reason)) => LayoutView::Ambiguous(reason),
    }
}

/// Everything a report shows.
#[derive(Debug)]
pub struct Report<'a> {
    /// The project name from the manifest.
    pub name: &'a str,
    /// The layout to show.
    pub layout: LayoutView,
    /// What detection found.
    pub detection: &'a Detection,
    /// The excluded directories, sorted (002-PRJ-01).
    pub exclude: &'a [String],
    /// The repository's findings, sorted (003-DIS-01).
    pub findings: &'a [Finding],
}

/// The text report (001-PRJ-02).
#[must_use]
pub fn text(report: &Report<'_>) -> String {
    let mut text = format!(
        "Project:   {}\nManifest:  {PATH} (schema {SCHEMA})\nLayout:    ",
        escape(report.name)
    );
    match &report.layout {
        LayoutView::Decided {
            layout,
            source: Source::Manifest,
            ..
        } => text.push_str(&format!("{}, recorded in {PATH}\n", layout.as_str())),
        LayoutView::Decided {
            layout, evidence, ..
        } => text.push_str(&format!(
            "{}, detected from {}\n",
            layout.as_str(),
            list(evidence)
        )),
        LayoutView::NoProjects => {
            text.push_str("undecided: no projects found yet, nothing to decide\n");
        }
        LayoutView::Ambiguous(reason) => text.push_str(&format!(
            "undecided: {}\n\
             \x20          To decide, run one of:\n\
             \x20            vegapunk config set layout monorepo\n\
             \x20            vegapunk config set layout single\n\
             \x20          Or exclude directories that are not part of the project:\n\
             \x20            vegapunk config add exclude <directory>\n",
            explain(*reason)
        )),
    }
    if !report.exclude.is_empty() {
        let paths: Vec<String> = report.exclude.iter().map(|path| quoted(path)).collect();
        text.push_str(&format!("Excluded:  {}\n", paths.join(", ")));
    }
    if report.detection.components.is_empty() {
        text.push_str("\nComponents: none detected\n");
    } else {
        text.push_str("\nComponents:\n");
        text.push_str(&rows(&report.detection.components, None));
    }
    text.push('\n');
    text.push_str(&repository(report.findings, report.detection.complete()));
    if report.detection.complete() {
        text.push_str("\nDetection: complete\n");
    } else {
        text.push_str("\nDetection: incomplete\n");
        text.push_str(&gaps(report.detection));
    }
    text
}

/// Why detection cannot decide, as a phrase.
const fn explain(reason: Reason) -> &'static str {
    reason.describe()
}

/// A path for people to read: lossy UTF-8 with control characters escaped.
fn show(path: &RelPath) -> String {
    escape(&path.display())
}

fn list(paths: &[RelPath]) -> String {
    paths.iter().map(show).collect::<Vec<_>>().join(", ")
}

/// One row per technology, with the component's path on its first row.
/// Columns are aligned by character count. With `numbers`, each component
/// whose path is in it gets its position, from 1, in a column before the
/// path (004-INT-04).
fn rows(components: &[Component], numbers: Option<&[&str]>) -> String {
    let paths: Vec<String> = components
        .iter()
        .map(|component| show(&component.path))
        .collect();
    let path_width = paths
        .iter()
        .map(|path| path.chars().count())
        .max()
        .unwrap_or(0)
        + 3;
    let name_width = components
        .iter()
        .flat_map(|component| &component.technologies)
        .map(|technology| technology.name.chars().count())
        .max()
        .unwrap_or(0)
        + 3;
    let number_width = numbers.map_or(0, |numbers| numbers.len().to_string().len());
    let mut text = String::new();
    for (component, path) in components.iter().zip(&paths) {
        let number = numbers.and_then(|numbers| {
            numbers
                .iter()
                .position(|candidate| candidate.as_bytes() == component.path.as_bytes())
                .map(|index| (index + 1).to_string())
        });
        for (index, technology) in component.technologies.iter().enumerate() {
            let first = if index == 0 { path.as_str() } else { "" };
            if numbers.is_some() {
                let shown = if index == 0 { number.as_deref() } else { None };
                text.push_str(&format!("  {:>number_width$}", shown.unwrap_or_default()));
            }
            // Name markers are few, so all are shown; pattern markers such as
            // `*.tf` can be many, so the first is shown with a count.
            let shortened = technology
                .evidence
                .iter()
                .any(|path| is_pattern_marker(path.file_name()));
            let evidence = match technology.evidence.as_slice() {
                [first, rest @ ..] if shortened && !rest.is_empty() => {
                    format!("{} (+{} more)", show(first), rest.len())
                }
                all => list(all),
            };
            text.push_str(&format!(
                "  {first:<path_width$}{:<name_width$}{evidence}\n",
                technology.name
            ));
        }
    }
    text
}

/// The width of the repository section's first column: the longest label,
/// `Agent instructions`, and three spaces (plan D-06).
const LABEL_WIDTH: usize = 21;

/// How many evidence paths a row shows before it counts the rest.
const SHOWN_EVIDENCE: usize = 3;

/// A finding's name for people: Git's says its head (003-REP-01).
fn finding_name(finding: &Finding) -> String {
    match &finding.head {
        Some(GitHead::Branch(branch)) => format!("{GIT}, branch {}", escape(branch)),
        Some(GitHead::Detached) => format!("{GIT}, detached HEAD"),
        Some(GitHead::Unknown) => format!("{GIT}, head unknown"),
        Some(GitHead::File) => format!("{GIT}, .git is a file"),
        None => finding.name.to_owned(),
    }
}

/// The repository section of the text report (003-REP-01, plan D-06).
fn repository(findings: &[Finding], complete: bool) -> String {
    let incomplete = if complete {
        ""
    } else {
        " (detection is incomplete)"
    };
    if findings.is_empty() {
        return format!("Repository: nothing found{incomplete}\n");
    }
    let names: Vec<String> = findings.iter().map(finding_name).collect();
    let name_width = names
        .iter()
        .map(|name| name.chars().count())
        .max()
        .unwrap_or(0)
        + 3;
    let mut text = String::from("Repository:\n");
    let mut previous = None;
    for (finding, name) in findings.iter().zip(&names) {
        let label = if previous == Some(finding.category) {
            ""
        } else {
            finding.category.label()
        };
        previous = Some(finding.category);
        let evidence = match finding.evidence.split_at_checked(SHOWN_EVIDENCE) {
            Some((shown, rest)) if !rest.is_empty() => {
                format!("{} (+{} more)", list(shown), rest.len())
            }
            _ => list(&finding.evidence),
        };
        text.push_str(&format!(
            "  {label:<LABEL_WIDTH$}{name:<name_width$}{evidence}\n"
        ));
    }
    let missing: Vec<&str> = Category::ALL
        .iter()
        .filter(|category| {
            !findings
                .iter()
                .any(|finding| finding.category == **category)
        })
        .map(|category| category.lowercase())
        .collect();
    if !missing.is_empty() {
        text.push_str(&format!(
            "  {:<LABEL_WIDTH$}{}{incomplete}\n",
            "Not found:",
            missing.join(", ")
        ));
    }
    text
}

fn gaps(detection: &Detection) -> String {
    gap_lines(detection)
        .iter()
        .map(|line| format!("  {}\n", escape(line)))
        .collect()
}

/// Each gap as the reports word it, unescaped, such as
/// `could not read: secret` (001-PRJ-02, 005-CHK-04).
#[must_use]
pub fn gap_lines(detection: &Detection) -> Vec<String> {
    detection
        .gaps
        .iter()
        .map(|gap| {
            let what = match gap.kind {
                // A listed hidden directory has a limit of its own (003-DIS-05).
                GapKind::EntryLimit if gap.path.has_hidden_component() => {
                    format!("stopped at {} entries in", thousands(LIMITS.hidden_entries))
                }
                GapKind::EntryLimit => {
                    format!("stopped at {} entries in", thousands(LIMITS.entries))
                }
                GapKind::Unreadable => "could not read".to_owned(),
                GapKind::TooLarge => "too large to read".to_owned(),
                GapKind::Unparsable => "could not parse".to_owned(),
            };
            format!("{what}: {}", gap.path.display())
        })
        .collect()
}

/// 100000 as "100,000".
pub(crate) fn thousands(number: usize) -> String {
    let digits = number.to_string();
    let mut grouped = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    grouped
}

/// The JSON report (001-PRJ-03): one object, pretty-printed, with a final newline.
#[must_use]
pub fn json(report: &Report<'_>) -> String {
    let (value, source, evidence, undecided) = match &report.layout {
        LayoutView::Decided {
            layout,
            source,
            evidence,
        } => (
            Some(layout.as_str()),
            Some(match source {
                Source::Manifest => "manifest",
                Source::Detection => "detection",
            }),
            evidence.iter().map(RelPath::display).collect(),
            None,
        ),
        LayoutView::NoProjects => (None, None, Vec::new(), Some("no_projects")),
        LayoutView::Ambiguous(reason) => (None, None, Vec::new(), Some(reason.as_str())),
    };
    let document = JsonReport {
        version: JSON_VERSION,
        project: JsonProject {
            name: report.name,
            manifest: PATH,
            schema: SCHEMA,
        },
        layout: JsonLayout {
            value,
            source,
            evidence,
            undecided,
        },
        components: report
            .detection
            .components
            .iter()
            .map(|component| JsonComponent {
                path: component.path.display(),
                technologies: component
                    .technologies
                    .iter()
                    .map(|technology| JsonTechnology {
                        name: technology.name,
                        evidence: technology.evidence.iter().map(RelPath::display).collect(),
                    })
                    .collect(),
            })
            .collect(),
        repository: json_repository(report.findings),
        detection: JsonDetection {
            excluded: report.exclude,
            complete: report.detection.complete(),
            gaps: report
                .detection
                .gaps
                .iter()
                .map(|gap| JsonGap {
                    kind: gap.kind.as_str(),
                    path: gap.path.display(),
                })
                .collect(),
        },
    };
    // Serializing these types cannot fail: every key is a string and every
    // value a string, number, boolean, or null.
    serde_json::to_string_pretty(&document).map_or_else(
        |_| String::new(),
        |json| escape_raw_characters(&json) + "\n",
    )
}

/// Writes DEL, the C1 control characters, and every bidirectional
/// formatting character as JSON `\uXXXX` escapes, so that the raw report
/// cannot inject terminal sequences or reorder what a terminal shows
/// (003-REP-03). `serde_json` escapes the other control characters inside
/// strings, so a newline left in the output is the indentation's. The value
/// a parser reads is the same: these characters can only appear inside a
/// string, and all of them are in the Basic Multilingual Plane.
fn escape_raw_characters(json: &str) -> String {
    let mut escaped = String::with_capacity(json.len());
    for character in json.chars() {
        if crate::text::needs_escape(character) && character != '\n' {
            escaped.push_str(&format!("\\u{:04x}", u32::from(character)));
        } else {
            escaped.push(character);
        }
    }
    escaped
}

// The JSON report's shape. Field order is key order (001-PRJ-03).

#[derive(Serialize)]
struct JsonReport<'a> {
    version: u32,
    project: JsonProject<'a>,
    layout: JsonLayout,
    components: Vec<JsonComponent>,
    repository: JsonRepository,
    detection: JsonDetection<'a>,
}

/// The repository's findings, one array per category, in report order
/// (003-REP-02).
#[derive(Serialize)]
struct JsonRepository {
    version_control: Vec<JsonVersionControl>,
    ci: Vec<JsonFinding>,
    test_configuration: Vec<JsonFinding>,
    code_quality: Vec<JsonFinding>,
    agent_instructions: Vec<JsonFinding>,
    documents: Vec<JsonFinding>,
}

#[derive(Serialize)]
struct JsonFinding {
    name: &'static str,
    evidence: Vec<String>,
}

#[derive(Serialize)]
struct JsonVersionControl {
    name: &'static str,
    evidence: Vec<String>,
    head: Option<JsonHead>,
}

#[derive(Serialize)]
struct JsonHead {
    state: &'static str,
    branch: Option<String>,
}

fn json_repository(findings: &[Finding]) -> JsonRepository {
    let evidence = |finding: &Finding| finding.evidence.iter().map(RelPath::display).collect();
    let of = |category: Category| -> Vec<JsonFinding> {
        findings
            .iter()
            .filter(|finding| finding.category == category)
            .map(|finding| JsonFinding {
                name: finding.name,
                evidence: evidence(finding),
            })
            .collect()
    };
    JsonRepository {
        version_control: findings
            .iter()
            .filter(|finding| finding.category == Category::VersionControl)
            .map(|finding| JsonVersionControl {
                name: finding.name,
                evidence: evidence(finding),
                head: finding.head.as_ref().map(|head| match head {
                    GitHead::Branch(branch) => JsonHead {
                        state: "branch",
                        branch: Some(branch.clone()),
                    },
                    GitHead::Detached => JsonHead {
                        state: "detached",
                        branch: None,
                    },
                    GitHead::Unknown => JsonHead {
                        state: "unknown",
                        branch: None,
                    },
                    GitHead::File => JsonHead {
                        state: "file",
                        branch: None,
                    },
                }),
            })
            .collect(),
        ci: of(Category::Ci),
        test_configuration: of(Category::TestConfiguration),
        code_quality: of(Category::CodeQuality),
        agent_instructions: of(Category::AgentInstructions),
        documents: of(Category::Documents),
    }
}

#[derive(Serialize)]
struct JsonProject<'a> {
    name: &'a str,
    manifest: &'static str,
    schema: i64,
}

#[derive(Serialize)]
struct JsonLayout {
    value: Option<&'static str>,
    source: Option<&'static str>,
    evidence: Vec<String>,
    undecided: Option<&'static str>,
}

#[derive(Serialize)]
struct JsonComponent {
    path: String,
    technologies: Vec<JsonTechnology>,
}

#[derive(Serialize)]
struct JsonTechnology {
    name: &'static str,
    evidence: Vec<String>,
}

#[derive(Serialize)]
struct JsonDetection<'a> {
    excluded: &'a [String],
    complete: bool,
    gaps: Vec<JsonGap>,
}

#[derive(Serialize)]
struct JsonGap {
    kind: &'static str,
    path: String,
}

/// Why detection cannot decide the layout, with the components; with
/// `numbered`, each excludable directory has a number (004-INT-04).
#[must_use]
pub fn explanation(detection: &Detection, numbered: bool) -> String {
    let mut text = String::new();
    match detection.layout {
        Detected::Ambiguous(Reason::Incomplete) => {
            text.push_str(
                "Detection is incomplete, so a project or a workspace file could be missing:\n",
            );
            text.push_str(&gaps(detection));
            if !detection.components.is_empty() {
                text.push_str("Found so far:\n");
            }
        }
        Detected::Ambiguous(Reason::DeclaredWithoutProjects) => text.push_str(&format!(
            "A workspace file is present ({}), but projects were found in fewer than two directories:\n",
            list(&detection.declarations)
        )),
        _ => text.push_str(
            "Projects were found in more than one directory, and no workspace file declares them:\n",
        ),
    }
    let numbers = numbered.then(|| excludable(&detection.components));
    text.push_str(&rows(&detection.components, numbers.as_deref()));
    text
}

/// The message for an undecided layout (001-INI-03): what was found, the
/// commands that answer it, the suggested exclusions (004-SUG-02), and the
/// interview. The commands repeat `--name`, the excluded directories, and
/// `--json` when given.
#[must_use]
pub fn undecided(
    detection: &Detection,
    name: Option<&str>,
    exclude: &[String],
    json: bool,
) -> String {
    let mut text =
        String::from("error: cannot tell whether this directory is one project or a monorepo\n");
    text.push_str(&explanation(detection, false));
    let mut options = String::new();
    if let Some(name) = name {
        options.push_str(&format!(" --name={}", shell(name)));
    }
    for path in exclude {
        options.push_str(&format!(" --exclude={}", shell(path)));
    }
    if json {
        options.push_str(" --json");
    }
    text.push_str(&format!(
        "Answer with one of:\n  vegapunk init --layout monorepo{options}\n  \
         vegapunk init --layout single{options}\n\
         Or exclude directories that are not part of the project, such as test fixtures:\n  \
         vegapunk init --exclude <directory>{options}\n"
    ));
    let suggested = suggested(&detection.components);
    if !suggested.is_empty() {
        text.push_str(&format!(
            "By their names, these may be examples or test fixtures: {}\n",
            suggested
                .iter()
                .map(|path| escape(path))
                .collect::<Vec<_>>()
                .join(", ")
        ));
    }
    text.push_str(&format!(
        "Or answer one question at a time:\n  vegapunk init --interactive{options}\n"
    ));
    text
}

/// The `init` command, without `--interactive`, that records these decisions
/// (004-INT-07), written as the suggested commands are.
#[must_use]
pub fn equivalent(layout: Option<Layout>, name: &str, exclude: &[String], json: bool) -> String {
    let mut command = String::from("vegapunk init");
    match layout {
        Some(Layout::Single) => command.push_str(" --layout single"),
        Some(Layout::Monorepo) => command.push_str(" --layout monorepo"),
        None => {}
    }
    command.push_str(&format!(" --name={}", shell(name)));
    for path in exclude {
        command.push_str(&format!(" --exclude={}", shell(path)));
    }
    if json {
        command.push_str(" --json");
    }
    command
}

/// `text` quoted for a POSIX shell. Names and paths have no control
/// characters, so the result is one line (001-INI-03, 002-INI-02).
fn shell(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

/// The doctor's text report (005-RPT-01): `name` is `None` without a valid
/// manifest.
#[must_use]
pub fn doctor_text(name: Option<&str>, checks: &[Check]) -> String {
    const STATUS_WIDTH: usize = 10;
    let mut text = format!(
        "Project:   {}\n\nChecks:\n",
        name.map_or_else(|| "no valid manifest".to_owned(), escape)
    );
    // The longest title and three spaces, so that every message lines up.
    let title_width = checks
        .iter()
        .map(|check| check.title.chars().count())
        .max()
        .unwrap_or(0)
        + 3;
    let indent = " ".repeat(2 + STATUS_WIDTH + title_width);
    for check in checks {
        text.push_str(&format!(
            "  {:<STATUS_WIDTH$}{:<title_width$}{}\n",
            check.status.as_str(),
            check.title,
            escape(&check.message)
        ));
        for line in &check.advice {
            text.push_str(&format!("{indent}{}\n", escape(line)));
        }
    }
    let (problems, warnings, unknown) = summary(checks);
    let mut counts = Vec::new();
    for (count, one, many) in [
        (problems, "problem", "problems"),
        (warnings, "warning", "warnings"),
        (unknown, "unknown", "unknown"),
    ] {
        match count {
            0 => {}
            1 => counts.push(format!("1 {one}")),
            _ => counts.push(format!("{count} {many}")),
        }
    }
    if counts.is_empty() {
        counts.push("no problems".to_owned());
    }
    text.push_str(&format!("\nResult: {}\n", counts.join(", ")));
    text
}

/// How many checks are problems, warnings, and unknown.
fn summary(checks: &[Check]) -> (usize, usize, usize) {
    let count = |status| checks.iter().filter(|check| check.status == status).count();
    (
        count(DoctorStatus::Problem),
        count(DoctorStatus::Warning),
        count(DoctorStatus::Unknown),
    )
}

/// The doctor's JSON report (005-RPT-02).
#[must_use]
pub fn doctor_json(name: Option<&str>, checks: &[Check]) -> String {
    let (problems, warnings, unknown) = summary(checks);
    let document = JsonDoctor {
        version: JSON_VERSION,
        project: JsonDoctorProject { name },
        checks: checks
            .iter()
            .map(|check| JsonCheck {
                id: check.id,
                title: check.title,
                status: check.status.as_str(),
                message: &check.message,
                advice: &check.advice,
                evidence: check.evidence.iter().map(RelPath::display).collect(),
            })
            .collect(),
        summary: JsonSummary {
            problems,
            warnings,
            unknown,
        },
    };
    serde_json::to_string_pretty(&document).map_or_else(
        |_| String::new(),
        |json| escape_raw_characters(&json) + "\n",
    )
}

// The doctor's JSON report. Field order is key order (005-RPT-02).
#[derive(Serialize)]
struct JsonDoctor<'a> {
    version: u32,
    project: JsonDoctorProject<'a>,
    checks: Vec<JsonCheck<'a>>,
    summary: JsonSummary,
}

#[derive(Serialize)]
struct JsonDoctorProject<'a> {
    name: Option<&'a str>,
}

#[derive(Serialize)]
struct JsonCheck<'a> {
    id: &'a str,
    title: &'a str,
    status: &'a str,
    message: &'a str,
    advice: &'a [String],
    evidence: Vec<String>,
}

#[derive(Serialize)]
struct JsonSummary {
    problems: usize,
    warnings: usize,
    unknown: usize,
}

/// Writes requested output and says whether all of it was written: `false`
/// when the reader closed standard output early, which is not an error
/// (000-ROB-02) but must not be mistaken for a complete report (005-DR-03).
///
/// # Errors
///
/// [`Error::Output`] if writing or flushing fails for another reason.
pub fn write_complete(stdout: &mut dyn Write, text: &str) -> Result<bool, Error> {
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Ok(()) => Ok(true),
        Err(error) if error.kind() == io::ErrorKind::BrokenPipe => Ok(false),
        Err(error) => Err(Error::Output(error)),
    }
}

/// Writes requested output. A reader that stops reading early, as in
/// `vegapunk --help | head -1`, is not an error (000-ROB-02).
///
/// # Errors
///
/// [`Error::Output`] if writing or flushing fails for another reason.
pub fn write(stdout: &mut dyn Write, text: &str) -> Result<(), Error> {
    match stdout
        .write_all(text.as_bytes())
        .and_then(|()| stdout.flush())
    {
        Err(error) if error.kind() != io::ErrorKind::BrokenPipe => Err(Error::Output(error)),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::detect::{Gap, Listing, RootFile, analyze};
    use crate::discover::{Category, Finding, GitHead};

    fn finding(category: Category, name: &'static str, evidence: &[&str]) -> Finding {
        Finding {
            category,
            name,
            evidence: evidence.iter().map(|text| path(text)).collect(),
            head: None,
        }
    }

    fn git(head: GitHead) -> Finding {
        Finding {
            head: Some(head),
            ..finding(Category::VersionControl, "Git", &[".git"])
        }
    }

    #[test]
    fn rep_01_repository_rows() {
        let findings = [
            git(GitHead::Branch("main".to_owned())),
            finding(
                Category::Ci,
                "GitHub Actions",
                &[".github/workflows/ci.yml", ".github/workflows/release.yaml"],
            ),
            finding(Category::Ci, "GitLab CI", &[".gitlab-ci.yml"]),
            finding(Category::CodeQuality, "EditorConfig", &[".editorconfig"]),
            finding(
                Category::AgentInstructions,
                "AGENTS.md",
                &["AGENTS.md", "crates/web/AGENTS.md"],
            ),
            finding(Category::Documents, "README", &["README.md"]),
        ];
        assert_eq!(
            repository(&findings, true),
            "Repository:\n\
             \x20 Version control      Git, branch main   .git\n\
             \x20 CI                   GitHub Actions     .github/workflows/ci.yml, .github/workflows/release.yaml\n\
             \x20                      GitLab CI          .gitlab-ci.yml\n\
             \x20 Code quality         EditorConfig       .editorconfig\n\
             \x20 Agent instructions   AGENTS.md          AGENTS.md, crates/web/AGENTS.md\n\
             \x20 Documents            README             README.md\n\
             \x20 Not found:           test configuration\n"
        );
    }

    #[test]
    fn rep_01_git_names_say_the_head() {
        for (head, name) in [
            (
                GitHead::Branch("feature/x".to_owned()),
                "Git, branch feature/x",
            ),
            (GitHead::Detached, "Git, detached HEAD"),
            (GitHead::Unknown, "Git, head unknown"),
            (GitHead::File, "Git, .git is a file"),
        ] {
            let shown = repository(&[git(head)], true);
            assert!(
                shown.starts_with(&format!(
                    "Repository:\n  Version control      {name}   .git\n"
                )),
                "{shown}"
            );
        }
    }

    #[test]
    fn rep_01_evidence_is_shortened_after_three() {
        let workflows = ["a.yml", "b.yml", "c.yml", "d.yml", "e.yml"]
            .map(|name| format!(".github/workflows/{name}"));
        let evidence: Vec<&str> = workflows.iter().map(String::as_str).collect();
        let shown = repository(&[finding(Category::Ci, "GitHub Actions", &evidence)], true);
        assert!(
            shown.contains(
                "GitHub Actions   .github/workflows/a.yml, .github/workflows/b.yml, .github/workflows/c.yml (+2 more)\n"
            ),
            "{shown}"
        );
    }

    #[test]
    fn rep_01_three_paths_are_not_shortened() {
        let shown = repository(
            &[finding(
                Category::Documents,
                "License",
                &["COPYING", "LICENSE-APACHE", "LICENSE-MIT"],
            )],
            true,
        );
        assert!(
            shown.contains("License   COPYING, LICENSE-APACHE, LICENSE-MIT\n"),
            "{shown}"
        );
        assert!(!shown.contains("more"), "{shown}");
    }

    #[test]
    fn rep_01_not_found_row() {
        let shown = repository(&[finding(Category::Documents, "README", &["README"])], true);
        assert!(
            shown.ends_with(
                "  Not found:           version control, CI, test configuration, code quality, agent instructions\n"
            ),
            "{shown}"
        );
        let all: Vec<Finding> = Category::ALL
            .iter()
            .map(|category| finding(*category, "X", &["x"]))
            .collect();
        assert!(!repository(&all, true).contains("Not found"));
    }

    #[test]
    fn rep_01_not_found_when_incomplete() {
        let shown = repository(
            &[finding(Category::Documents, "README", &["README"])],
            false,
        );
        assert!(
            shown.ends_with("agent instructions (detection is incomplete)\n"),
            "{shown}"
        );
    }

    #[test]
    fn rep_01_nothing_found() {
        assert_eq!(repository(&[], true), "Repository: nothing found\n");
        assert_eq!(
            repository(&[], false),
            "Repository: nothing found (detection is incomplete)\n"
        );
    }

    #[test]
    fn rep_01_section_comes_between_components_and_detection() {
        let detection = detect(&["Cargo.toml"]);
        let findings = [finding(Category::Documents, "README", &["README.md"])];
        let shown = text(&Report {
            findings: &findings,
            ..report("acme", None, &detection)
        });
        assert!(
            shown.ends_with(
                "Components:\n  .   Rust   Cargo.toml\n\
                 \n\
                 Repository:\n\
                 \x20 Documents            README   README.md\n\
                 \x20 Not found:           version control, CI, test configuration, code quality, agent instructions\n\
                 \n\
                 Detection: complete\n"
            ),
            "{shown}"
        );
    }

    #[test]
    fn rep_03_repository_names_are_escaped() {
        let shown = repository(
            &[
                git(GitHead::Branch("a\u{202e}b".to_owned())),
                finding(
                    Category::Ci,
                    "GitHub Actions",
                    &[".github/workflows/a\tb.yml"],
                ),
            ],
            true,
        );
        assert!(shown.contains("Git, branch a\\u{202e}b"), "{shown}");
        assert!(shown.contains(".github/workflows/a\\tb.yml"), "{shown}");
        assert!(
            !shown.contains('\u{202e}') && !shown.contains('\t'),
            "{shown:?}"
        );
    }

    #[test]
    fn rep_03_json_escapes_bidirectional_characters() {
        let detection = detect(&[]);
        let findings = [finding(
            Category::Ci,
            "GitHub Actions",
            &[".github/workflows/a\u{202e}b.yml"],
        )];
        let shown = json(&Report {
            findings: &findings,
            ..report("acme\u{2066}", None, &detection)
        });
        assert!(
            !shown.contains('\u{202e}') && !shown.contains('\u{2066}'),
            "{shown}"
        );
        assert!(
            shown.contains("a\\u202eb.yml") && shown.contains("acme\\u2066"),
            "{shown}"
        );
        let value: serde_json::Value = serde_json::from_str(&shown).unwrap();
        assert_eq!(
            at(&value, "/repository/ci/0/evidence/0"),
            ".github/workflows/a\u{202e}b.yml"
        );
        assert_eq!(at(&value, "/project/name"), "acme\u{2066}");
    }

    #[test]
    fn rep_03_json_escapes_delete_and_c1_controls() {
        let detection = detect(&[]);
        let name = ".github/workflows/a\u{7f}b\u{9b}c\u{85}d.yml";
        let findings = [finding(Category::Ci, "GitHub Actions", &[name])];
        let shown = json(&Report {
            findings: &findings,
            ..report("acme", None, &detection)
        });
        assert!(
            !shown.chars().any(|c| c.is_control() && c != '\n'),
            "{shown:?}"
        );
        assert!(shown.contains("a\\u007fb\\u009bc\\u0085d.yml"), "{shown}");
        let value: serde_json::Value = serde_json::from_str(&shown).unwrap();
        assert_eq!(at(&value, "/repository/ci/0/evidence/0"), name);
    }

    #[test]
    fn rep_02_json_repository_shape() {
        let detection = detect(&[]);
        let workflows: Vec<String> = (0..5)
            .map(|n| format!(".github/workflows/{n}.yml"))
            .collect();
        let evidence: Vec<&str> = workflows.iter().map(String::as_str).collect();
        let findings = [
            git(GitHead::Branch("main".to_owned())),
            Finding {
                head: None,
                ..finding(Category::VersionControl, "Jujutsu", &[".jj"])
            },
            finding(Category::Ci, "GitHub Actions", &evidence),
        ];
        let shown = json(&Report {
            findings: &findings,
            ..report("acme", None, &detection)
        });
        let value: serde_json::Value = serde_json::from_str(&shown).unwrap();
        let repository = at(&value, "/repository");
        let keys: Vec<&str> = repository
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect();
        // serde_json's map is sorted; the raw text shows the real order.
        assert_eq!(keys.len(), 6);
        let order = [
            "\"version_control\"",
            "\"ci\"",
            "\"test_configuration\"",
            "\"code_quality\"",
            "\"agent_instructions\"",
            "\"documents\"",
            "\"detection\"",
        ];
        let positions: Vec<usize> = std::iter::once("\"components\"")
            .chain(order)
            .map(|key| shown.find(key).unwrap())
            .collect();
        assert!(positions.is_sorted(), "{shown}");
        assert_eq!(at(repository, "/version_control/0/name"), "Git");
        assert_eq!(at(repository, "/version_control/0/evidence/0"), ".git");
        assert_eq!(at(repository, "/version_control/0/head/state"), "branch");
        assert_eq!(at(repository, "/version_control/0/head/branch"), "main");
        assert!(at(repository, "/version_control/1/head").is_null());
        assert_eq!(
            at(repository, "/ci/0/evidence").as_array().unwrap().len(),
            5
        );
        assert!(
            at(repository, "/ci/0/head").is_null() && at(repository, "/ci/0").get("head").is_none()
        );
        assert_eq!(at(repository, "/documents"), &serde_json::json!([]));
        for (head, state) in [
            (GitHead::Detached, "detached"),
            (GitHead::Unknown, "unknown"),
            (GitHead::File, "file"),
        ] {
            let shown = json(&Report {
                findings: &[git(head)],
                ..report("acme", None, &detection)
            });
            let value: serde_json::Value = serde_json::from_str(&shown).unwrap();
            assert_eq!(
                at(&value, "/repository/version_control/0/head/state"),
                state
            );
            assert!(at(&value, "/repository/version_control/0/head/branch").is_null());
        }
    }

    #[test]
    fn rep_02_discovery_gap_text() {
        let mut listing = Listing {
            markers: vec![path("Cargo.toml")],
            ..Listing::default()
        };
        listing.gaps.push(Gap {
            kind: GapKind::EntryLimit,
            path: path(".github/workflows"),
        });
        let detection = analyze(&listing);
        let shown = text(&report("acme", None, &detection));
        assert!(
            shown.ends_with(
                "Repository: nothing found (detection is incomplete)\n\
                 \n\
                 Detection: incomplete\n\
                 \x20 stopped at 1,000 entries in: .github/workflows\n"
            ),
            "{shown}"
        );
        assert!(
            shown.contains("Layout:    single, detected from Cargo.toml\n"),
            "{shown}"
        );
    }

    /// The JSON value at `pointer`, or null.
    fn at<'a>(value: &'a serde_json::Value, pointer: &str) -> &'a serde_json::Value {
        value.pointer(pointer).unwrap_or(&serde_json::Value::Null)
    }

    fn path(text: &str) -> RelPath {
        RelPath::from_bytes(text.as_bytes().to_vec())
    }

    fn detect(markers: &[&str]) -> Detection {
        analyze(&Listing {
            markers: markers.iter().map(|marker| path(marker)).collect(),
            ..Listing::default()
        })
    }

    fn report<'a>(name: &'a str, decision: Option<Layout>, detection: &'a Detection) -> Report<'a> {
        Report {
            name,
            layout: layout_view(decision, detection),
            detection,
            exclude: &[],
            findings: &[],
        }
    }

    const SAMPLE: &[&str] = &[
        "package.json",
        "pnpm-workspace.yaml",
        "services/api/Cargo.toml",
        "apps/web/tsconfig.json",
        "apps/web/package.json",
        "infra/variables.tf",
        "infra/main.tf",
        "infra/network.tf",
        "infra/outputs.tf",
    ];

    #[test]
    fn prj_02_text_report_matches_d11() {
        let detection = detect(SAMPLE);
        assert_eq!(
            text(&report("acme-platform", None, &detection)),
            "Project:   acme-platform\n\
             Manifest:  .vegapunk/project.toml (schema 0)\n\
             Layout:    monorepo, detected from pnpm-workspace.yaml\n\
             \n\
             Components:\n\
             \x20 .              Node.js      package.json\n\
             \x20                pnpm         pnpm-workspace.yaml\n\
             \x20 apps/web       Node.js      apps/web/package.json\n\
             \x20                TypeScript   apps/web/tsconfig.json\n\
             \x20 infra          Terraform    infra/main.tf (+3 more)\n\
             \x20 services/api   Rust         services/api/Cargo.toml\n\
             \n\
             Repository: nothing found\n\
             \n\
             Detection: complete\n"
        );
    }

    #[test]
    fn prj_02_decided_layout_names_the_manifest() {
        let detection = detect(&["Cargo.toml", "a/Cargo.toml"]);
        let text = text(&report("a", Some(Layout::Single), &detection));
        assert!(
            text.contains("\nLayout:    single, recorded in .vegapunk/project.toml\n"),
            "{text}"
        );
    }

    #[test]
    fn prj_02_detected_single_names_its_evidence() {
        let detection = detect(&["Cargo.toml"]);
        let text = text(&report("a", None, &detection));
        assert!(
            text.contains("\nLayout:    single, detected from Cargo.toml\n"),
            "{text}"
        );
    }

    #[test]
    fn prj_02_undecided_layout_says_how_to_decide() {
        let detection = detect(&["pyproject.toml", "frontend/package.json"]);
        let text = text(&report("a", None, &detection));
        assert!(
            text.contains(&format!(
                "\nLayout:    undecided: projects were found in more than one directory, \
                 and no workspace file declares them\n{ADVICE}"
            )),
            "{text}"
        );
    }

    /// The advice under an undecided layout (002-PRJ-02).
    const ADVICE: &str = "\x20          To decide, run one of:\n\
                          \x20            vegapunk config set layout monorepo\n\
                          \x20            vegapunk config set layout single\n\
                          \x20          Or exclude directories that are not part of the project:\n\
                          \x20            vegapunk config add exclude <directory>\n";

    fn owned(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| (*path).to_owned()).collect()
    }

    #[test]
    fn s002_prj_01_excluded_line() {
        let detection = detect(&["Cargo.toml"]);
        let exclude = owned(&["a", "tests/fixtures"]);
        let shown = text(&Report {
            exclude: &exclude,
            ..report("a", None, &detection)
        });
        assert!(
            shown.contains(
                "\nLayout:    single, detected from Cargo.toml\n\
                 Excluded:  \"a\", \"tests/fixtures\"\n\
                 \n\
                 Components:\n"
            ),
            "{shown}"
        );
        assert!(!text(&report("a", None, &detection)).contains("Excluded"));
    }

    #[test]
    fn s002_prj_01_excluded_line_follows_the_advice() {
        let detection = detect(&["pyproject.toml", "frontend/package.json"]);
        let exclude = owned(&["docs"]);
        let shown = text(&Report {
            exclude: &exclude,
            ..report("a", None, &detection)
        });
        assert!(
            shown.contains(&format!("{ADVICE}Excluded:  \"docs\"\n\nComponents:\n")),
            "{shown}"
        );
    }

    #[test]
    fn s002_prj_01_paths_are_quoted_and_escaped() {
        let detection = detect(&[]);
        let exclude = owned(&["a, b", "c\"d\\e"]);
        let shown = text(&Report {
            exclude: &exclude,
            ..report("a", None, &detection)
        });
        assert!(
            shown.contains("\nExcluded:  \"a, b\", \"c\\\"d\\\\e\"\n"),
            "{shown}"
        );
    }

    #[test]
    fn s002_prj_01_json_excluded_before_complete() {
        let detection = detect(&["Cargo.toml"]);
        let exclude = owned(&["a", "b"]);
        let shown = json(&Report {
            exclude: &exclude,
            ..report("a", None, &detection)
        });
        assert!(
            shown.contains(
                "\n  \"detection\": {\n    \"excluded\": [\n      \"a\",\n      \"b\"\n    ],\n    \
                 \"complete\": true,\n"
            ),
            "{shown}"
        );
        let empty = json(&report("a", None, &detection));
        assert!(
            empty
                .contains("\n  \"detection\": {\n    \"excluded\": [],\n    \"complete\": true,\n"),
            "{empty}"
        );
    }

    #[test]
    fn s002_prj_02_undecided_advice_names_config() {
        let mut incomplete = Listing {
            markers: vec![path("Cargo.toml")],
            ..Listing::default()
        };
        incomplete.gaps.push(Gap {
            kind: GapKind::Unreadable,
            path: path("secret"),
        });
        for detection in [
            detect(&["pyproject.toml", "frontend/package.json"]),
            detect(&["pnpm-workspace.yaml", "package.json"]),
            analyze(&incomplete),
        ] {
            assert!(matches!(detection.layout, Detected::Ambiguous(_)));
            let shown = text(&report("a", None, &detection));
            let after = shown
                .split_once("\nLayout:    undecided: ")
                .and_then(|(_, rest)| rest.split_once('\n'))
                .map(|(_, rest)| rest)
                .unwrap_or_default();
            assert!(after.starts_with(ADVICE), "{shown}");
            assert!(!shown.contains("[project] table"), "{shown}");
        }
    }

    #[test]
    fn prj_02_no_projects_says_nothing_to_decide() {
        let detection = detect(&[]);
        let text = text(&report("a", None, &detection));
        assert!(
            text.contains("\nLayout:    undecided: no projects found yet, nothing to decide\n"),
            "{text}"
        );
        assert!(text.contains("\nComponents: none detected\n"), "{text}");
    }

    #[test]
    fn prj_02_numbers_are_grouped_by_thousands() {
        assert_eq!(thousands(7), "7");
        assert_eq!(thousands(1_000), "1,000");
        assert_eq!(thousands(100_000), "100,000");
        assert_eq!(thousands(1_234_567), "1,234,567");
    }

    #[test]
    fn prj_02_name_markers_are_all_listed() {
        let detection = detect(&[
            "Dockerfile",
            "compose.yaml",
            "Containerfile",
            "infra/b.tf",
            "infra/a.tf",
        ]);
        let text = text(&report("a", None, &detection));
        assert!(
            text.contains("Containers   Containerfile, Dockerfile, compose.yaml\n"),
            "{text}"
        );
        assert!(
            text.contains("Terraform    infra/a.tf (+1 more)\n"),
            "{text}"
        );
    }

    #[test]
    fn prj_02_gaps_are_listed() {
        let mut listing = Listing {
            markers: vec![path("Cargo.toml"), path("package.json")],
            ..Listing::default()
        };
        listing
            .root_files
            .push((RootFile::PackageJson, b"{".to_vec()));
        listing.gaps = vec![
            Gap {
                kind: GapKind::Unreadable,
                path: path("secret"),
            },
            Gap {
                kind: GapKind::EntryLimit,
                path: path("big"),
            },
            Gap {
                kind: GapKind::TooLarge,
                path: path("Cargo.toml"),
            },
        ];
        let detection = analyze(&listing);
        let text = text(&report("a", None, &detection));
        assert!(
            text.ends_with(
                "\nDetection: incomplete\n\
                 \x20 stopped at 100,000 entries in: big\n\
                 \x20 could not read: secret\n\
                 \x20 too large to read: Cargo.toml\n\
                 \x20 could not parse: package.json\n"
            ),
            "{text}"
        );
        assert!(
            text.contains("\nLayout:    undecided: detection is incomplete\n"),
            "{text}"
        );
    }

    #[test]
    fn prj_03_json_has_fixed_keys_in_order() {
        let detection = detect(SAMPLE);
        let json = json(&report("acme-platform", None, &detection));
        assert!(json.ends_with("}\n"));
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(at(&value, "/version"), 0);
        assert_eq!(at(&value, "/project/name"), "acme-platform");
        assert_eq!(at(&value, "/project/manifest"), ".vegapunk/project.toml");
        assert_eq!(at(&value, "/project/schema"), 0);
        assert_eq!(at(&value, "/layout/value"), "monorepo");
        assert_eq!(at(&value, "/layout/source"), "detection");
        assert_eq!(at(&value, "/layout/evidence/0"), "pnpm-workspace.yaml");
        assert!(at(&value, "/layout/undecided").is_null());
        assert_eq!(at(&value, "/components/0/path"), ".");
        assert_eq!(at(&value, "/components/2/technologies/0/name"), "Terraform");
        assert_eq!(
            at(&value, "/components/2/technologies/0/evidence")
                .as_array()
                .unwrap()
                .len(),
            4
        );
        assert_eq!(at(&value, "/detection/complete"), true);
        assert_eq!(*at(&value, "/detection/gaps"), serde_json::json!([]));
        let order = [
            "\"version\"",
            "\"project\"",
            "\"name\"",
            "\"manifest\"",
            "\"schema\"",
            "\"layout\"",
            "\"value\"",
            "\"source\"",
            "\"evidence\"",
            "\"undecided\"",
            "\"components\"",
            "\"detection\"",
            "\"excluded\"",
            "\"complete\"",
            "\"gaps\"",
        ];
        let positions: Vec<usize> = order
            .iter()
            .map(|key| json.find(&format!("{key}:")).unwrap_or(usize::MAX))
            .collect();
        assert!(positions.is_sorted(), "{positions:?}\n{json}");
        assert!(
            json.contains("\n  \"version\": 0,\n"),
            "two-space indent: {json}"
        );
    }

    #[test]
    fn prj_03_json_layout_values() {
        let undecided = |markers: &[&str], gap: bool| {
            let mut listing = Listing {
                markers: markers.iter().map(|marker| path(marker)).collect(),
                ..Listing::default()
            };
            if gap {
                listing.gaps.push(Gap {
                    kind: GapKind::Unreadable,
                    path: path("x"),
                });
            }
            let detection = analyze(&listing);
            let value: serde_json::Value =
                serde_json::from_str(&json(&report("a", None, &detection))).unwrap();
            (
                at(&value, "/layout/value").clone(),
                at(&value, "/layout/undecided").clone(),
            )
        };
        let null = serde_json::Value::Null;
        assert_eq!(undecided(&[], false), (null.clone(), "no_projects".into()));
        assert_eq!(
            undecided(&["a/Cargo.toml", "b/Cargo.toml"], false),
            (null.clone(), "several_projects".into())
        );
        assert_eq!(
            undecided(&["go.work", "go.mod"], false),
            (null.clone(), "declared_without_projects".into())
        );
        assert_eq!(
            undecided(&["Cargo.toml"], true),
            (null, "incomplete".into())
        );

        let detection = detect(&["a/Cargo.toml", "b/Cargo.toml"]);
        let value: serde_json::Value =
            serde_json::from_str(&json(&report("a", Some(Layout::Monorepo), &detection))).unwrap();
        assert_eq!(at(&value, "/layout/value"), "monorepo");
        assert_eq!(at(&value, "/layout/source"), "manifest");
        assert_eq!(*at(&value, "/layout/evidence"), serde_json::json!([]));
    }

    #[test]
    fn prj_03_json_lists_gaps_in_order() {
        let listing = Listing {
            gaps: vec![
                Gap {
                    kind: GapKind::Unreadable,
                    path: path("b"),
                },
                Gap {
                    kind: GapKind::EntryLimit,
                    path: path("a"),
                },
            ],
            ..Listing::default()
        };
        let detection = analyze(&listing);
        let value: serde_json::Value =
            serde_json::from_str(&json(&report("a", None, &detection))).unwrap();
        assert_eq!(at(&value, "/detection/complete"), false);
        assert_eq!(
            *at(&value, "/detection/gaps"),
            serde_json::json!([
                { "kind": "entry_limit", "path": "a" },
                { "kind": "unreadable", "path": "b" }
            ])
        );
    }

    #[test]
    fn fs_02_control_characters_are_escaped_in_text() {
        let detection = detect(&["a\u{1b}b/Cargo.toml"]);
        let text = text(&report("x\u{7}", None, &detection));
        assert!(
            !text.chars().any(|c| c.is_control() && c != '\n'),
            "{text:?}"
        );
        assert!(text.contains("a\\u{1b}b"), "{text}");
    }

    #[test]
    fn fs_02_json_escapes_control_characters() {
        let detection = detect(&["a\u{1b}b/Cargo.toml"]);
        let json = json(&report("x", None, &detection));
        assert!(json.contains("a\\u001bb"), "{json}");
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(at(&value, "/components/0/path"), "a\u{1b}b");
    }

    #[test]
    fn fs_02_non_utf8_paths_are_shown_lossily() {
        let detection = analyze(&Listing {
            markers: vec![
                RelPath::from_bytes(b"a\xff/Cargo.toml".to_vec()),
                RelPath::from_bytes(b"a\xfe/go.mod".to_vec()),
            ],
            ..Listing::default()
        });
        // Both paths show as "a\u{fffd}"; byte order puts 0xfe, with Go, first.
        let text = text(&report("x", Some(Layout::Monorepo), &detection));
        let go = text.find("a\u{fffd}/go.mod").unwrap_or(usize::MAX);
        let rust = text.find("a\u{fffd}/Cargo.toml").unwrap_or(usize::MAX);
        assert!(go < rust && rust < usize::MAX, "{text}");
        let value: serde_json::Value =
            serde_json::from_str(&json(&report("x", Some(Layout::Monorepo), &detection))).unwrap();
        assert_eq!(at(&value, "/components/0/path"), "a\u{fffd}");
        assert_eq!(at(&value, "/components/0/technologies/0/name"), "Go");
        assert_eq!(at(&value, "/components/1/technologies/0/name"), "Rust");
    }

    #[test]
    fn ini_03_undecided_lists_components_and_commands() {
        let detection = detect(&["pyproject.toml", "frontend/package.json"]);
        assert_eq!(
            undecided(&detection, None, &[], false),
            "error: cannot tell whether this directory is one project or a monorepo\n\
             Projects were found in more than one directory, and no workspace file declares them:\n\
             \x20 .          Python    pyproject.toml\n\
             \x20 frontend   Node.js   frontend/package.json\n\
             Answer with one of:\n\
             \x20 vegapunk init --layout monorepo\n\
             \x20 vegapunk init --layout single\n\
             Or exclude directories that are not part of the project, such as test fixtures:\n\
             \x20 vegapunk init --exclude <directory>\n\
             Or answer one question at a time:\n\
             \x20 vegapunk init --interactive\n"
        );
    }

    #[test]
    fn ini_03_undecided_explains_each_reason() {
        let declared = detect(&["go.work", "go.mod"]);
        assert!(
            undecided(&declared, None, &[], false).contains(
                "\nA workspace file is present (go.work), but projects were found in fewer than two directories:\n"
            )
        );
        let incomplete = analyze(&Listing {
            markers: vec![path("Cargo.toml")],
            gaps: vec![Gap {
                kind: GapKind::Unreadable,
                path: path("secret"),
            }],
            ..Listing::default()
        });
        let message = undecided(&incomplete, None, &[], false);
        assert!(
            message.contains(
                "\nDetection is incomplete, so a project or a workspace file could be missing:\n\
                 \x20 could not read: secret\n\
                 Found so far:\n\
                 \x20 .   Rust   Cargo.toml\n"
            ),
            "{message}"
        );
    }

    #[test]
    fn ini_03_suggestions_repeat_name_and_json() {
        let detection = detect(&["a/Cargo.toml", "b/Cargo.toml"]);
        let message = undecided(&detection, Some("it's -x"), &[], true);
        assert!(
            message.ends_with(
                "Answer with one of:\n\
                 \x20 vegapunk init --layout monorepo --name='it'\\''s -x' --json\n\
                 \x20 vegapunk init --layout single --name='it'\\''s -x' --json\n\
                 Or exclude directories that are not part of the project, such as test fixtures:\n\
                 \x20 vegapunk init --exclude <directory> --name='it'\\''s -x' --json\n\
                 Or answer one question at a time:\n\
                 \x20 vegapunk init --interactive --name='it'\\''s -x' --json\n"
            ),
            "{message}"
        );
    }

    #[test]
    fn s002_ini_02_suggestions_repeat_every_exclusion() {
        let detection = detect(&["a/Cargo.toml", "b/Cargo.toml"]);
        let exclude = owned(&["-a b", "it's"]);
        let message = undecided(&detection, None, &exclude, false);
        let options = "--exclude='-a b' --exclude='it'\\''s'";
        assert!(
            message.ends_with(&format!(
                "\x20 vegapunk init --layout single {options}\n\
                 Or exclude directories that are not part of the project, such as test fixtures:\n\
                 \x20 vegapunk init --exclude <directory> {options}\n\
                 Or answer one question at a time:\n\
                 \x20 vegapunk init --interactive {options}\n"
            )),
            "{message}"
        );
    }

    #[test]
    fn sug_02_message_lists_the_suggestions() {
        let detection = detect(&[
            "examples/demo/package.json",
            "third_party/x/Cargo.toml",
            "web/package.json",
        ]);
        let message = undecided(&detection, None, &[], false);
        assert!(
            message.ends_with(
                "\x20 vegapunk init --exclude <directory>\n\
                 By their names, these may be examples or test fixtures: examples/demo, third_party/x\n\
                 Or answer one question at a time:\n\
                 \x20 vegapunk init --interactive\n"
            ),
            "{message}"
        );
    }

    #[test]
    fn sug_02_message_ends_with_interactive() {
        let several = detect(&["a/Cargo.toml", "b/Cargo.toml"]);
        let declared = detect(&["go.work", "go.mod"]);
        let incomplete = analyze(&Listing {
            markers: vec![path("Cargo.toml"), path("web/package.json")],
            gaps: vec![Gap {
                kind: GapKind::Unreadable,
                path: path("secret"),
            }],
            ..Listing::default()
        });
        for detection in [several, declared, incomplete] {
            let message = undecided(&detection, Some("it's -x"), &owned(&["-a b"]), true);
            assert!(!message.contains("By their names"), "{message}");
            assert!(
                message.ends_with(
                    "\nOr answer one question at a time:\n\
                     \x20 vegapunk init --interactive --name='it'\\''s -x' --exclude='-a b' --json\n"
                ),
                "{message}"
            );
        }
    }

    #[test]
    fn int_04_numbered_explanation() {
        let detection = detect(&[
            "pyproject.toml",
            "examples/demo/package.json",
            "examples/demo/tsconfig.json",
            "web/package.json",
        ]);
        assert_eq!(
            explanation(&detection, true),
            "Projects were found in more than one directory, and no workspace file declares them:\n\
             \x20    .               Python       pyproject.toml\n\
             \x20 1  examples/demo   Node.js      examples/demo/package.json\n\
             \x20                    TypeScript   examples/demo/tsconfig.json\n\
             \x20 2  web             Node.js      web/package.json\n"
        );
        assert_eq!(
            explanation(&detection, false),
            "Projects were found in more than one directory, and no workspace file declares them:\n\
             \x20 .               Python       pyproject.toml\n\
             \x20 examples/demo   Node.js      examples/demo/package.json\n\
             \x20                 TypeScript   examples/demo/tsconfig.json\n\
             \x20 web             Node.js      web/package.json\n"
        );
    }

    #[test]
    fn int_04_numbers_are_right_aligned() {
        let markers: Vec<String> = (0..10).map(|index| format!("d{index}/go.mod")).collect();
        let markers: Vec<&str> = markers.iter().map(String::as_str).collect();
        let text = explanation(&detect(&markers), true);
        assert!(text.contains("\n\x20  1  d0   Go   d0/go.mod\n"), "{text}");
        assert!(text.ends_with("\n\x20 10  d9   Go   d9/go.mod\n"), "{text}");
    }

    #[test]
    fn int_07_equivalent_command() {
        assert_eq!(
            equivalent(
                Some(Layout::Monorepo),
                "shop",
                &owned(&["examples/demo", "x y"]),
                false
            ),
            "vegapunk init --layout monorepo --name='shop' --exclude='examples/demo' --exclude='x y'"
        );
        assert_eq!(
            equivalent(None, "it's", &[], true),
            "vegapunk init --name='it'\\''s' --json"
        );
        assert_eq!(
            equivalent(Some(Layout::Single), "a", &[], false),
            "vegapunk init --layout single --name='a'"
        );
    }

    fn doctor_check(
        id: &'static str,
        title: &'static str,
        status: crate::doctor::Status,
        message: &str,
        advice: &[&str],
    ) -> crate::doctor::Check {
        crate::doctor::Check {
            id,
            title,
            status,
            message: message.to_owned(),
            advice: advice.iter().map(|line| (*line).to_owned()).collect(),
            evidence: Vec::new(),
        }
    }

    #[test]
    fn rpt_01_doctor_text() {
        use crate::doctor::Status;
        let checks = [
            doctor_check("manifest", "Manifest", Status::Ok, "valid, schema 0", &[]),
            doctor_check(
                "layout",
                "Layout",
                Status::Problem,
                "undecided: why",
                &[
                    "To decide, run one of:",
                    "  vegapunk config set layout single",
                ],
            ),
            doctor_check(
                "agent_instructions",
                "Agent instructions",
                Status::Warning,
                "none found",
                &["Add an AGENTS.md."],
            ),
            doctor_check("readme", "README", Status::Unknown, "a gap", &[]),
        ];
        assert_eq!(
            doctor_text(Some("acme"), &checks),
            "Project:   acme\n\
             \n\
             Checks:\n\
             \x20 ok        Manifest             valid, schema 0\n\
             \x20 problem   Layout               undecided: why\n\
             \x20                                To decide, run one of:\n\
             \x20                                  vegapunk config set layout single\n\
             \x20 warning   Agent instructions   none found\n\
             \x20                                Add an AGENTS.md.\n\
             \x20 unknown   README               a gap\n\
             \n\
             Result: 1 problem, 1 warning, 1 unknown\n"
        );
        assert!(doctor_text(None, &checks).starts_with("Project:   no valid manifest\n"));
    }

    #[test]
    fn rpt_01_result_line() {
        use crate::doctor::Status;
        let result = |statuses: &[Status]| {
            let checks: Vec<crate::doctor::Check> = statuses
                .iter()
                .map(|status| doctor_check("x", "X", *status, "m", &[]))
                .collect();
            doctor_text(Some("a"), &checks)
                .lines()
                .last()
                .unwrap_or_default()
                .to_owned()
        };
        assert_eq!(result(&[Status::Ok]), "Result: no problems");
        assert_eq!(
            result(&[Status::Problem, Status::Problem]),
            "Result: 2 problems"
        );
        assert_eq!(result(&[Status::Warning]), "Result: 1 warning");
        assert_eq!(
            result(&[
                Status::Warning,
                Status::Warning,
                Status::Unknown,
                Status::Unknown
            ]),
            "Result: 2 warnings, 2 unknown"
        );
        assert_eq!(
            result(&[Status::Problem, Status::Unknown]),
            "Result: 1 problem, 1 unknown"
        );
    }

    #[test]
    fn rpt_02_doctor_json() {
        use crate::doctor::Status;
        let mut readme = doctor_check("readme", "README", Status::Ok, "README (README.md)", &[]);
        readme.evidence = vec![path("README.md")];
        let checks = [
            doctor_check(
                "manifest",
                "Manifest",
                Status::Problem,
                "no manifest",
                &["Run init."],
            ),
            readme,
            doctor_check("ci", "CI", Status::Warning, "none found", &["Add CI."]),
            doctor_check("license", "License", Status::Unknown, "a gap", &[]),
        ];
        let text = doctor_json(None, &checks);
        assert!(text.ends_with("}\n"));
        let value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let keys = |value: &serde_json::Value| -> Vec<String> {
            value
                .as_object()
                .map(|object| object.keys().cloned().collect())
                .unwrap_or_default()
        };
        // serde_json sorts keys; the raw text keeps the order.
        let positions: Vec<usize> = ["\"version\"", "\"project\"", "\"checks\"", "\"summary\""]
            .iter()
            .map(|key| text.find(key).unwrap_or(usize::MAX))
            .collect();
        assert!(positions.is_sorted() && positions.iter().all(|at| *at < usize::MAX));
        let fields: Vec<usize> = [
            "\"id\"",
            "\"title\"",
            "\"status\"",
            "\"message\"",
            "\"advice\"",
            "\"evidence\"",
        ]
        .iter()
        .map(|key| text.find(key).unwrap_or(usize::MAX))
        .collect();
        assert!(fields.is_sorted() && fields.iter().all(|at| *at < usize::MAX));
        assert_eq!(keys(&value), ["checks", "project", "summary", "version"]);
        assert_eq!(at(&value, "/version"), 0);
        assert!(at(&value, "/project/name").is_null());
        assert_eq!(at(&value, "/checks/0/status"), "problem");
        assert_eq!(at(&value, "/checks/0/advice/0"), "Run init.");
        assert_eq!(at(&value, "/checks/1/evidence/0"), "README.md");
        assert_eq!(at(&value, "/summary/problems"), 1);
        assert_eq!(at(&value, "/summary/warnings"), 1);
        assert_eq!(at(&value, "/summary/unknown"), 1);
        let named: serde_json::Value =
            serde_json::from_str(&doctor_json(Some("acme"), &checks)).unwrap();
        assert_eq!(at(&named, "/project/name"), "acme");
    }

    #[test]
    fn rpt_02_advice_is_always_an_array() {
        use crate::doctor::Status;
        let checks = [doctor_check(
            "manifest",
            "Manifest",
            Status::Ok,
            "valid",
            &[],
        )];
        let value: serde_json::Value =
            serde_json::from_str(&doctor_json(Some("a"), &checks)).unwrap();
        assert_eq!(at(&value, "/checks/0/advice"), &serde_json::json!([]));
        assert_eq!(at(&value, "/checks/0/evidence"), &serde_json::json!([]));
    }

    #[test]
    fn rpt_03_doctor_escapes() {
        use crate::doctor::Status;
        let mut check = doctor_check(
            "readme",
            "README",
            Status::Ok,
            "README (README.m\td, a\u{202e}b)",
            &["line\u{1b}[31m"],
        );
        check.evidence = vec![path("README.m\td"), path("a\u{202e}b")];
        let checks = [check];
        let text = doctor_text(Some("acme"), &checks);
        assert!(
            text.contains("README (README.m\\td, a\\u{202e}b)"),
            "{text}"
        );
        assert!(text.contains("line\\u{1b}[31m"), "{text}");
        let json = doctor_json(Some("acme"), &checks);
        assert!(
            !json
                .chars()
                .any(|c| c != '\n' && crate::text::needs_escape(c)),
            "{json}"
        );
        let value: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(at(&value, "/checks/0/evidence/0"), "README.m\td");
        assert_eq!(at(&value, "/checks/0/evidence/1"), "a\u{202e}b");
        assert_eq!(at(&value, "/checks/0/advice/0"), "line\u{1b}[31m");
    }

    #[test]
    fn dr_03_write_says_whether_the_reader_closed() {
        struct Closed;
        impl Write for Closed {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Err(io::ErrorKind::BrokenPipe.into())
            }
        }
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::StorageFull.into())
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        assert!(matches!(write_complete(&mut Vec::new(), "x"), Ok(true)));
        assert!(matches!(write_complete(&mut Closed, "x"), Ok(false)));
        assert!(matches!(
            write_complete(&mut Full, "x"),
            Err(Error::Output(_))
        ));
    }

    #[test]
    fn chk_04_gap_lines_are_raw() {
        let detection = analyze(&Listing {
            gaps: vec![
                Gap {
                    kind: GapKind::Unreadable,
                    path: path("se\tcret"),
                },
                Gap {
                    kind: GapKind::EntryLimit,
                    path: path(".github/workflows"),
                },
            ],
            ..Listing::default()
        });
        assert_eq!(
            gap_lines(&detection),
            [
                "stopped at 1,000 entries in: .github/workflows",
                "could not read: se\tcret",
            ]
        );
    }
}
