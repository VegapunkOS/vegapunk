//! Detection: which technologies a project uses and whether it is a monorepo
//! (Spec 001, plan D-06 and D-07).
//!
//! This module does no I/O. `files::walk` lists the markers; [`analyze`]
//! classifies them. The rules and the marker table are documented in
//! `docs/project.md`, and a test keeps the two in step.

use std::cmp::Ordering;
use std::collections::{BTreeMap, BTreeSet};

/// A path relative to the project directory, as the raw bytes the
/// filesystem returned, with components joined by `/`. The project
/// directory itself is `.`.
///
/// Paths sort by their bytes, except that `.` comes first (plan D-11).
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct RelPath(Vec<u8>);

impl RelPath {
    /// The project directory, `.`.
    #[must_use]
    pub fn root() -> Self {
        Self(b".".to_vec())
    }

    /// A path from its bytes, components joined by `/`.
    #[must_use]
    pub const fn from_bytes(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// The raw bytes.
    #[must_use]
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// True for the project directory itself.
    #[must_use]
    pub fn is_root(&self) -> bool {
        self.0 == b"."
    }

    /// True when a component starts with `.`, as `.github/workflows` does
    /// (001-DET-01). The project directory itself has no hidden component.
    #[must_use]
    pub fn has_hidden_component(&self) -> bool {
        !self.is_root()
            && self
                .0
                .split(|&byte| byte == b'/')
                .any(|component| component.starts_with(b"."))
    }

    /// The directory that contains this path; `.` for a top-level entry.
    #[must_use]
    pub fn parent(&self) -> Self {
        match self.0.iter().rposition(|&byte| byte == b'/') {
            Some(end) => Self(self.0.get(..end).unwrap_or_default().to_vec()),
            None => Self::root(),
        }
    }

    /// The last component.
    #[must_use]
    pub fn file_name(&self) -> &[u8] {
        self.0
            .rsplit(|&byte| byte == b'/')
            .next()
            .unwrap_or(&self.0)
    }

    /// The path for people to read. Bytes that are not valid UTF-8 become
    /// U+FFFD (001-FS-02). Control characters are not escaped here.
    #[must_use]
    pub fn display(&self) -> String {
        String::from_utf8_lossy(&self.0).into_owned()
    }
}

impl Ord for RelPath {
    fn cmp(&self, other: &Self) -> Ordering {
        match (self.is_root(), other.is_root()) {
            (true, true) => Ordering::Equal,
            (true, false) => Ordering::Less,
            (false, true) => Ordering::Greater,
            (false, false) => self.0.cmp(&other.0),
        }
    }
}

impl PartialOrd for RelPath {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

/// Why detection is incomplete, in the order reports list them (plan D-11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GapKind {
    /// The entry limit was reached while listing this directory.
    EntryLimit,
    /// This directory could not be listed completely.
    Unreadable,
    /// This root file is larger than the read limit.
    TooLarge,
    /// This root file could not be parsed.
    Unparsable,
}

impl GapKind {
    /// The value used in JSON reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EntryLimit => "entry_limit",
            Self::Unreadable => "unreadable",
            Self::TooLarge => "too_large",
            Self::Unparsable => "unparsable",
        }
    }
}

/// Something that could hide a project marker or a workspace declaration
/// (001-DET-05).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Gap {
    /// What happened.
    pub kind: GapKind,
    /// Where.
    pub path: RelPath,
}

/// A root file whose contents can declare a workspace.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RootFile {
    /// `Cargo.toml`.
    CargoToml,
    /// `package.json`.
    PackageJson,
}

impl RootFile {
    /// The file name.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::CargoToml => "Cargo.toml",
            Self::PackageJson => "package.json",
        }
    }
}

/// What the walk learned of `.git/HEAD` (Spec 003, plan D-02).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum HeadFile {
    /// No `HEAD` regular file was listed in a `.git` directory.
    #[default]
    NotRead,
    /// `HEAD` was listed but failed a check, could not be read, or was too large.
    Unusable,
    /// The bytes of `HEAD`, within the size limit.
    Read(Vec<u8>),
}

