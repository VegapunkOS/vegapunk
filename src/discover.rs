//! Repository discovery: what a repository has around its code (Spec 003,
//! plan D-01, D-03, and D-04; ADR-006).
//!
//! This module does no I/O. `files::walk` lists the entries that match a
//! discovery marker and reads `.git/HEAD`; [`findings`] groups them. The
//! marker table is documented in `docs/project.md`, and a test keeps the two
//! in step.

use std::collections::{BTreeMap, BTreeSet};

use crate::detect::{HeadFile, Listing, RelPath};

/// A group of findings, in the order reports show them (003-DIS-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Category {
    /// Git, Mercurial, Subversion, Jujutsu.
    VersionControl,
    /// Continuous integration services.
    Ci,
    /// Configuration files of test tools.
    TestConfiguration,
    /// Formatters, linters, and hooks.
    CodeQuality,
    /// Files written for coding agents.
    AgentInstructions,
    /// Project documents and decision records.
    Documents,
}

impl Category {
    /// Every category, in report order.
    pub const ALL: [Self; 6] = [
        Self::VersionControl,
        Self::Ci,
        Self::TestConfiguration,
        Self::CodeQuality,
        Self::AgentInstructions,
        Self::Documents,
    ];

    /// The label of the text report.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::VersionControl => "Version control",
            Self::Ci => "CI",
            Self::TestConfiguration => "Test configuration",
            Self::CodeQuality => "Code quality",
            Self::AgentInstructions => "Agent instructions",
            Self::Documents => "Documents",
        }
    }

    /// The label inside a sentence, as in the `Not found:` row.
    #[must_use]
    pub const fn lowercase(self) -> &'static str {
        match self {
            Self::VersionControl => "version control",
            Self::Ci => "CI",
            Self::TestConfiguration => "test configuration",
            Self::CodeQuality => "code quality",
            Self::AgentInstructions => "agent instructions",
            Self::Documents => "documents",
        }
    }

    /// The key of the JSON report.
    #[must_use]
    pub const fn key(self) -> &'static str {
        match self {
            Self::VersionControl => "version_control",
            Self::Ci => "ci",
            Self::TestConfiguration => "test_configuration",
            Self::CodeQuality => "code_quality",
            Self::AgentInstructions => "agent_instructions",
            Self::Documents => "documents",
        }
    }
}

/// The type of entry a marker needs (003-DIS-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Entry {
    /// A regular file.
    File,
    /// A directory.
    Directory,
}

/// The hidden directories the walk lists, at exactly these paths
/// (003-DIS-05).
pub const LISTED_HIDDEN: [&str; 7] = [
    ".git",
    ".github",
    ".github/workflows",
    ".circleci",
    ".buildkite",
    ".cursor",
    ".claude",
];

/// The extensions a configuration file may have (plan D-01).
const CONFIG_EXTENSIONS: [&str; 12] = [
    "js", "cjs", "mjs", "ts", "cts", "mts", "json", "jsonc", "json5", "yaml", "yml", "toml",
];