/// What the walk found: the input of [`analyze`] and of
/// [`crate::discover::findings`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Listing {
    /// Regular files whose name is a marker, in any order.
    pub markers: Vec<RelPath>,
    /// Contents of a root `Cargo.toml` or `package.json` read within the size limit.
    pub root_files: Vec<(RootFile, Vec<u8>)>,
    /// Gaps found by the walk.
    pub gaps: Vec<Gap>,
    /// Entries that match a discovery marker, in walk order (Spec 003).
    pub discovered: Vec<(RelPath, crate::discover::Entry)>,
    /// What `.git/HEAD` held, if the walk read it (003-VCS-02).
    pub head: HeadFile,
    /// The excluded directories the walk met and would otherwise have
    /// entered or taken as evidence, in walk order (005-DET-01).
    pub excluded: Vec<RelPath>,
}

/// One technology of a component, with the files that prove it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Technology {
    /// The technology's name, as in the marker table.
    pub name: &'static str,
    /// The marker files, sorted.
    pub evidence: Vec<RelPath>,
}

/// A directory that contains at least one marker.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Component {
    /// The directory.
    pub path: RelPath,
    /// Its technologies, sorted by name.
    pub technologies: Vec<Technology>,
}

/// Why detection cannot decide the layout (001-DET-04).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reason {
    /// Project markers in several directories, and no workspace declaration.
    SeveralProjects,
    /// A workspace declaration, but project markers in fewer than two directories.
    DeclaredWithoutProjects,
    /// Detection is incomplete.
    Incomplete,
}

impl Reason {
    /// Why detection cannot decide, as a phrase for people.
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::SeveralProjects => {
                "projects were found in more than one directory, and no workspace file declares them"
            }
            Self::DeclaredWithoutProjects => {
                "a workspace file is present, but projects were found in fewer than two directories"
            }
            Self::Incomplete => "detection is incomplete",
        }
    }

    /// The value used in JSON reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SeveralProjects => "several_projects",
            Self::DeclaredWithoutProjects => "declared_without_projects",
            Self::Incomplete => "incomplete",
        }
    }
}

/// What detection concluded about the layout (plan D-07).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Detected {
    /// A workspace declaration and project markers in at least two directories.
    Monorepo,
    /// Complete detection, no declaration, project markers in one directory.
    Single,
    /// Complete detection, no declaration, no project markers: nothing to decide.
    NoProjects,
    /// Anything else.
    Ambiguous(Reason),
}

/// The result of detection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Detection {
    /// Components, sorted by path.
    pub components: Vec<Component>,
    /// Workspace declarations at the root, sorted.
    pub declarations: Vec<RelPath>,
    /// The evidence for the layout: the declarations for a monorepo, the
    /// project markers for a single project, and nothing otherwise.
    pub evidence: Vec<RelPath>,
    /// Gaps, sorted by kind, then path.
    pub gaps: Vec<Gap>,
    /// The layout detection settled, or why it could not.
    pub layout: Detected,
}

impl Detection {
    /// True when nothing could have hidden a marker or a declaration.
    #[must_use]
    pub fn complete(&self) -> bool {
        self.gaps.is_empty()
    }
}

/// How a marker matches a file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pattern {
    /// The exact name.
    Name(&'static str),
    /// A name that ends with `.` and this extension, and is longer than that.
    Extension(&'static str),
}

/// Whether a marker defines a component for the layout rule.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// Defines a buildable unit, such as `Cargo.toml`.
    Project,
    /// Adds a technology to its directory only.
    Technology,
}

#[derive(Debug)]
struct Marker {
    pattern: Pattern,
    technology: &'static str,
    kind: Kind,
}

const fn project(name: &'static str, technology: &'static str) -> Marker {
    Marker {
        pattern: Pattern::Name(name),
        technology,
        kind: Kind::Project,
    }
}

const fn technology(name: &'static str, technology: &'static str) -> Marker {
    Marker {
        pattern: Pattern::Name(name),
        technology,
        kind: Kind::Technology,
    }
}

const fn project_extension(extension: &'static str, technology: &'static str) -> Marker {
    Marker {
        pattern: Pattern::Extension(extension),
        technology,
        kind: Kind::Project,
    }
}