/// How a marker matches a file name (plan D-01).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pattern {
    /// The exact name.
    Name(&'static str),
    /// A non-empty stem, a dot, and this extension.
    Extension(&'static str),
    /// This stem, a dot, and one of [`CONFIG_EXTENSIONS`].
    Config(&'static str),
    /// This stem alone, or with a dot and an extension that has no dot.
    Stem(&'static str),
    /// This prefix and at least one more byte, none of them a dot.
    Prefix(&'static str),
}

/// Where a marker may appear (003-DIS-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Place {
    /// Any directory the walk enters that has no hidden component.
    Anywhere,
    /// Exactly these directories; `.` is the project directory.
    In(&'static [&'static str]),
}

/// One row of the discovery tables.
#[derive(Debug)]
pub struct Marker {
    pattern: Pattern,
    entry: Entry,
    place: Place,
    /// The finding's category.
    pub category: Category,
    /// The finding's name.
    pub name: &'static str,
}

/// The name of Git's finding, the only one with a head.
pub const GIT: &str = "Git";

const ROOT: &[&str] = &["."];
const DOCUMENT_PLACES: &[&str] = &[".", ".github", "docs"];

const fn file(pattern: Pattern, place: Place, category: Category, name: &'static str) -> Marker {
    Marker {
        pattern,
        entry: Entry::File,
        place,
        category,
        name,
    }
}

const fn directory(
    pattern: Pattern,
    place: Place,
    category: Category,
    name: &'static str,
) -> Marker {
    Marker {
        pattern,
        entry: Entry::Directory,
        place,
        category,
        name,
    }
}

const fn anywhere(pattern: Pattern, category: Category, name: &'static str) -> Marker {
    file(pattern, Place::Anywhere, category, name)
}

use Category::{AgentInstructions, Ci, CodeQuality, Documents, TestConfiguration, VersionControl};
use Pattern::{Config, Extension, Name, Prefix, Stem};

/// The discovery tables of plan D-01, mirrored in `docs/project.md`.
const MARKERS: &[Marker] = &[
    // Version control.
    directory(Name(".git"), Place::In(ROOT), VersionControl, GIT),
    file(Name(".git"), Place::In(ROOT), VersionControl, GIT),
    directory(Name(".hg"), Place::In(ROOT), VersionControl, "Mercurial"),
    directory(Name(".svn"), Place::In(ROOT), VersionControl, "Subversion"),
    directory(Name(".jj"), Place::In(ROOT), VersionControl, "Jujutsu"),
    // CI.
    file(
        Extension("yml"),
        Place::In(&[".github/workflows"]),
        Ci,
        "GitHub Actions",
    ),
    file(
        Extension("yaml"),
        Place::In(&[".github/workflows"]),
        Ci,
        "GitHub Actions",
    ),
    file(Name(".gitlab-ci.yml"), Place::In(ROOT), Ci, "GitLab CI"),
    file(
        Name("azure-pipelines.yml"),
        Place::In(ROOT),
        Ci,
        "Azure Pipelines",
    ),
    file(
        Name("bitbucket-pipelines.yml"),
        Place::In(ROOT),
        Ci,
        "Bitbucket Pipelines",
    ),
    file(Name("Jenkinsfile"), Place::In(ROOT), Ci, "Jenkins"),
    file(Name(".travis.yml"), Place::In(ROOT), Ci, "Travis CI"),
    file(
        Name("config.yml"),
        Place::In(&[".circleci"]),
        Ci,
        "CircleCI",
    ),
    file(
        Name("pipeline.yml"),
        Place::In(&[".buildkite"]),
        Ci,
        "Buildkite",
    ),
    file(
        Name("pipeline.yaml"),
        Place::In(&[".buildkite"]),
        Ci,
        "Buildkite",
    ),
    // Test configuration.
    anywhere(Config("jest.config"), TestConfiguration, "Jest"),
    anywhere(Config("vitest.config"), TestConfiguration, "Vitest"),
    anywhere(Config("playwright.config"), TestConfiguration, "Playwright"),
    anywhere(Config("cypress.config"), TestConfiguration, "Cypress"),
    anywhere(Name("cypress.json"), TestConfiguration, "Cypress"),
    anywhere(Config("karma.conf"), TestConfiguration, "Karma"),
    anywhere(Config(".mocharc"), TestConfiguration, "Mocha"),
    anywhere(Name("pytest.ini"), TestConfiguration, "pytest"),
    anywhere(Name("conftest.py"), TestConfiguration, "pytest"),
    anywhere(Name("tox.ini"), TestConfiguration, "tox"),
    anywhere(Name("noxfile.py"), TestConfiguration, "Nox"),
    anywhere(Name("phpunit.xml"), TestConfiguration, "PHPUnit"),
    anywhere(Name("phpunit.xml.dist"), TestConfiguration, "PHPUnit"),
    anywhere(Name(".rspec"), TestConfiguration, "RSpec"),
    // Code quality.
    anywhere(Name(".editorconfig"), CodeQuality, "EditorConfig"),
    anywhere(Name(".prettierrc"), CodeQuality, "Prettier"),
    anywhere(Config(".prettierrc"), CodeQuality, "Prettier"),
    anywhere(Config("prettier.config"), CodeQuality, "Prettier"),
    anywhere(Config("eslint.config"), CodeQuality, "ESLint"),
    anywhere(Name(".eslintrc"), CodeQuality, "ESLint"),
    anywhere(Config(".eslintrc"), CodeQuality, "ESLint"),
    anywhere(Name("biome.json"), CodeQuality, "Biome"),
    anywhere(Name("biome.jsonc"), CodeQuality, "Biome"),
    anywhere(Name(".stylelintrc"), CodeQuality, "Stylelint"),
    anywhere(Config(".stylelintrc"), CodeQuality, "Stylelint"),
    anywhere(Config("stylelint.config"), CodeQuality, "Stylelint"),
    anywhere(Name("rustfmt.toml"), CodeQuality, "rustfmt"),
    anywhere(Name(".rustfmt.toml"), CodeQuality, "rustfmt"),
    anywhere(Name("clippy.toml"), CodeQuality, "Clippy"),
    anywhere(Name(".clippy.toml"), CodeQuality, "Clippy"),
    anywhere(Name("deny.toml"), CodeQuality, "cargo-deny"),
    anywhere(Name("ruff.toml"), CodeQuality, "Ruff"),
    anywhere(Name(".ruff.toml"), CodeQuality, "Ruff"),
    anywhere(Name(".flake8"), CodeQuality, "Flake8"),
    anywhere(Name("mypy.ini"), CodeQuality, "mypy"),
    anywhere(Name(".mypy.ini"), CodeQuality, "mypy"),
    anywhere(Name(".golangci.yml"), CodeQuality, "golangci-lint"),
    anywhere(Name(".golangci.yaml"), CodeQuality, "golangci-lint"),
    anywhere(Name(".golangci.toml"), CodeQuality, "golangci-lint"),
    anywhere(Name(".golangci.json"), CodeQuality, "golangci-lint"),
    anywhere(Name(".rubocop.yml"), CodeQuality, "RuboCop"),
    anywhere(Name(".pre-commit-config.yaml"), CodeQuality, "pre-commit"),
    anywhere(Name("lefthook.yml"), CodeQuality, "Lefthook"),
    anywhere(Name("lefthook.yaml"), CodeQuality, "Lefthook"),
    anywhere(Config("commitlint.config"), CodeQuality, "commitlint"),
    anywhere(Name(".commitlintrc"), CodeQuality, "commitlint"),
    anywhere(Config(".commitlintrc"), CodeQuality, "commitlint"),
    directory(Name(".husky"), Place::In(ROOT), CodeQuality, "Husky"),
    // Agent instructions.
    anywhere(Name("AGENTS.md"), AgentInstructions, "AGENTS.md"),
    anywhere(Name("CLAUDE.md"), AgentInstructions, "Claude Code"),
    file(
        Name("CLAUDE.md"),
        Place::In(&[".claude"]),
        AgentInstructions,
        "Claude Code",
    ),
    anywhere(Name("GEMINI.md"), AgentInstructions, "Gemini CLI"),
    file(
        Name(".cursorrules"),
        Place::In(ROOT),
        AgentInstructions,
        "Cursor",
    ),
    directory(
        Name("rules"),
        Place::In(&[".cursor"]),
        AgentInstructions,
        "Cursor",
    ),
    file(
        Name(".windsurfrules"),
        Place::In(ROOT),
        AgentInstructions,
        "Windsurf",
    ),
    file(
        Name("copilot-instructions.md"),
        Place::In(&[".github"]),
        AgentInstructions,
        "GitHub Copilot",
    ),
    // Documents, compared ignoring ASCII case (003-DIS-04).
    file(
        Stem("README"),
        Place::In(DOCUMENT_PLACES),
        Documents,
        "README",
    ),
    file(Stem("LICENSE"), Place::In(ROOT), Documents, "License"),
    file(Prefix("LICENSE-"), Place::In(ROOT), Documents, "License"),
    file(Stem("LICENCE"), Place::In(ROOT), Documents, "License"),
    file(Stem("COPYING"), Place::In(ROOT), Documents, "License"),
    file(Stem("CHANGELOG"), Place::In(ROOT), Documents, "Changelog"),
    file(
        Stem("CONTRIBUTING"),
        Place::In(DOCUMENT_PLACES),
        Documents,
        "Contributing guide",
    ),
    file(
        Stem("SECURITY"),
        Place::In(DOCUMENT_PLACES),
        Documents,
        "Security policy",
    ),
    file(
        Stem("CODE_OF_CONDUCT"),
        Place::In(DOCUMENT_PLACES),
        Documents,
        "Code of conduct",
    ),
    file(
        Name("CODEOWNERS"),
        Place::In(DOCUMENT_PLACES),
        Documents,
        "Code owners",
    ),
    directory(
        Name("adr"),
        Place::In(&[".", "docs", "doc"]),
        Documents,
        "Architecture decisions",
    ),
    directory(
        Name("decisions"),
        Place::In(&["docs", "docs/architecture"]),
        Documents,
        "Architecture decisions",
    ),
];

impl Pattern {
    /// Whether `name` matches; `fold` lowercases both sides first, for the
    /// documents category (003-DIS-04).
    fn matches(self, name: &[u8], fold: bool) -> bool {
        let fold_bytes = |bytes: &[u8]| {
            if fold {
                bytes.to_ascii_lowercase()
            } else {
                bytes.to_vec()
            }
        };
        let name = fold_bytes(name);
        // The bytes after `text` and a dot, if `name` starts with them.
        let after_dot = |text: &str| {
            name.strip_prefix(fold_bytes(text.as_bytes()).as_slice())
                .and_then(|rest| rest.strip_prefix(b"."))
        };
        match self {
            Self::Name(exact) => name == fold_bytes(exact.as_bytes()),
            Self::Extension(extension) => name
                .strip_suffix(extension.as_bytes())
                .and_then(|rest| rest.strip_suffix(b"."))
                .is_some_and(|stem| !stem.is_empty()),
            Self::Config(stem) => after_dot(stem).is_some_and(|extension| {
                CONFIG_EXTENSIONS
                    .iter()
                    .any(|known| known.as_bytes() == extension)
            }),
            Self::Stem(stem) => {
                name == fold_bytes(stem.as_bytes())
                    || after_dot(stem).is_some_and(|extension| {
                        !extension.is_empty() && !extension.contains(&b'.')
                    })
            }
            Self::Prefix(prefix) => name
                .strip_prefix(fold_bytes(prefix.as_bytes()).as_slice())
                .is_some_and(|rest| !rest.is_empty() && !rest.contains(&b'.')),
        }
    }
}

impl Place {
    fn allows(self, directory: &RelPath) -> bool {
        match self {
            Self::Anywhere => !directory.has_hidden_component(),
            Self::In(directories) => directories
                .iter()
                .any(|place| place.as_bytes() == directory.as_bytes()),
        }
    }
}

impl Marker {
    fn matches(&self, name: &[u8]) -> bool {
        self.pattern
            .matches(name, self.category == Category::Documents)
    }
}

/// The marker that an entry of type `entry`, named `name`, in `directory`
/// matches, if any (003-DIS-03, 003-DIS-04).
#[must_use]
pub fn marker(directory: &RelPath, name: &[u8], entry: Entry) -> Option<&'static Marker> {
    MARKERS.iter().find(|marker| {
        marker.entry == entry && marker.place.allows(directory) && marker.matches(name)
    })
}

/// What `.git/HEAD` says (003-VCS-02).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitHead {
    /// A valid branch name.
    Branch(String),
    /// A commit, by its hash.
    Detached,
    /// Anything else, or a `HEAD` that could not be used.
    Unknown,
    /// `.git` is a regular file, which Vegapunk does not read (003-VCS-01).
    File,
}