/// The marker table of plan D-06, mirrored in `docs/project.md`.
const MARKERS: &[Marker] = &[
    project("Cargo.toml", "Rust"),
    project("package.json", "Node.js"),
    project("deno.json", "Deno"),
    project("deno.jsonc", "Deno"),
    project("pyproject.toml", "Python"),
    project("setup.py", "Python"),
    project("setup.cfg", "Python"),
    project("Pipfile", "Python"),
    project("requirements.txt", "Python"),
    project("go.mod", "Go"),
    project("pom.xml", "Maven"),
    project("build.gradle", "Gradle"),
    project("build.gradle.kts", "Gradle"),
    project_extension("csproj", ".NET"),
    project_extension("fsproj", ".NET"),
    project_extension("vbproj", ".NET"),
    project_extension("sln", ".NET"),
    project("Gemfile", "Ruby"),
    project("composer.json", "PHP"),
    project("mix.exs", "Elixir"),
    project("pubspec.yaml", "Dart"),
    project("Package.swift", "Swift"),
    project("CMakeLists.txt", "CMake"),
    project("build.zig", "Zig"),
    technology("tsconfig.json", "TypeScript"),
    technology("package-lock.json", "npm"),
    technology("yarn.lock", "Yarn"),
    technology("pnpm-lock.yaml", "pnpm"),
    technology("pnpm-workspace.yaml", "pnpm"),
    technology("bun.lock", "Bun"),
    technology("bun.lockb", "Bun"),
    technology("poetry.lock", "Poetry"),
    technology("uv.lock", "uv"),
    technology("Dockerfile", "Containers"),
    technology("Containerfile", "Containers"),
    technology("compose.yaml", "Containers"),
    technology("compose.yml", "Containers"),
    technology("docker-compose.yaml", "Containers"),
    technology("docker-compose.yml", "Containers"),
    Marker {
        pattern: Pattern::Extension("tf"),
        technology: "Terraform",
        kind: Kind::Technology,
    },
    technology("Chart.yaml", "Helm"),
    technology("nx.json", "Nx"),
    technology("turbo.json", "Turborepo"),
    technology("lerna.json", "Lerna"),
    technology("rush.json", "Rush"),
    technology("go.work", "Go"),
    technology("MODULE.bazel", "Bazel"),
    technology("WORKSPACE", "Bazel"),
    technology("WORKSPACE.bazel", "Bazel"),
];

/// Root files that declare a workspace by their presence alone (plan D-06).
const DECLARED_BY_PRESENCE: &[&[u8]] = &[
    b"pnpm-workspace.yaml",
    b"go.work",
    b"lerna.json",
    b"rush.json",
];

impl Pattern {
    fn matches(self, file_name: &[u8]) -> bool {
        match self {
            Self::Name(name) => file_name == name.as_bytes(),
            Self::Extension(extension) => file_name
                .strip_suffix(extension.as_bytes())
                .and_then(|rest| rest.strip_suffix(b"."))
                .is_some_and(|stem| !stem.is_empty()),
        }
    }
}

fn find(file_name: &[u8]) -> Option<&'static Marker> {
    MARKERS
        .iter()
        .find(|marker| marker.pattern.matches(file_name))
}

/// Whether a root file declares a workspace (plan D-06): `None` if it cannot
/// be parsed.
fn declares(file: RootFile, contents: &[u8]) -> Option<bool> {
    let has_string = |values: Option<&Vec<serde_json::Value>>| {
        values.is_some_and(|values| values.iter().any(serde_json::Value::is_string))
    };
    match file {
        RootFile::CargoToml => {
            let table: toml::Table = toml::from_str(std::str::from_utf8(contents).ok()?).ok()?;
            Some(
                table
                    .get("workspace")
                    .and_then(toml::Value::as_table)
                    .and_then(|workspace| workspace.get("members"))
                    .and_then(toml::Value::as_array)
                    .is_some_and(|members| members.iter().any(toml::Value::is_str)),
            )
        }
        RootFile::PackageJson => {
            // `serde_json` keeps the last of duplicate keys, as npm does.
            let package: serde_json::Value = serde_json::from_slice(contents).ok()?;
            Some(match package.get("workspaces") {
                Some(serde_json::Value::Array(globs)) => has_string(Some(globs)),
                Some(serde_json::Value::Object(workspaces)) => has_string(
                    workspaces
                        .get("packages")
                        .and_then(serde_json::Value::as_array),
                ),
                _ => false,
            })
        }
    }
}

/// True if a file with this exact name is a marker (001-DET-02).
#[must_use]
pub fn is_marker(file_name: &[u8]) -> bool {
    find(file_name).is_some()
}

/// True if a file with this name is a marker only through a pattern, such
/// as `main.tf` through `*.tf`. Reports shorten such evidence, which can run
/// to many files (plan D-06).
#[must_use]
pub fn is_pattern_marker(file_name: &[u8]) -> bool {
    find(file_name).is_some_and(|marker| matches!(marker.pattern, Pattern::Extension(_)))
}