/// Parses the bytes of `.git/HEAD` (plan D-03).
#[must_use]
pub fn parse_head(bytes: &[u8]) -> GitHead {
    let line = bytes.strip_suffix(b"\n").unwrap_or(bytes);
    if let Some(name) = line.strip_prefix(b"ref: refs/heads/") {
        return match std::str::from_utf8(name) {
            Ok(name) if valid_branch(name) => GitHead::Branch(name.to_owned()),
            _ => GitHead::Unknown,
        };
    }
    let hexadecimal = line
        .iter()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(byte));
    if (line.len() == 40 || line.len() == 64) && hexadecimal {
        GitHead::Detached
    } else {
        GitHead::Unknown
    }
}

/// Git's rules for a branch name (`git check-ref-format --branch`), within
/// 1 to 255 bytes, and without any control character, C1 included, which
/// Git would allow (plan D-03).
fn valid_branch(name: &str) -> bool {
    let forbidden = |character: char| character.is_control() || " ~^:?*[\\".contains(character);
    (1..=255).contains(&name.len())
        && name != "@"
        && name != "HEAD"
        && !name.chars().any(forbidden)
        && !name.contains("..")
        && !name.contains("@{")
        && !name.starts_with('-')
        && !name.ends_with('.')
        && name.split('/').all(|component| {
            !component.is_empty() && !component.starts_with('.') && !component.ends_with(".lock")
        })
}

/// A fact about the repository, with the entries that prove it (003-DIS-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    /// Its category.
    pub category: Category,
    /// Its name, from the tables.
    pub name: &'static str,
    /// The entries that prove it, sorted (003-DIS-06).
    pub evidence: Vec<RelPath>,
    /// Git's head; `None` for every other finding.
    pub head: Option<GitHead>,
}

/// Groups a listing's discovery entries into findings, sorted by category,
/// then name (plan D-04).
#[must_use]
pub fn findings(listing: &Listing) -> Vec<Finding> {
    let mut groups: BTreeMap<(Category, &'static str), BTreeSet<RelPath>> = BTreeMap::new();
    let mut git_directory = false;
    for (path, entry) in &listing.discovered {
        let Some(marker) = marker(&path.parent(), path.file_name(), *entry) else {
            continue;
        };
        if marker.name == GIT && *entry == Entry::Directory {
            git_directory = true;
        }
        groups
            .entry((marker.category, marker.name))
            .or_default()
            .insert(path.clone());
    }
    let git_head = || {
        if git_directory {
            match &listing.head {
                HeadFile::Read(bytes) => parse_head(bytes),
                HeadFile::NotRead | HeadFile::Unusable => GitHead::Unknown,
            }
        } else {
            GitHead::File
        }
    };
    groups
        .into_iter()
        .map(|((category, name), evidence)| Finding {
            category,
            name,
            evidence: evidence.into_iter().collect(),
            head: (name == GIT).then(git_head),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(text: &str) -> RelPath {
        RelPath::from_bytes(text.as_bytes().to_vec())
    }

    /// The finding an entry proves, as `(category, name)`.
    fn proves(directory: &str, name: &str, entry: Entry) -> Option<(Category, &'static str)> {
        marker(&path(directory), name.as_bytes(), entry).map(|m| (m.category, m.name))
    }

    fn file_in(directory: &str, name: &str) -> Option<&'static str> {
        proves(directory, name, Entry::File).map(|(_, name)| name)
    }

    #[test]
    fn dis_03_patterns() {
        // Extension: a non-empty stem.
        assert_eq!(
            file_in(".github/workflows", "ci.yml"),
            Some("GitHub Actions")
        );
        assert_eq!(
            file_in(".github/workflows", "release.yaml"),
            Some("GitHub Actions")
        );
        assert_eq!(file_in(".github/workflows", ".yml"), None);
        assert_eq!(file_in(".github/workflows", "notes.txt"), None);
        // Config: the listed extensions only.
        for extension in CONFIG_EXTENSIONS {
            assert_eq!(
                file_in(".", &format!("jest.config.{extension}")),
                Some("Jest")
            );
        }
        for rejected in [
            "jest.config",
            "jest.config.",
            "jest.config.js.bak",
            "jest.config.exe",
            "eslint.config.js.example",
            "eslint.config.tf",
            "xjest.config.js",
        ] {
            assert_eq!(file_in(".", rejected), None, "{rejected}");
        }
        assert_eq!(file_in(".", ".prettierrc"), Some("Prettier"));
        assert_eq!(file_in(".", ".prettierrc.yaml"), Some("Prettier"));
        assert_eq!(file_in(".", ".prettierrc.bak"), None);
        // Stem: alone, or with one extension.
        assert_eq!(file_in(".", "README"), Some("README"));
        assert_eq!(file_in(".", "README.md"), Some("README"));
        assert_eq!(file_in(".", "README."), None);
        assert_eq!(file_in(".", "README.md.orig"), None);
        assert_eq!(file_in(".", "README-dev.md"), None);
        // Prefix: at least one more byte, no dot.
        assert_eq!(file_in(".", "LICENSE-MIT"), Some("License"));
        assert_eq!(file_in(".", "LICENSE-"), None);
        assert_eq!(file_in(".", "LICENSE-MIT.bak"), None);
        assert_eq!(file_in(".", "COPYING.txt"), Some("License"));
        assert_eq!(file_in(".", "LICENCE"), Some("License"));
    }

    #[test]
    fn dis_03_places_and_entry_types() {
        // Root-only markers do not match below the root.
        assert_eq!(file_in("sub", "Jenkinsfile"), None);
        assert_eq!(file_in("sub", "README.md"), None);
        assert_eq!(file_in("sub", ".gitlab-ci.yml"), None);
        assert_eq!(file_in(".github", "ci.yml"), None);
        assert_eq!(file_in("workflows", "ci.yml"), None);
        assert_eq!(file_in("sub/.github/workflows", "ci.yml"), None);
        // Anywhere markers match in walked directories, not in hidden ones.
        assert_eq!(file_in("crates/web", "eslint.config.js"), Some("ESLint"));
        assert_eq!(file_in("crates/web", "AGENTS.md"), Some("AGENTS.md"));
        assert_eq!(file_in(".github", "jest.config.js"), None);
        assert_eq!(file_in(".github/ISSUE_TEMPLATE", "AGENTS.md"), None);
        assert_eq!(file_in(".git", "AGENTS.md"), None);
        assert_eq!(file_in(".config", "jest.config.js"), None);
        // The listed places of documents and agent files.
        assert_eq!(file_in(".github", "README.md"), Some("README"));
        assert_eq!(file_in("docs", "README.md"), Some("README"));
        assert_eq!(file_in(".github", "CODEOWNERS"), Some("Code owners"));
        assert_eq!(file_in(".claude", "CLAUDE.md"), Some("Claude Code"));
        assert_eq!(
            file_in(".github", "copilot-instructions.md"),
            Some("GitHub Copilot")
        );
        assert_eq!(file_in(".circleci", "config.yml"), Some("CircleCI"));
        assert_eq!(file_in(".", "config.yml"), None);
        // Entry types.
        assert_eq!(proves("docs", "adr", Entry::File), None);
        assert_eq!(
            proves("docs", "adr", Entry::Directory),
            Some((Documents, "Architecture decisions"))
        );
        assert_eq!(proves(".", ".husky", Entry::File), None);
        assert_eq!(
            proves(".", ".husky", Entry::Directory),
            Some((CodeQuality, "Husky"))
        );
        assert_eq!(proves(".", "LICENSE", Entry::Directory), None);
        assert_eq!(proves(".cursor", "rules", Entry::File), None);
        assert_eq!(
            proves(".cursor", "rules", Entry::Directory),
            Some((AgentInstructions, "Cursor"))
        );
        assert_eq!(proves("src", ".husky", Entry::Directory), None);
        assert_eq!(
            proves("docs/architecture", "decisions", Entry::Directory),
            Some((Documents, "Architecture decisions"))
        );
        assert_eq!(proves(".", "decisions", Entry::Directory), None);
    }

    /// Names that each marker's pattern accepts, for the overlap test.
    fn samples(pattern: Pattern) -> Vec<String> {
        match pattern {
            Name(name) => vec![name.to_owned()],
            Extension(extension) => vec![format!("x.{extension}")],
            Config(stem) => CONFIG_EXTENSIONS
                .iter()
                .map(|extension| format!("{stem}.{extension}"))
                .collect(),
            Stem(stem) => vec![stem.to_owned(), format!("{stem}.md")],
            Prefix(prefix) => vec![format!("{prefix}x")],
        }
    }

    fn places(place: Place) -> Vec<&'static str> {
        match place {
            Place::Anywhere => vec![".", "src", "docs", "docs/architecture"],
            Place::In(directories) => directories.to_vec(),
        }
    }

    #[test]
    fn dis_03_no_entry_matches_two_markers() {
        for marker_row in MARKERS {
            for directory in places(marker_row.place) {
                for name in samples(marker_row.pattern) {
                    let matching: Vec<_> = MARKERS
                        .iter()
                        .filter(|other| {
                            other.entry == marker_row.entry
                                && other.place.allows(&path(directory))
                                && other.matches(name.as_bytes())
                        })
                        .map(|other| other.name)
                        .collect();
                    assert_eq!(matching.len(), 1, "{directory}/{name}: {matching:?}");
                    assert_eq!(
                        marker(&path(directory), name.as_bytes(), marker_row.entry)
                            .map(|found| found.name),
                        Some(marker_row.name),
                        "{directory}/{name}"
                    );
                }
            }
        }
    }

    #[test]
    fn dis_04_documents_ignore_ascii_case() {
        for name in [
            "readme.md",
            "Readme",
            "README.MD",
            "license.txt",
            "License-mit",
            "changelog.md",
            "codeowners",
        ] {
            assert!(file_in(".", name).is_some(), "{name}");
        }
        assert_eq!(
            proves("docs", "ADR", Entry::Directory),
            Some((Documents, "Architecture decisions"))
        );
        assert_eq!(
            file_in("Docs", "README.md"),
            None,
            "the place is compared as bytes"
        );
    }

    #[test]
    fn dis_04_case_folding_is_ascii_only() {
        // U+0130, a capital I with a dot, is not ASCII.
        assert_eq!(file_in(".", "L\u{130}CENSE"), None);
        assert_eq!(file_in(".", "LİCENSE"), None);
    }

    #[test]
    fn dis_04_other_categories_compare_bytes() {
        assert_eq!(file_in(".", "agents.md"), None);
        assert_eq!(file_in(".", "claude.md"), None);
        assert_eq!(file_in(".", "jenkinsfile"), None);
        assert_eq!(file_in(".", "Jest.config.js"), None);
        assert_eq!(file_in(".github/workflows", "ci.YML"), None);
        assert_eq!(proves(".", ".Git", Entry::Directory), None);
        assert_eq!(file_in(".", ".EditorConfig"), None);
    }

    #[test]
    fn vcs_01_version_control_markers() {
        assert_eq!(
            proves(".", ".git", Entry::Directory),
            Some((VersionControl, GIT))
        );
        assert_eq!(
            proves(".", ".git", Entry::File),
            Some((VersionControl, GIT))
        );
        assert_eq!(
            proves(".", ".hg", Entry::Directory),
            Some((VersionControl, "Mercurial"))
        );
        assert_eq!(
            proves(".", ".svn", Entry::Directory),
            Some((VersionControl, "Subversion"))
        );
        assert_eq!(
            proves(".", ".jj", Entry::Directory),
            Some((VersionControl, "Jujutsu"))
        );
        assert_eq!(proves(".", ".hg", Entry::File), None);
        assert_eq!(proves("sub", ".git", Entry::Directory), None);
    }

    fn head(text: &[u8]) -> GitHead {
        parse_head(text)
    }

    fn branch(name: &str) -> GitHead {
        GitHead::Branch(name.to_owned())
    }

    #[test]
    fn vcs_02_branch_names() {
        for valid in [
            "main",
            "feature/x",
            "release-1.2",
            "fix_é",
            "a.b",
            "@x",
            &"a".repeat(255),
        ] {
            assert_eq!(
                head(format!("ref: refs/heads/{valid}\n").as_bytes()),
                branch(valid),
                "{valid}"
            );
        }
        for invalid in [
            "",
            "@",
            "HEAD",
            "a..b",
            "a@{b",
            "a b",
            "a~b",
            "a^b",
            "a:b",
            "a?b",
            "a*b",
            "a[b",
            "a\\b",
            "a\u{1b}b",
            "a\u{7f}b",
            "a\u{9b}b",
            "a\u{85}b",
            "a\tb",
            "-a",
            "/a",
            "a/",
            "a.",
            "a.lock",
            "a.lock/b",
            "a//b",
            ".a",
            "a/.b",
            &"a".repeat(256),
        ] {
            assert_eq!(
                head(format!("ref: refs/heads/{invalid}\n").as_bytes()),
                GitHead::Unknown,
                "{invalid:?}"
            );
        }
        assert_eq!(head(b"ref: refs/heads/a\xffb\n"), GitHead::Unknown);
    }

    #[test]
    fn vcs_02_head_contents() {
        assert_eq!(head(b"ref: refs/heads/main\n"), branch("main"));
        assert_eq!(head(b"ref: refs/heads/main"), branch("main"));
        assert_eq!(head(b"ref: refs/heads/main\r\n"), GitHead::Unknown);
        assert_eq!(head(b"ref: refs/heads/main\n\n"), GitHead::Unknown);
        assert_eq!(
            head(b"ref: refs/heads/main\nref: refs/heads/other\n"),
            GitHead::Unknown
        );
        assert_eq!(head(b"ref: refs/heads/\n"), GitHead::Unknown);
        assert_eq!(head(b"ref: refs/remotes/origin/main\n"), GitHead::Unknown);
        assert_eq!(head(b"ref:refs/heads/main\n"), GitHead::Unknown);
        assert_eq!(head(b" ref: refs/heads/main\n"), GitHead::Unknown);
        let sha1 = "0123456789abcdef0123456789abcdef01234567";
        let sha256 = format!("{sha1}0123456789abcdef01234567");
        assert_eq!(sha256.len(), 64);
        assert_eq!(head(format!("{sha1}\n").as_bytes()), GitHead::Detached);
        assert_eq!(head(sha1.as_bytes()), GitHead::Detached);
        assert_eq!(head(format!("{sha256}\n").as_bytes()), GitHead::Detached);
        assert_eq!(head(sha1.to_uppercase().as_bytes()), GitHead::Unknown);
        // 39 digits, 41 digits, and 39 digits with a letter that is not hexadecimal.
        let short = "123456789abcdef0123456789abcdef01234567";
        assert_eq!(short.len(), 39);
        assert_eq!(head(short.as_bytes()), GitHead::Unknown);
        assert_eq!(head(format!("{sha1}0").as_bytes()), GitHead::Unknown);
        assert_eq!(head(format!("{short}g").as_bytes()), GitHead::Unknown);
        assert_eq!(head(b""), GitHead::Unknown);
        assert_eq!(head(b"token=ghp_secret\n"), GitHead::Unknown);
    }

    fn listing(entries: &[(&str, Entry)]) -> Listing {
        Listing {
            discovered: entries
                .iter()
                .map(|(text, entry)| (path(text), *entry))
                .collect(),
            ..Listing::default()
        }
    }

    fn summary(findings: &[Finding]) -> Vec<(Category, &'static str, Vec<String>)> {
        findings
            .iter()
            .map(|finding| {
                (
                    finding.category,
                    finding.name,
                    finding.evidence.iter().map(RelPath::display).collect(),
                )
            })
            .collect()
    }

    #[test]
    fn dis_01_findings_group_by_name() {
        let found = findings(&listing(&[
            ("LICENSE-MIT", Entry::File),
            ("crates/web/AGENTS.md", Entry::File),
            ("AGENTS.md", Entry::File),
            ("LICENSE-APACHE", Entry::File),
            (".github/workflows/release.yaml", Entry::File),
            (".github/workflows/ci.yml", Entry::File),
        ]));
        assert_eq!(
            summary(&found),
            vec![
                (
                    Ci,
                    "GitHub Actions",
                    vec![
                        ".github/workflows/ci.yml".to_owned(),
                        ".github/workflows/release.yaml".to_owned()
                    ]
                ),
                (
                    AgentInstructions,
                    "AGENTS.md",
                    vec!["AGENTS.md".to_owned(), "crates/web/AGENTS.md".to_owned()]
                ),
                (
                    Documents,
                    "License",
                    vec!["LICENSE-APACHE".to_owned(), "LICENSE-MIT".to_owned()]
                ),
            ]
        );
        assert!(found.iter().all(|finding| finding.head.is_none()));
    }

    #[test]
    fn dis_01_one_finding_per_name() {
        let found = findings(&listing(&[
            ("docs/readme.md", Entry::File),
            ("README.md", Entry::File),
        ]));
        assert_eq!(
            summary(&found),
            vec![(
                Documents,
                "README",
                vec!["README.md".to_owned(), "docs/readme.md".to_owned()]
            )]
        );
    }

    #[test]
    fn dis_01_entries_without_a_marker_are_ignored() {
        let found = findings(&listing(&[
            ("notes.txt", Entry::File),
            ("docs/adr", Entry::File),
        ]));
        assert!(found.is_empty(), "{found:?}");
    }

    #[test]
    fn dis_06_findings_are_sorted() {
        let found = findings(&listing(&[
            ("README.md", Entry::File),
            ("CLAUDE.md", Entry::File),
            (".editorconfig", Entry::File),
            ("conftest.py", Entry::File),
            ("Jenkinsfile", Entry::File),
            (".jj", Entry::Directory),
            (".git", Entry::Directory),
            ("deny.toml", Entry::File),
            ("clippy.toml", Entry::File),
        ]));
        let order: Vec<_> = found
            .iter()
            .map(|finding| (finding.category, finding.name))
            .collect();
        assert_eq!(
            order,
            vec![
                (VersionControl, GIT),
                (VersionControl, "Jujutsu"),
                (Ci, "Jenkins"),
                (TestConfiguration, "pytest"),
                (CodeQuality, "Clippy"),
                (CodeQuality, "EditorConfig"),
                (CodeQuality, "cargo-deny"),
                (AgentInstructions, "Claude Code"),
                (Documents, "README"),
            ]
        );
    }

    #[test]
    fn vcs_01_git_heads() {
        let mut with_directory = listing(&[(".git", Entry::Directory)]);
        let git = |listing: &Listing| {
            findings(listing)
                .into_iter()
                .find(|f| f.name == GIT)
                .and_then(|f| f.head)
        };
        assert_eq!(git(&with_directory), Some(GitHead::Unknown));
        with_directory.head = HeadFile::Unusable;
        assert_eq!(git(&with_directory), Some(GitHead::Unknown));
        with_directory.head = HeadFile::Read(b"ref: refs/heads/main\n".to_vec());
        assert_eq!(git(&with_directory), Some(branch("main")));
        let mut with_file = listing(&[(".git", Entry::File)]);
        with_file.head = HeadFile::Read(b"ref: refs/heads/main\n".to_vec());
        assert_eq!(
            git(&with_file),
            Some(GitHead::File),
            "a .git file is never read"
        );
        let found = findings(&listing(&[(".jj", Entry::Directory)]));
        assert_eq!(found.first().map(|f| f.head.clone()), Some(None));
    }

    #[test]
    fn vcs_01_git_evidence_is_the_entry() {
        let found = findings(&listing(&[(".git", Entry::Directory)]));
        assert_eq!(
            summary(&found),
            vec![(VersionControl, GIT, vec![".git".to_owned()])]
        );
    }

    /// A pattern as `docs/project.md` writes it.
    fn notation(pattern: Pattern) -> String {
        match pattern {
            Name(name) => name.to_owned(),
            Extension(extension) => format!("*.{extension}"),
            Config(stem) => format!("{stem}.<config>"),
            Stem(stem) => format!("{stem}[.*]"),
            Prefix(prefix) => format!("{prefix}*"),
        }
    }

    type Row = (String, String, String, String, String);

    /// The rows of the discovery tables in `docs/project.md`: category,
    /// marker, entry type, places, and finding.
    fn documented_markers() -> BTreeSet<Row> {
        let document = include_str!("../docs/project.md");
        let mut rows = BTreeSet::new();
        let mut in_section = false;
        let mut category = None;
        for line in document.lines() {
            if line.starts_with("## ") {
                in_section = line == "## Repository discovery";
                category = None;
            } else if let Some(heading) = line.strip_prefix("### ") {
                category = Category::ALL
                    .into_iter()
                    .find(|category| in_section && category.label() == heading);
            } else if let (Some(category), Some(row)) = (category, line.strip_prefix("| `")) {
                let cells: Vec<&str> = row.trim_end_matches(" |").split(" | ").collect();
                assert_eq!(cells.len(), 4, "{line}");
                let cell = |index: usize| cells.get(index).copied().unwrap_or_default().to_owned();
                for marker in cell(0).split(", ") {
                    rows.insert((
                        category.label().to_owned(),
                        marker.trim_matches('`').to_owned(),
                        cell(1),
                        cell(2),
                        cell(3),
                    ));
                }
            }
        }
        rows
    }

    #[test]
    fn s003_doc_01_marker_tables_match_docs() {
        let code: BTreeSet<Row> = MARKERS
            .iter()
            .map(|marker| {
                let entry = match marker.entry {
                    Entry::File => "file",
                    Entry::Directory => "directory",
                };
                let place = match marker.place {
                    Place::Anywhere => "anywhere".to_owned(),
                    Place::In(directories) => directories
                        .iter()
                        .map(|directory| format!("`{directory}`"))
                        .collect::<Vec<_>>()
                        .join(", "),
                };
                (
                    marker.category.label().to_owned(),
                    notation(marker.pattern),
                    entry.to_owned(),
                    place,
                    marker.name.to_owned(),
                )
            })
            .collect();
        assert_eq!(code.len(), MARKERS.len());
        assert_eq!(code, documented_markers());
        let configs: Vec<String> = CONFIG_EXTENSIONS.iter().map(|e| format!("`{e}`")).collect();
        assert!(
            include_str!("../docs/project.md").contains(&configs.join(", ")),
            "docs/project.md lists the configuration extensions"
        );
    }

    #[test]
    fn rep_01_category_labels_and_keys() {
        let labels: Vec<_> = Category::ALL
            .iter()
            .map(|c| (c.label(), c.lowercase(), c.key()))
            .collect();
        assert_eq!(
            labels,
            vec![
                ("Version control", "version control", "version_control"),
                ("CI", "CI", "ci"),
                (
                    "Test configuration",
                    "test configuration",
                    "test_configuration"
                ),
                ("Code quality", "code quality", "code_quality"),
                (
                    "Agent instructions",
                    "agent instructions",
                    "agent_instructions"
                ),
                ("Documents", "documents", "documents"),
            ]
        );
    }
}