/// Classifies a listing (001-DET-03, 001-DET-04).
#[must_use]
pub fn analyze(listing: &Listing) -> Detection {
    let mut gaps: BTreeSet<Gap> = listing.gaps.iter().cloned().collect();
    let mut declarations = BTreeSet::new();
    let mut technologies: BTreeMap<RelPath, BTreeMap<&'static str, BTreeSet<RelPath>>> =
        BTreeMap::new();
    let mut project_markers: BTreeMap<RelPath, BTreeSet<RelPath>> = BTreeMap::new();

    for path in &listing.markers {
        let Some(marker) = find(path.file_name()) else {
            continue;
        };
        let directory = path.parent();
        if directory.is_root() && DECLARED_BY_PRESENCE.contains(&path.file_name()) {
            declarations.insert(path.clone());
        }
        if marker.kind == Kind::Project {
            project_markers
                .entry(directory.clone())
                .or_default()
                .insert(path.clone());
        }
        technologies
            .entry(directory)
            .or_default()
            .entry(marker.technology)
            .or_default()
            .insert(path.clone());
    }

    for (file, contents) in &listing.root_files {
        let path = RelPath::from_bytes(file.name().as_bytes().to_vec());
        match declares(*file, contents) {
            Some(true) => {
                declarations.insert(path);
            }
            Some(false) => {}
            None => {
                gaps.insert(Gap {
                    kind: GapKind::Unparsable,
                    path,
                });
            }
        }
    }

    let declared = !declarations.is_empty();
    // A discovery gap, in a listed hidden directory, can hide no project
    // marker or declaration, so the layout ignores it (003-DET-01).
    let complete = gaps.iter().all(|gap| gap.path.has_hidden_component());
    let (layout, evidence) = match project_markers.len() {
        2.. if declared => (Detected::Monorepo, declarations.iter().cloned().collect()),
        _ if !complete => (Detected::Ambiguous(Reason::Incomplete), Vec::new()),
        _ if declared => (
            Detected::Ambiguous(Reason::DeclaredWithoutProjects),
            Vec::new(),
        ),
        0 => (Detected::NoProjects, Vec::new()),
        1 => (
            Detected::Single,
            project_markers.into_values().flatten().collect(),
        ),
        _ => (Detected::Ambiguous(Reason::SeveralProjects), Vec::new()),
    };

    Detection {
        components: technologies
            .into_iter()
            .map(|(path, technologies)| Component {
                path,
                technologies: technologies
                    .into_iter()
                    .map(|(name, evidence)| Technology {
                        name,
                        evidence: evidence.into_iter().collect(),
                    })
                    .collect(),
            })
            .collect(),
        declarations: declarations.into_iter().collect(),
        evidence,
        gaps: gaps.into_iter().collect(),
        layout,
    }
}

/// Directory names that suggest an example, a test fixture, or vendored code,
/// in lowercase and sorted (004-SUG-01). Names detection never enters, such
/// as `vendor`, are left out. `docs/project.md` lists them.
pub const SUGGESTED_NAMES: [&str; 14] = [
    "__fixtures__",
    "__tests__",
    "demo",
    "demos",
    "example",
    "examples",
    "fixture",
    "fixtures",
    "sample",
    "samples",
    "test",
    "testdata",
    "tests",
    "third_party",
];

/// The excludable directories: every component directory other than `.`
/// whose path is valid UTF-8 and follows the exclusion rules (002-CFG-02),
/// so that it can be given to `--exclude` as it is (004-INT-04). Components
/// are sorted, so the result is too.
#[must_use]
pub fn excludable(components: &[Component]) -> Vec<&str> {
    components
        .iter()
        .filter(|component| !component.path.is_root())
        .filter_map(|component| std::str::from_utf8(component.path.as_bytes()).ok())
        .filter(|path| crate::manifest::validate_exclude(path).is_ok())
        .collect()
}

/// The suggested exclusions: every excludable directory with a path component
/// equal to one of [`SUGGESTED_NAMES`], ignoring ASCII case (004-SUG-01).
/// From the path alone, and sorted.
#[must_use]
pub fn suggested(components: &[Component]) -> Vec<&str> {
    excludable(components)
        .into_iter()
        .filter(|path| {
            path.split('/').any(|part| {
                SUGGESTED_NAMES
                    .iter()
                    .any(|name| part.eq_ignore_ascii_case(name))
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn path(text: &str) -> RelPath {
        RelPath::from_bytes(text.as_bytes().to_vec())
    }

    fn paths(texts: &[&str]) -> Vec<RelPath> {
        texts.iter().map(|text| path(text)).collect()
    }

    fn listing(markers: &[&str]) -> Listing {
        Listing {
            markers: paths(markers),
            ..Listing::default()
        }
    }

    fn with_root_file(mut listing: Listing, file: RootFile, contents: &str) -> Listing {
        listing
            .root_files
            .push((file, contents.as_bytes().to_vec()));
        listing
    }

    fn layout(markers: &[&str]) -> Detected {
        analyze(&listing(markers)).layout
    }

    fn components(paths: &[&[u8]]) -> Vec<Component> {
        paths
            .iter()
            .map(|bytes| Component {
                path: RelPath::from_bytes(bytes.to_vec()),
                technologies: Vec::new(),
            })
            .collect()
    }

    #[test]
    fn sug_01_suggested_by_path_component() {
        let components = components(&[
            b".",
            b"Tests/Fixtures/app",
            b"examples-extra",
            b"packages/demo",
            b"src",
            b"third_party/lib",
            b"vendor/lib",
            b"web/__TESTS__/unit",
            b"x/test",
            "\u{130}tests".as_bytes(),
        ]);
        assert_eq!(
            suggested(&components),
            [
                "Tests/Fixtures/app",
                "packages/demo",
                "third_party/lib",
                "web/__TESTS__/unit",
                "x/test"
            ]
        );
    }

    #[test]
    fn s004_doc_01_suggested_names_match_docs() {
        let doc = include_str!("../docs/project.md");
        let section = doc
            .split_once("\n### Suggested exclusions\n")
            .map(|(_, rest)| rest)
            .unwrap_or_default();
        let names: Vec<&str> = section
            .lines()
            .find(|line| line.starts_with('`'))
            .unwrap_or_default()
            .split(", ")
            .map(|name| name.trim_matches('`'))
            .collect();
        assert_eq!(names, SUGGESTED_NAMES);
    }

    #[test]
    fn int_04_excludable_directories() {
        let long = format!("tests/{}", "x".repeat(250));
        let components = components(&[
            b".",
            b"api",
            b"ex\tamples/demo",
            b"examples/demo",
            "tests/a\u{202e}b".as_bytes(),
            long.as_bytes(),
            b"tests/\xff",
            b"web",
        ]);
        assert_eq!(excludable(&components), ["api", "examples/demo", "web"]);
        assert_eq!(suggested(&components), ["examples/demo"]);
        let shorter = format!("tests/{}", "x".repeat(249));
        assert_eq!(
            excludable(&self::components(&[shorter.as_bytes()])),
            [shorter.as_str()]
        );
    }

    #[test]
    fn sug_01_names_are_sorted_lowercase_and_unique() {
        assert!(SUGGESTED_NAMES.is_sorted());
        assert!(
            SUGGESTED_NAMES
                .windows(2)
                .all(|pair| pair.first() != pair.get(1))
        );
        assert!(
            SUGGESTED_NAMES
                .iter()
                .all(|name| name.bytes().all(|byte| !byte.is_ascii_uppercase()))
        );
        // A directory detection never enters is never a component.
        for name in SUGGESTED_NAMES {
            assert!(!crate::files::SKIPPED.contains(&name.as_bytes()), "{name}");
        }
    }

    fn gap(kind: GapKind, at: &str) -> Gap {
        Gap {
            kind,
            path: path(at),
        }
    }

    #[test]
    fn det_02_pattern_markers_are_told_apart() {
        assert!(is_pattern_marker(b"main.tf"));
        assert!(is_pattern_marker(b"App.sln"));
        assert!(!is_pattern_marker(b"Dockerfile"));
        assert!(!is_pattern_marker(b"README.md"));
    }

    #[test]
    fn det_02_markers_match_exact_names() {
        assert!(is_marker(b"Cargo.toml"));
        assert!(!is_marker(b"cargo.toml"));
        assert!(!is_marker(b"Cargo.toml.bak"));
        assert!(is_marker(b"main.tf"));
        assert!(is_marker(b"App.csproj"));
        assert!(!is_marker(b".tf"));
        assert!(!is_marker(b"README.md"));
    }

    /// The marker tables of `docs/project.md`, as (marker, technology, project?).
    fn documented_markers() -> BTreeSet<(String, String, bool)> {
        let document = include_str!("../docs/project.md");
        let mut markers = BTreeSet::new();
        let mut section = None;
        for line in document.lines() {
            if line.starts_with('#') {
                section = match line {
                    "### Project markers" => Some(true),
                    "### Technology markers" => Some(false),
                    _ => None,
                };
            } else if let (Some(project), Some(row)) = (section, line.strip_prefix("| `")) {
                let mut cells = row.split(" | ");
                let names = cells.next().unwrap_or_default();
                let technology = cells.next().unwrap_or_default().trim_end_matches(" |");
                for name in names.split(", ") {
                    let name = name.trim_matches('`');
                    markers.insert((name.to_owned(), technology.to_owned(), project));
                }
            }
        }
        markers
    }

    #[test]
    fn det_02_marker_table_matches_docs() {
        let code: BTreeSet<(String, String, bool)> = MARKERS
            .iter()
            .map(|marker| {
                let name = match marker.pattern {
                    Pattern::Name(name) => name.to_owned(),
                    Pattern::Extension(extension) => format!("*.{extension}"),
                };
                (
                    name,
                    marker.technology.to_owned(),
                    marker.kind == Kind::Project,
                )
            })
            .collect();
        assert!(!code.is_empty());
        assert_eq!(code, documented_markers());
    }

    #[test]
    fn det_03_components_list_technologies_with_evidence() {
        let detection = analyze(&listing(&[
            "apps/web/tsconfig.json",
            "apps/web/package.json",
        ]));
        assert_eq!(
            detection.components,
            vec![Component {
                path: path("apps/web"),
                technologies: vec![
                    Technology {
                        name: "Node.js",
                        evidence: paths(&["apps/web/package.json"]),
                    },
                    Technology {
                        name: "TypeScript",
                        evidence: paths(&["apps/web/tsconfig.json"]),
                    },
                ],
            }]
        );
    }

    #[test]
    fn det_03_same_technology_merges_evidence() {
        let detection = analyze(&listing(&["go.work", "go.mod", "infra/b.tf", "infra/a.tf"]));
        let technologies: Vec<_> = detection
            .components
            .iter()
            .flat_map(|component| component.technologies.clone())
            .collect();
        assert_eq!(
            technologies,
            vec![
                Technology {
                    name: "Go",
                    evidence: paths(&["go.mod", "go.work"]),
                },
                Technology {
                    name: "Terraform",
                    evidence: paths(&["infra/a.tf", "infra/b.tf"]),
                },
            ]
        );
    }

    #[test]
    fn det_04_declaration_and_two_project_dirs_is_monorepo() {
        let detection = analyze(&listing(&[
            "pnpm-workspace.yaml",
            "package.json",
            "packages/a/package.json",
        ]));
        assert_eq!(detection.layout, Detected::Monorepo);
        assert_eq!(detection.evidence, paths(&["pnpm-workspace.yaml"]));
    }

    #[test]
    fn det_04_declaration_with_one_project_dir_is_ambiguous() {
        assert_eq!(
            layout(&["pnpm-workspace.yaml", "package.json"]),
            Detected::Ambiguous(Reason::DeclaredWithoutProjects)
        );
        assert_eq!(
            layout(&["go.work"]),
            Detected::Ambiguous(Reason::DeclaredWithoutProjects)
        );
    }

    #[test]
    fn det_04_one_project_dir_is_single() {
        let detection = analyze(&listing(&["Cargo.toml", "Dockerfile", "deploy/Chart.yaml"]));
        assert_eq!(detection.layout, Detected::Single);
        assert_eq!(detection.evidence, paths(&["Cargo.toml"]));
    }

    #[test]
    fn det_04_no_project_markers_is_no_projects() {
        assert_eq!(layout(&[]), Detected::NoProjects);
        assert_eq!(
            layout(&["Dockerfile", "infra/main.tf"]),
            Detected::NoProjects
        );
    }

    #[test]
    fn det_04_two_project_dirs_without_declaration_is_ambiguous() {
        assert_eq!(
            layout(&["pyproject.toml", "frontend/package.json"]),
            Detected::Ambiguous(Reason::SeveralProjects)
        );
        // Nx, Turborepo, and Bazel are technologies, not declarations.
        assert_eq!(
            layout(&[
                "nx.json",
                "turbo.json",
                "MODULE.bazel",
                "a/package.json",
                "b/package.json"
            ]),
            Detected::Ambiguous(Reason::SeveralProjects)
        );
    }

    #[test]
    fn det_04_incomplete_without_monorepo_is_ambiguous() {
        let mut incomplete = listing(&["Cargo.toml"]);
        incomplete.gaps.push(gap(GapKind::Unreadable, "secret"));
        assert_eq!(
            analyze(&incomplete).layout,
            Detected::Ambiguous(Reason::Incomplete)
        );

        let mut empty = Listing::default();
        empty.gaps.push(gap(GapKind::EntryLimit, "."));
        assert_eq!(
            analyze(&empty).layout,
            Detected::Ambiguous(Reason::Incomplete)
        );

        let mut declared = listing(&["lerna.json", "a/package.json", "b/package.json"]);
        declared.gaps.push(gap(GapKind::Unreadable, "c"));
        assert_eq!(analyze(&declared).layout, Detected::Monorepo);

        let mut declared_alone = listing(&["lerna.json", "a/package.json"]);
        declared_alone.gaps.push(gap(GapKind::Unreadable, "c"));
        assert_eq!(
            analyze(&declared_alone).layout,
            Detected::Ambiguous(Reason::Incomplete)
        );
    }

    fn cargo_declares(contents: &str) -> bool {
        let listing = with_root_file(
            listing(&["Cargo.toml", "crates/a/Cargo.toml"]),
            RootFile::CargoToml,
            contents,
        );
        analyze(&listing).declarations == paths(&["Cargo.toml"])
    }

    #[test]
    fn det_04_cargo_workspace_rules() {
        assert!(cargo_declares("[workspace]\nmembers = [\"crates/a\"]\n"));
        assert!(cargo_declares(
            "[workspace]\nmembers = [42, \"crates/*\"]\n"
        ));
        assert!(!cargo_declares("[workspace]\n"));
        assert!(!cargo_declares("[workspace]\nmembers = []\n"));
        assert!(!cargo_declares("[workspace]\nmembers = [42]\n"));
        assert!(!cargo_declares("[workspace]\nmembers = \"crates/a\"\n"));
        assert!(!cargo_declares("[package]\nname = \"a\"\n"));
    }

    fn package_json_declares(contents: &str) -> bool {
        let listing = with_root_file(
            listing(&["package.json", "packages/a/package.json"]),
            RootFile::PackageJson,
            contents,
        );
        analyze(&listing).declarations == paths(&["package.json"])
    }

    #[test]
    fn det_04_package_json_workspace_rules() {
        assert!(package_json_declares(r#"{"workspaces": ["packages/*"]}"#));
        assert!(package_json_declares(
            r#"{"workspaces": {"packages": ["a"]}}"#
        ));
        assert!(!package_json_declares(r#"{"workspaces": []}"#));
        assert!(!package_json_declares(r#"{"workspaces": {}}"#));
        assert!(!package_json_declares(r#"{"workspaces": [1]}"#));
        assert!(!package_json_declares(r#"{"name": "a"}"#));
        assert!(!package_json_declares(r#"["workspaces"]"#));
        // A duplicate key counts by its last value, as in npm.
        assert!(package_json_declares(
            r#"{"workspaces": [], "workspaces": ["a"]}"#
        ));
        assert!(!package_json_declares(
            r#"{"workspaces": ["a"], "workspaces": []}"#
        ));
    }

    #[test]
    fn s003_det_01_discovery_gap_keeps_the_layout() {
        let mut found = listing(&["Cargo.toml"]);
        found.gaps = vec![
            Gap {
                kind: GapKind::Unreadable,
                path: path(".github/workflows"),
            },
            Gap {
                kind: GapKind::EntryLimit,
                path: path(".git"),
            },
        ];
        let detection = analyze(&found);
        assert_eq!(detection.layout, Detected::Single);
        assert_eq!(detection.evidence, paths(&["Cargo.toml"]));
        assert!(!detection.complete());
        assert_eq!(detection.gaps.len(), 2);
    }

    #[test]
    fn s003_det_01_layout_table_is_unchanged() {
        // Spec 001's precedence: a declaration and two project directories
        // are a monorepo even when the walk stopped at the limit.
        let mut limit = listing(&["pnpm-workspace.yaml", "a/package.json", "b/package.json"]);
        limit.gaps.push(Gap {
            kind: GapKind::EntryLimit,
            path: path("c"),
        });
        assert_eq!(analyze(&limit).layout, Detected::Monorepo);
        // Any other gap still makes the layout undecided.
        for gap_path in ["secret", "Cargo.toml"] {
            let mut unreadable = listing(&["Cargo.toml"]);
            unreadable.gaps.push(Gap {
                kind: GapKind::Unreadable,
                path: path(gap_path),
            });
            assert_eq!(
                analyze(&unreadable).layout,
                Detected::Ambiguous(Reason::Incomplete),
                "{gap_path}"
            );
        }
    }

    #[test]
    fn s003_det_01_hidden_component() {
        assert!(path(".github").has_hidden_component());
        assert!(path(".github/workflows").has_hidden_component());
        assert!(path("a/.b/c").has_hidden_component());
        assert!(!path(".").has_hidden_component());
        assert!(!path("docs/adr").has_hidden_component());
        assert!(!path("a.b/c").has_hidden_component());
    }

    #[test]
    fn det_05_unparsable_root_file_is_a_gap() {
        for (file, contents) in [
            (RootFile::CargoToml, "[[[".as_bytes()),
            (RootFile::PackageJson, b"{".as_slice()),
            (RootFile::PackageJson, b"{\"a\": \"\xff\"}".as_slice()),
        ] {
            let mut listing = listing(&[file.name()]);
            listing.root_files.push((file, contents.to_vec()));
            let detection = analyze(&listing);
            assert_eq!(detection.gaps, vec![gap(GapKind::Unparsable, file.name())]);
            assert_eq!(detection.components.len(), 1, "{file:?}");
            assert_eq!(detection.layout, Detected::Ambiguous(Reason::Incomplete));
        }
    }

    #[test]
    fn det_05_gaps_are_sorted_by_kind_then_path() {
        let mut listing = listing(&[]);
        listing.gaps = vec![
            gap(GapKind::TooLarge, "package.json"),
            gap(GapKind::Unreadable, "z"),
            gap(GapKind::Unreadable, "a"),
            gap(GapKind::EntryLimit, "big"),
        ];
        assert_eq!(
            analyze(&listing).gaps,
            vec![
                gap(GapKind::EntryLimit, "big"),
                gap(GapKind::Unreadable, "a"),
                gap(GapKind::Unreadable, "z"),
                gap(GapKind::TooLarge, "package.json"),
            ]
        );
    }

    #[test]
    fn det_06_layout_evidence_lists_every_declaration_sorted() {
        let detection = analyze(&listing(&[
            "pnpm-workspace.yaml",
            "lerna.json",
            "a/package.json",
            "b/package.json",
        ]));
        assert_eq!(detection.layout, Detected::Monorepo);
        assert_eq!(
            detection.evidence,
            paths(&["lerna.json", "pnpm-workspace.yaml"])
        );
    }

    #[test]
    fn det_06_paths_compare_with_the_root_first() {
        assert!(RelPath::root() < path("-x"));
        assert!(path("-x") > RelPath::root());
        assert!(path("a") < path("b"));
        assert_eq!(
            RelPath::root().partial_cmp(&RelPath::root()),
            Some(Ordering::Equal)
        );
    }

    #[test]
    fn det_06_root_component_sorts_first() {
        let detection = analyze(&listing(&["-x/Cargo.toml", "Cargo.toml", "B/go.mod"]));
        let order: Vec<_> = detection
            .components
            .iter()
            .map(|c| c.path.clone())
            .collect();
        assert_eq!(order, paths(&[".", "-x", "B"]));
    }

    #[test]
    fn det_06_parent_and_file_name() {
        assert_eq!(path("a/b/Cargo.toml").parent(), path("a/b"));
        assert_eq!(path("Cargo.toml").parent(), RelPath::root());
        assert_eq!(path("a/b/Cargo.toml").file_name(), b"Cargo.toml");
        assert_eq!(path("Cargo.toml").file_name(), b"Cargo.toml");
    }

    const POOL: &[&str] = &[
        "Cargo.toml",
        "package.json",
        "pnpm-workspace.yaml",
        "lerna.json",
        "a/package.json",
        "a/tsconfig.json",
        "b/go.mod",
        "b/go.work",
        "x/main.tf",
        "x/vars.tf",
        "-x/Cargo.toml",
        "Dockerfile",
    ];

    proptest! {
        #[test]
        fn det_06_order_of_the_listing_does_not_matter(
            chosen in prop::sample::subsequence(POOL.to_vec(), 0..=POOL.len()).prop_shuffle(),
            gaps in prop::sample::subsequence(vec!["d", "c", "e"], 0..=3).prop_shuffle(),
        ) {
            let mut shuffled = listing(&chosen);
            shuffled.gaps = gaps.iter().map(|at| gap(GapKind::Unreadable, at)).collect();
            let mut sorted = shuffled.clone();
            sorted.markers.sort();
            sorted.gaps.sort();
            prop_assert_eq!(analyze(&shuffled), analyze(&sorted));
        }
    }
}
