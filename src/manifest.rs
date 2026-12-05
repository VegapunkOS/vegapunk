//! The project manifest, `.vegapunk/project.toml`: its model, reading, and
//! writing (Spec 001, plan D-02, ADR-004).
//!
//! This module does no I/O. Reading the file is `files`' job; this module
//! turns its bytes into a [`Manifest`] or an [`Invalid`] diagnostic.

use std::collections::BTreeSet;

use serde::Deserialize;
use toml::Spanned;

use crate::text::{escape, is_bidirectional, quoted};

/// The schema this version of Vegapunk reads and writes (001-MAN-02).
pub const SCHEMA: i64 = 0;

/// The largest manifest Vegapunk reads, in bytes (001-MAN-01).
pub const MAX_BYTES: usize = 64 * 1024;

/// Where the manifest lives, relative to the project directory (001-MAN-01).
pub const PATH: &str = ".vegapunk/project.toml";

/// The longest project name, in characters (001-MAN-03).
const NAME_MAX_CHARS: usize = 100;

/// The longest key or value quoted in a diagnostic, in characters (001-PRJ-05).
const QUOTE_MAX_CHARS: usize = 100;

/// The longest diagnostic, in characters: a bound for any text not caught
/// by [`QUOTE_MAX_CHARS`].
const MESSAGE_MAX_CHARS: usize = 300;

const HEADER: &str =
    "# Vegapunk project manifest. Format: docs/project.md in the Vegapunk repository.\n";

/// A decided project layout (001-MAN-03).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Layout {
    /// One project.
    Single,
    /// Several projects in one repository.
    Monorepo,
}

impl Layout {
    /// The value as written in the manifest and in reports.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Single => "single",
            Self::Monorepo => "monorepo",
        }
    }
}

/// The decisions a manifest records (001-MAN-05).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest {
    /// The project name, valid under [`validate_name`].
    pub name: String,
    /// The layout, present only when someone decided it.
    pub layout: Option<Layout>,
    /// The excluded directories, sorted by bytes, each once (002-CFG-01).
    pub exclude: Vec<String>,
}

/// Why a project name is not valid (001-MAN-03, 001-INI-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameProblem {
    /// The name is the empty string.
    Empty,
    /// The name has more than 100 characters.
    TooLong,
    /// The name contains a control character.
    ControlCharacter,
    /// The name contains a bidirectional formatting character (003-REP-03).
    Bidirectional,
    /// The name starts or ends with whitespace.
    SurroundingWhitespace,
    /// The directory name is not valid UTF-8.
    NotUtf8,
    /// The directory has no name, as for the filesystem root.
    NoName,
}

impl NameProblem {
    /// The reason, as shown after "cannot use ... as the project name:".
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::Empty => "it is empty",
            Self::TooLong => "it is longer than 100 characters",
            Self::ControlCharacter => "it contains a control character",
            Self::Bidirectional => "it contains a bidirectional formatting character",
            Self::SurroundingWhitespace => "it starts or ends with whitespace",
            Self::NotUtf8 => "it is not valid UTF-8",
            Self::NoName => "the directory has no name",
        }
    }
}

/// Checks a project name against 001-MAN-03.
///
/// # Errors
///
/// Returns the first problem found, in the order of [`NameProblem`].
pub fn validate_name(name: &str) -> Result<(), NameProblem> {
    if name.is_empty() {
        Err(NameProblem::Empty)
    } else if name.chars().count() > NAME_MAX_CHARS {
        Err(NameProblem::TooLong)
    } else if name.chars().any(char::is_control) {
        Err(NameProblem::ControlCharacter)
    } else if name.chars().any(is_bidirectional) {
        Err(NameProblem::Bidirectional)
    } else if name.starts_with(char::is_whitespace) || name.ends_with(char::is_whitespace) {
        Err(NameProblem::SurroundingWhitespace)
    } else {
        Ok(())
    }
}

/// The longest excluded directory, in characters (002-CFG-02).
pub const EXCLUDE_MAX_CHARS: usize = 255;

/// Why an excluded directory is not valid (002-CFG-02).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathProblem {
    /// The path is the empty string.
    Empty,
    /// The path has more than 255 characters.
    TooLong,
    /// The path contains a control character.
    ControlCharacter,
    /// The path contains a bidirectional formatting character (003-REP-03).
    Bidirectional,
    /// The path starts with `/`.
    Absolute,
    /// The path ends with `/`.
    TrailingSlash,
    /// The path has an empty component, as in `a//b`.
    EmptyComponent,
    /// The path has a `.` or `..` component.
    DotComponent,
}

impl PathProblem {
    /// The reason, as shown after the path in a diagnostic.
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::Empty => "it is empty",
            Self::TooLong => "it is longer than 255 characters",
            Self::ControlCharacter => "it contains a control character",
            Self::Bidirectional => "it contains a bidirectional formatting character",
            Self::Absolute => "it starts with /",
            Self::TrailingSlash => "it ends with /",
            Self::EmptyComponent => "it has an empty component",
            Self::DotComponent => "it has a . or .. component",
        }
    }
}

/// Checks an excluded directory against 002-CFG-02.
///
/// # Errors
///
/// Returns the first problem found, in the order of [`PathProblem`].
pub fn validate_exclude(path: &str) -> Result<(), PathProblem> {
    if path.is_empty() {
        Err(PathProblem::Empty)
    } else if path.chars().count() > EXCLUDE_MAX_CHARS {
        Err(PathProblem::TooLong)
    } else if path.chars().any(char::is_control) {
        Err(PathProblem::ControlCharacter)
    } else if path.chars().any(is_bidirectional) {
        Err(PathProblem::Bidirectional)
    } else if path.starts_with('/') {
        Err(PathProblem::Absolute)
    } else if path.ends_with('/') {
        Err(PathProblem::TrailingSlash)
    } else if path.split('/').any(str::is_empty) {
        Err(PathProblem::EmptyComponent)
    } else if path
        .split('/')
        .any(|component| component == "." || component == "..")
    {
        Err(PathProblem::DotComponent)
    } else {
        Ok(())
    }
}

/// One change to a manifest's decisions, as `vegapunk config` makes it
/// (002-CMD-01).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    /// Decide the layout.
    SetLayout(Layout),
    /// Leave the layout undecided.
    UnsetLayout,
    /// Exclude a directory, valid under [`validate_exclude`].
    AddExclude(String),
    /// Stop excluding a directory.
    RemoveExclude(String),
}

impl Manifest {
    /// The manifest after `change`, or `None` if the change is already in
    /// effect (002-CMD-03). `exclude` must be sorted, as [`parse`] leaves it.
    #[must_use]
    pub fn apply(&self, change: &Change) -> Option<Self> {
        let mut next = self.clone();
        match change {
            Change::SetLayout(layout) => {
                if self.layout == Some(*layout) {
                    return None;
                }
                next.layout = Some(*layout);
            }
            Change::UnsetLayout => {
                self.layout?;
                next.layout = None;
            }
            Change::AddExclude(path) => {
                let at = self.exclude.binary_search(path).err()?;
                next.exclude.insert(at, path.clone());
            }
            Change::RemoveExclude(path) => {
                let at = self.exclude.binary_search(path).ok()?;
                next.exclude.remove(at);
            }
        }
        Some(next)
    }
}

impl Change {
    /// What the change did, after `Updated <manifest>: ` (002-CMD-07).
    #[must_use]
    pub fn done(&self) -> String {
        match self {
            Self::SetLayout(layout) => format!("layout = \"{}\"", layout.as_str()),
            Self::UnsetLayout => "layout removed".to_owned(),
            Self::AddExclude(path) => format!("{} excluded", quoted(path)),
            Self::RemoveExclude(path) => format!("{} no longer excluded", quoted(path)),
        }
    }

    /// Why nothing changed, after `No change: ` (002-CMD-03).
    #[must_use]
    pub fn in_effect(&self) -> String {
        match self {
            Self::SetLayout(layout) => format!("layout is already \"{}\"", layout.as_str()),
            Self::UnsetLayout => "layout is not set".to_owned(),
            Self::AddExclude(path) => format!("{} is already excluded", quoted(path)),
            Self::RemoveExclude(path) => format!("{} is not excluded", quoted(path)),
        }
    }

    /// The same change, made by hand. It names tables and keys, not lines,
    /// so it applies to any TOML form of the manifest, and writes a path as
    /// a TOML string, ready to paste (002-CMD-04).
    #[must_use]
    pub fn by_hand(&self) -> String {
        let toml = |path: &str| toml::Value::String(path.to_owned()).to_string();
        match self {
            Self::SetLayout(layout) => {
                format!("in the project table, set layout = \"{}\"", layout.as_str())
            }
            Self::UnsetLayout => "in the project table, remove layout".to_owned(),
            Self::AddExclude(path) => format!(
                "in the detection table, add {} to the exclude array (create them if missing)",
                toml(path)
            ),
            Self::RemoveExclude(path) => format!(
                "in the detection table, remove {} from the exclude array",
                toml(path)
            ),
        }
    }
}

/// Whether `bytes` are exactly what Vegapunk writes for `manifest`'s
/// decisions (ADR-005 rule 2).
#[must_use]
pub fn is_canonical(bytes: &[u8], manifest: &Manifest) -> bool {
    render(manifest).as_bytes() == bytes
}

/// A line and column in the manifest, both counted from 1. The column counts
/// characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position {
    /// The line, from 1.
    pub line: usize,
    /// The column, from 1, in characters.
    pub column: usize,
}

/// Why a manifest is invalid (001-PRJ-05). `problem` is already escaped and
/// never reproduces a line of the manifest.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid {
    /// What is wrong.
    pub problem: String,
    /// Where, when the parser reports it.
    pub position: Option<Position>,
}

/// Reads a manifest from its bytes, in the steps of plan D-02.
///
/// # Errors
///
/// Returns an [`Invalid`] for anything that breaks 001-MAN-01 to 001-MAN-04.
pub fn parse(bytes: &[u8]) -> Result<Manifest, Invalid> {
    if bytes.len() > MAX_BYTES {
        return Err(Invalid::new("the manifest is larger than 64 KiB"));
    }
    let text =
        std::str::from_utf8(bytes).map_err(|_| Invalid::new("the manifest is not valid UTF-8"))?;
    // Steps 3 and 4: syntax first, then `schema`, before any other key is
    // looked at, so a manifest from a newer Vegapunk gets a schema message.
    let head: Head = toml::from_str(text).map_err(|error| from_toml(text, &error))?;
    check_schema(text, head.schema)?;
    require_table(text, head.project, "project")?;
    require_table(text, head.detection, "detection")?;
    // Step 5: the original text again, so that errors keep their position.
    let file: FileIn = toml::from_str(text).map_err(|error| from_toml(text, &error))?;
    let span = file.project.name.span();
    let name = file.project.name.into_inner();
    validate_name(&name).map_err(|problem| Invalid {
        problem: format!("`project.name` is not valid: {}", problem.describe()),
        position: position(text, span.start),
    })?;
    let layout = file
        .project
        .layout
        .map(|layout| read_layout(text, &layout))
        .transpose()?;
    let exclude = match file.detection.and_then(|detection| detection.exclude) {
        Some(paths) => read_exclude(text, &paths)?,
        None => Vec::new(),
    };
    Ok(Manifest {
        name,
        layout,
        exclude,
    })
}

/// serde reads an array as a struct's fields in order, so a table must be
/// checked to be one before the typed parse (001-MAN-03, 002-CFG-01).
fn require_table(
    text: &str,
    value: Option<Spanned<toml::Value>>,
    key: &str,
) -> Result<(), Invalid> {
    match value {
        Some(value) if !value.get_ref().is_table() => Err(Invalid {
            problem: format!("`{key}` must be a table"),
            position: position(text, value.span().start),
        }),
        _ => Ok(()),
    }
}

/// Each path is valid and listed once (002-CFG-02); the result is sorted.
fn read_exclude(text: &str, paths: &[Spanned<String>]) -> Result<Vec<String>, Invalid> {
    let mut seen = BTreeSet::new();
    for path in paths {
        let shown = || quote(&toml::Value::String(path.get_ref().clone()).to_string());
        let problem = match validate_exclude(path.get_ref()) {
            Err(problem) => format!(
                "`detection.exclude` has an invalid path {}: {}",
                shown(),
                problem.describe()
            ),
            Ok(()) if !seen.insert(path.get_ref().as_str()) => {
                format!("`detection.exclude` lists {} twice", shown())
            }
            Ok(()) => continue,
        };
        return Err(Invalid {
            problem,
            position: position(text, path.span().start),
        });
    }
    Ok(seen.into_iter().map(str::to_owned).collect())
}

/// `project.layout` is exactly the string `"single"` or `"monorepo"` (001-MAN-03).
fn read_layout(text: &str, layout: &Spanned<toml::Value>) -> Result<Layout, Invalid> {
    match layout.get_ref().as_str() {
        Some("single") => Ok(Layout::Single),
        Some("monorepo") => Ok(Layout::Monorepo),
        _ => Err(Invalid {
            problem: format!(
                "`project.layout` is {}, but must be \"single\" or \"monorepo\"",
                quote(&layout.get_ref().to_string())
            ),
            position: position(text, layout.span().start),
        }),
    }
}

/// Writes a manifest. The same decisions always give the same bytes (001-MAN-06).
///
/// The keys are written in a fixed order. The name is written by the `toml`
/// crate's string writer, so its escaping is the parser's own.
#[must_use]
pub fn render(manifest: &Manifest) -> String {
    let name = toml::Value::String(manifest.name.clone());
    let mut text = format!("{HEADER}schema = {SCHEMA}\n\n[project]\nname = {name}\n");
    if let Some(layout) = manifest.layout {
        text.push_str(&format!("layout = \"{}\"\n", layout.as_str()));
    }
    // Sorted and each once, whatever the caller passed (002-CFG-03).
    let exclude: BTreeSet<&String> = manifest.exclude.iter().collect();
    if !exclude.is_empty() {
        let paths: Vec<String> = exclude
            .into_iter()
            .map(|path| toml::Value::String(path.clone()).to_string())
            .collect();
        text.push_str(&format!(
            "\n[detection]\nexclude = [{}]\n",
            paths.join(", ")
        ));
    }
    text
}

/// The part of the manifest read before anything else: `schema`, whatever
/// else the file contains.
#[derive(Deserialize)]
struct Head {
    schema: Option<Spanned<toml::Value>>,
    project: Option<Spanned<toml::Value>>,
    detection: Option<Spanned<toml::Value>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, expecting = "a manifest")]
struct FileIn {
    // Checked by `check_schema`; listed so that `deny_unknown_fields` accepts it.
    #[serde(rename = "schema")]
    _schema: i64,
    project: ProjectIn,
    detection: Option<DetectionIn>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, expecting = "the [detection] table")]
struct DetectionIn {
    exclude: Option<Vec<Spanned<String>>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, expecting = "the [project] table")]
struct ProjectIn {
    name: Spanned<String>,
    // Read as any value and checked by `read_layout`: serde would also accept
    // a table such as `{ single = {} }` as an enum variant.
    layout: Option<Spanned<toml::Value>>,
}

impl Invalid {
    fn new(problem: &str) -> Self {
        Self {
            problem: problem.to_owned(),
            position: None,
        }
    }
}

fn check_schema(text: &str, schema: Option<Spanned<toml::Value>>) -> Result<(), Invalid> {
    let Some(schema) = schema else {
        return Err(Invalid::new(
            "`schema` is missing; this version reads schema 0",
        ));
    };
    let problem = match schema.get_ref() {
        toml::Value::Integer(SCHEMA) => return Ok(()),
        toml::Value::Integer(other) => {
            format!("schema {other} is not supported; this version reads schema {SCHEMA}")
        }
        other => format!(
            "schema {} is not supported: it must be an integer; this version reads schema {SCHEMA}",
            quote(&other.to_string())
        ),
    };
    Err(Invalid {
        problem,
        position: position(text, schema.span().start),
    })
}

/// A diagnostic from the `toml` crate, without its `Display` form, which
/// reproduces the offending line (001-PRJ-05).
fn from_toml(text: &str, error: &toml::de::Error) -> Invalid {
    Invalid {
        problem: sanitize(error.message()),
        position: error.span().and_then(|span| position(text, span.start)),
    }
}

/// Escapes a parser message, shortens everything quoted from the manifest,
/// and bounds the whole message (001-PRJ-05).
fn sanitize(message: &str) -> String {
    let text = match quoted_value(message) {
        Some((opening, value, rest)) => {
            format!("{opening}{}{}", quote(value), quote_parts(rest))
        }
        None => quote_parts(message),
    };
    cut(&text, MESSAGE_MAX_CHARS)
}

/// Parser messages that quote one key or value from the manifest, with the
/// text before it and the possible texts after it. The quoted text may itself
/// hold the delimiters, so it is found from both ends.
const QUOTING_MESSAGES: &[(&str, &[&str])] = &[
    (
        "unknown field `",
        &["`, expected ", "`, there are no fields"],
    ),
    ("invalid type: string \"", &["\", expected "]),
    ("invalid value: string \"", &["\", expected "]),
];

/// Splits a message from [`QUOTING_MESSAGES`] into its opening, the quoted
/// key or value, and the rest, which starts with the closing delimiter.
fn quoted_value(message: &str) -> Option<(&'static str, &str, &str)> {
    QUOTING_MESSAGES.iter().find_map(|(opening, closings)| {
        let rest = message.strip_prefix(opening)?;
        let end = closings.iter().find_map(|closing| rest.rfind(closing))?;
        Some((*opening, rest.get(..end)?, rest.get(end..)?))
    })
}

/// Shortens every part of a message between backticks or double quotes,
/// the delimiters parser messages put around text from the manifest.
fn quote_parts(message: &str) -> String {
    let mut text = String::new();
    let mut part = String::new();
    for character in message.chars() {
        if character == '`' || character == '"' {
            text.push_str(&quote(&part));
            part.clear();
            text.push(character);
        } else {
            part.push(character);
        }
    }
    text.push_str(&quote(&part));
    text
}

/// Escapes a key or value quoted from the manifest and cuts it to at most
/// [`QUOTE_MAX_CHARS`] characters.
fn quote(value: &str) -> String {
    cut(&escape(value), QUOTE_MAX_CHARS)
}

/// Cuts `text` to at most `max` characters, the last one an ellipsis.
fn cut(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        text.to_owned()
    } else {
        let mut cut: String = text.chars().take(max.saturating_sub(1)).collect();
        cut.push('…');
        cut
    }
}

/// The line and column of a byte offset, both from 1, the column in characters.
fn position(text: &str, offset: usize) -> Option<Position> {
    let before = text.get(..offset)?;
    let line_start = before.rfind('\n').map_or(0, |index| index + 1);
    let column = before.get(line_start..)?.chars().count() + 1;
    let line = before.matches('\n').count() + 1;
    Some(Position { line, column })
}

#[cfg(test)]
mod tests {
    use proptest::prelude::*;

    use super::*;

    fn manifest(name: &str, layout: Option<Layout>) -> Manifest {
        excluding(name, layout, &[])
    }

    fn excluding(name: &str, layout: Option<Layout>, exclude: &[&str]) -> Manifest {
        Manifest {
            name: name.to_owned(),
            layout,
            exclude: exclude.iter().map(|path| (*path).to_owned()).collect(),
        }
    }

    fn excluding_owned(exclude: &[String]) -> Manifest {
        Manifest {
            name: "acme".to_owned(),
            layout: None,
            exclude: exclude.to_vec(),
        }
    }

    fn invalid(text: &str) -> Invalid {
        parse(text.as_bytes()).expect_err("an invalid manifest")
    }

    #[test]
    fn man_06_renders_exact_bytes() {
        assert_eq!(
            render(&manifest("acme", None)),
            "# Vegapunk project manifest. Format: docs/project.md in the Vegapunk repository.\n\
             schema = 0\n\
             \n\
             [project]\n\
             name = \"acme\"\n"
        );
    }

    #[test]
    fn man_06_renders_layout_after_name() {
        let text = render(&manifest("acme", Some(Layout::Monorepo)));
        assert!(
            text.ends_with("[project]\nname = \"acme\"\nlayout = \"monorepo\"\n"),
            "{text}"
        );
    }

    #[test]
    fn man_01_rejects_more_than_64_kib() {
        let error = parse(&vec![b' '; MAX_BYTES + 1]).expect_err("too large");
        assert_eq!(error.problem, "the manifest is larger than 64 KiB");
        assert_eq!(error.position, None);
    }

    #[test]
    fn man_01_limit_is_64_kib() {
        assert_eq!(MAX_BYTES, 65_536);
    }

    #[test]
    fn man_01_accepts_exactly_64_kib() {
        let mut text = render(&manifest("acme", None));
        text.push('#');
        text.push_str(&"x".repeat(MAX_BYTES - text.len() - 1));
        text.push('\n');
        assert_eq!(text.len(), MAX_BYTES);
        assert_eq!(parse(text.as_bytes()), Ok(manifest("acme", None)));
    }

    #[test]
    fn man_01_rejects_invalid_utf8() {
        let error = parse(b"schema = 0\n# \xff\n").expect_err("not UTF-8");
        assert_eq!(error.problem, "the manifest is not valid UTF-8");
    }

    #[test]
    fn man_02_missing_schema() {
        let error = invalid("[project]\nname = \"a\"\n");
        assert_eq!(
            error.problem,
            "`schema` is missing; this version reads schema 0"
        );
    }

    #[test]
    fn man_02_other_schema() {
        let error = invalid("schema = 1\n[project]\nname = \"a\"\n");
        assert_eq!(
            error.problem,
            "schema 1 is not supported; this version reads schema 0"
        );
        assert_eq!(
            error.position,
            Some(Position {
                line: 1,
                column: 10
            })
        );
    }

    #[test]
    fn man_02_non_integer_schema() {
        let error = invalid("schema = \"0\"\n[project]\nname = \"a\"\n");
        assert_eq!(
            error.problem,
            "schema \"0\" is not supported: it must be an integer; this version reads schema 0"
        );
    }

    #[test]
    fn man_02_schema_is_checked_before_unknown_keys() {
        let error = invalid("schema = 1\nfoo = 2\n[project]\nname = \"a\"\n");
        assert_eq!(
            error.problem,
            "schema 1 is not supported; this version reads schema 0"
        );
        let error = invalid("foo = 2\n[project]\nname = \"a\"\n");
        assert_eq!(
            error.problem,
            "`schema` is missing; this version reads schema 0"
        );
    }

    #[test]
    fn man_03_name_rules() {
        assert_eq!(validate_name(""), Err(NameProblem::Empty));
        assert_eq!(validate_name(&"a".repeat(101)), Err(NameProblem::TooLong));
        assert_eq!(validate_name(&"é".repeat(101)), Err(NameProblem::TooLong));
        assert_eq!(validate_name(&"é".repeat(100)), Ok(()));
        assert_eq!(validate_name("a\u{7}b"), Err(NameProblem::ControlCharacter));
        assert_eq!(validate_name("a\t"), Err(NameProblem::ControlCharacter));
        assert_eq!(validate_name(" a"), Err(NameProblem::SurroundingWhitespace));
        assert_eq!(validate_name("a "), Err(NameProblem::SurroundingWhitespace));
        assert_eq!(
            validate_name("\u{a0}a"),
            Err(NameProblem::SurroundingWhitespace)
        );
        assert_eq!(validate_name("Ünïcode name 1"), Ok(()));
    }

    #[test]
    fn man_03_layout_values() {
        let read = |layout: &str| {
            parse(
                format!("schema = 0\n[project]\nname = \"a\"\nlayout = \"{layout}\"\n").as_bytes(),
            )
        };
        assert_eq!(read("single"), Ok(manifest("a", Some(Layout::Single))));
        assert_eq!(read("monorepo"), Ok(manifest("a", Some(Layout::Monorepo))));
        let error = read("both").expect_err("not a layout");
        assert!(error.problem.contains("both"), "{error:?}");
        assert_eq!(error.position.map(|p| p.line), Some(4));
    }

    #[test]
    fn man_03_layout_must_be_a_string() {
        for layout in [
            "{ single = {} }",
            "{ single = [] }",
            "1",
            "[\"single\"]",
            "\"Single\"",
        ] {
            let error = invalid(&format!(
                "schema = 0\n[project]\nname = \"a\"\nlayout = {layout}\n"
            ));
            assert!(
                error.problem.starts_with("`project.layout` is ")
                    && error
                        .problem
                        .ends_with(", but must be \"single\" or \"monorepo\""),
                "{layout}: {error:?}"
            );
            assert_eq!(error.position.map(|p| p.line), Some(4), "{layout}");
        }
    }

    #[test]
    fn man_03_project_must_be_a_table() {
        // serde would read an array as the struct's fields, in order.
        for project in ["[\"acme\"]", "[\"acme\", \"monorepo\"]", "\"acme\"", "1"] {
            let error = invalid(&format!("schema = 0\nproject = {project}\n"));
            assert_eq!(error.problem, "`project` must be a table", "{project}");
            assert_eq!(
                error.position,
                Some(Position {
                    line: 2,
                    column: 11
                }),
                "{project}"
            );
        }
        let inline = parse(b"schema = 0\nproject = { name = \"acme\" }\n");
        assert_eq!(inline, Ok(manifest("acme", None)));
    }

    #[test]
    fn man_03_name_is_required() {
        let error = invalid("schema = 0\n[project]\n");
        assert!(error.problem.contains("name"), "{error:?}");
    }

    #[test]
    fn man_04_unknown_key_is_named_with_position() {
        let error = invalid("schema = 0\n\n[project]\nname = \"a\"\ncolour = 1\n");
        assert!(error.problem.contains("colour"), "{error:?}");
        assert_eq!(error.position, Some(Position { line: 5, column: 1 }));
    }

    #[test]
    fn man_04_unknown_table_is_rejected() {
        let error = invalid("schema = 0\n[project]\nname = \"a\"\n[extra]\n");
        assert!(error.problem.contains("extra"), "{error:?}");
    }

    #[test]
    fn man_04_missing_project_table_is_rejected() {
        let error = invalid("schema = 0\n");
        assert!(error.problem.contains("project"), "{error:?}");
    }

    #[test]
    fn prj_05_name_problem_has_the_position_of_the_value() {
        let error = invalid("schema = 0\n[project]\nname = \" a\"\n");
        assert_eq!(
            error.problem,
            "`project.name` is not valid: it starts or ends with whitespace"
        );
        assert_eq!(error.position, Some(Position { line: 3, column: 8 }));
    }

    #[test]
    fn prj_05_columns_count_characters() {
        // In bytes, the value `"x"` starts at column 35; in characters, at 34.
        let error = invalid("schema = 0\nproject = { name = \"é\", layout = \"x\" }\n");
        assert_eq!(
            error.position,
            Some(Position {
                line: 2,
                column: 34
            })
        );
        let error = invalid("schema = 0\n[project]\nname = \"a\" # é\nlayout = \"x\"\n");
        assert_eq!(
            error.position,
            Some(Position {
                line: 4,
                column: 10
            })
        );
    }

    #[test]
    fn prj_05_diagnostics_never_reproduce_source_lines() {
        let error = invalid("schema = 0\n[project]\nname = \"a\"\nbad = SECRET-LINE-MARKER\n");
        assert!(!error.problem.contains("SECRET-LINE-MARKER"), "{error:?}");
        assert!(!error.problem.contains('\n'), "{error:?}");
        assert_eq!(error.position.map(|p| p.line), Some(4));
    }

    #[test]
    fn prj_05_quoted_values_are_escaped_and_cut_to_100_characters() {
        let key = format!("\\u001b{}", "x".repeat(300));
        let error = invalid(&format!(
            "schema = 0\n[project]\nname = \"a\"\n\"{key}\" = 1\n"
        ));
        assert!(!error.problem.chars().any(char::is_control), "{error:?}");
        assert!(error.problem.contains("\\u{1b}"), "{error:?}");
        // The escaped key, `\u{1b}` and 300 x, becomes 99 characters and `…`.
        let quoted = error.problem.split('`').nth(1).unwrap_or_default();
        assert_eq!(quoted.chars().count(), 100, "{error:?}");
        assert!(quoted.ends_with('…'), "{error:?}");
    }

    #[test]
    fn prj_05_a_backtick_in_a_key_does_not_lift_the_cap() {
        let key = format!("{}`{}", "Q".repeat(120), "Z".repeat(180));
        let error = invalid(&format!(
            "schema = 0\n[project]\nname = \"a\"\n\"{key}\" = 1\n"
        ));
        assert!(error.problem.starts_with("unknown field `"), "{error:?}");
        assert!(error.problem.contains(&"Q".repeat(99)), "{error:?}");
        assert!(!error.problem.contains('Z'), "{error:?}");
    }

    #[test]
    fn prj_05_one_quoted_value_is_cut_as_a_whole() {
        // A string where an array is expected reaches serde's string message.
        for value in [
            format!("{}`{}", "A".repeat(80), "Z".repeat(80)),
            format!("{}\\\"{}", "A".repeat(80), "Z".repeat(80)),
        ] {
            let error = invalid(&format!(
                "schema = 0\n[project]\nname = \"a\"\n[detection]\nexclude = \"{value}\"\n"
            ));
            let quoted = error
                .problem
                .strip_prefix("invalid type: string \"")
                .and_then(|rest| rest.rsplit_once("\", expected "))
                .map(|(quoted, _)| quoted)
                .unwrap_or_default();
            assert!(quoted.starts_with(&"A".repeat(80)), "{error:?}");
            assert!(quoted.chars().count() <= 100, "{error:?}");
        }
    }

    #[test]
    fn prj_05_whole_message_is_bounded() {
        for manifest in [
            format!(
                "schema = 0\n[project]\nname = \"a\"\nlayout = \"{}\"\n",
                "A".repeat(500)
            ),
            format!("schema = 0\n[project]\nname = [\"{}\"]\n", "B".repeat(500)),
        ] {
            let error = invalid(&manifest);
            assert!(error.problem.chars().count() <= 300, "{error:?}");
            assert!(!error.problem.contains(&"A".repeat(101)), "{error:?}");
            assert!(!error.problem.contains(&"B".repeat(101)), "{error:?}");
        }
    }

    #[test]
    fn rep_03_bidirectional_characters_are_refused() {
        for character in ['\u{61c}', '\u{200f}', '\u{202e}', '\u{2066}'] {
            assert_eq!(
                validate_name(&format!("a{character}b")),
                Err(NameProblem::Bidirectional)
            );
            assert_eq!(
                validate_exclude(&format!("a{character}b")),
                Err(PathProblem::Bidirectional)
            );
        }
        // Control characters are still reported first.
        assert_eq!(
            validate_name("\u{1b}\u{202e}"),
            Err(NameProblem::ControlCharacter)
        );
        assert_eq!(
            validate_exclude("\u{1b}\u{202e}"),
            Err(PathProblem::ControlCharacter)
        );
        assert_eq!(
            NameProblem::Bidirectional.describe(),
            "it contains a bidirectional formatting character"
        );
        assert_eq!(
            PathProblem::Bidirectional.describe(),
            "it contains a bidirectional formatting character"
        );
        let error = parse("schema = 0\n[project]\nname = \"a\u{202e}b\"\n".as_bytes())
            .expect_err("a bidirectional character is invalid");
        let shown = crate::Error::InvalidManifest(error).to_string();
        assert!(shown.contains("bidirectional"), "{shown}");
        assert!(!shown.contains('\u{202e}'), "{shown:?}");
    }

    #[test]
    fn cfg_02_path_rules() {
        let long = "a".repeat(256);
        for (path, problem) in [
            ("", PathProblem::Empty),
            (long.as_str(), PathProblem::TooLong),
            ("a\tb", PathProblem::ControlCharacter),
            ("\u{7}/", PathProblem::ControlCharacter),
            ("/abs", PathProblem::Absolute),
            ("/", PathProblem::Absolute),
            ("/a/", PathProblem::Absolute),
            ("a/", PathProblem::TrailingSlash),
            ("a//b", PathProblem::EmptyComponent),
            (".", PathProblem::DotComponent),
            ("./a", PathProblem::DotComponent),
            ("a/./b", PathProblem::DotComponent),
            ("..", PathProblem::DotComponent),
            ("../x", PathProblem::DotComponent),
            ("a/..", PathProblem::DotComponent),
        ] {
            assert_eq!(validate_exclude(path), Err(problem), "{path:?}");
        }
        let longest = "é".repeat(255);
        for path in [
            "a", "a/b", "-x", ".github", "é/ü", "a..b", "...", "a b", &longest,
        ] {
            assert_eq!(validate_exclude(path), Ok(()), "{path:?}");
        }
    }

    #[test]
    fn cfg_02_path_problem_descriptions() {
        for (problem, text) in [
            (PathProblem::Empty, "it is empty"),
            (PathProblem::TooLong, "it is longer than 255 characters"),
            (
                PathProblem::ControlCharacter,
                "it contains a control character",
            ),
            (PathProblem::Absolute, "it starts with /"),
            (PathProblem::TrailingSlash, "it ends with /"),
            (PathProblem::EmptyComponent, "it has an empty component"),
            (PathProblem::DotComponent, "it has a . or .. component"),
        ] {
            assert_eq!(problem.describe(), text);
        }
    }

    #[test]
    fn cfg_01_detection_must_be_a_table() {
        // serde would read an array as the struct's fields, in order.
        for detection in ["[[\"x\"]]", "\"x\"", "1"] {
            let error = invalid(&format!(
                "schema = 0\nproject = {{ name = \"a\" }}\ndetection = {detection}\n"
            ));
            assert_eq!(error.problem, "`detection` must be a table", "{detection}");
            assert_eq!(
                error.position,
                Some(Position {
                    line: 3,
                    column: 13
                }),
                "{detection}"
            );
        }
        let inline =
            parse(b"schema = 0\nproject = { name = \"a\" }\ndetection = { exclude = [\"x\"] }\n");
        assert_eq!(inline, Ok(excluding("a", None, &["x"])));
    }

    #[test]
    fn cfg_01_exclude_must_be_an_array_of_strings() {
        for exclude in ["\"x\"", "[1]", "{ a = 1 }", "[[\"x\"]]"] {
            let error = invalid(&format!(
                "schema = 0\n[project]\nname = \"a\"\n[detection]\nexclude = {exclude}\n"
            ));
            assert!(error.problem.starts_with("invalid type: "), "{error:?}");
            assert_eq!(error.position.map(|p| p.line), Some(5), "{error:?}");
        }
    }

    #[test]
    fn cfg_01_unknown_key_in_detection() {
        let error =
            invalid("schema = 0\n[project]\nname = \"a\"\n[detection]\ninclude = [\"x\"]\n");
        assert!(error.problem.contains("include"), "{error:?}");
        assert_eq!(error.position, Some(Position { line: 5, column: 1 }));
    }

    #[test]
    fn cfg_01_empty_detection_is_valid() {
        for detection in ["[detection]\n", "[detection]\nexclude = []\n"] {
            let text = format!("schema = 0\n[project]\nname = \"a\"\n{detection}");
            assert_eq!(
                parse(text.as_bytes()),
                Ok(manifest("a", None)),
                "{detection}"
            );
        }
    }

    #[test]
    fn cfg_02_invalid_path_has_its_position() {
        let error = invalid(
            "schema = 0\n[project]\nname = \"a\"\n[detection]\nexclude = [\"ok\", \"../x\"]\n",
        );
        assert_eq!(
            error.problem,
            "`detection.exclude` has an invalid path \"../x\": it has a . or .. component"
        );
        assert_eq!(
            error.position,
            Some(Position {
                line: 5,
                column: 18
            })
        );
    }

    #[test]
    fn cfg_02_duplicate_is_reported_at_its_second_occurrence() {
        let error = invalid(
            "schema = 0\n[project]\nname = \"a\"\n[detection]\nexclude = [\"x\", \"y\",\n  \"x\"]\n",
        );
        assert_eq!(error.problem, "`detection.exclude` lists \"x\" twice");
        assert_eq!(error.position, Some(Position { line: 6, column: 3 }));
    }

    #[test]
    fn cfg_03_parsed_paths_are_sorted() {
        let parsed = parse(
            b"schema = 0\n[project]\nname = \"a\"\n[detection]\nexclude = [\"b\", \"a/c\", \"B\"]\n",
        );
        assert_eq!(parsed, Ok(excluding("a", None, &["B", "a/c", "b"])));
    }

    #[test]
    fn cfg_03_renders_sorted_paths_after_project() {
        assert_eq!(
            render(&excluding("acme", Some(Layout::Single), &["b", "a/c", "b"])),
            format!(
                "{HEADER}schema = 0\n\n[project]\nname = \"acme\"\nlayout = \"single\"\n\n\
                 [detection]\nexclude = [\"a/c\", \"b\"]\n"
            )
        );
    }

    #[test]
    fn cfg_03_no_detection_table_when_nothing_is_excluded() {
        assert!(!render(&manifest("acme", None)).contains("detection"));
    }

    #[test]
    fn cfg_03_special_characters_round_trip() {
        let paths = ["a\"b", "a\\b", "#x", "'q'", "a'''b", "é ü", "a, b", "x]"];
        let mut sorted = paths.to_vec();
        sorted.sort_unstable();
        assert_eq!(
            parse(render(&excluding("acme", None, &paths)).as_bytes()),
            Ok(excluding("acme", None, &sorted))
        );
    }

    #[test]
    fn cfg_04_size_boundary() {
        let mut paths: Vec<String> = (0..252)
            .map(|index| format!("{index:03}{}", "a".repeat(252)))
            .collect();
        let base = render(&excluding_owned(&paths)).len();
        // One more path adds `, `, its two quotes, and its characters.
        let filler = MAX_BYTES - base - 4;
        assert!((4..=255).contains(&filler), "{base}");
        paths.push(format!("zzz{}", "b".repeat(filler - 3)));
        let at_limit = excluding_owned(&paths);
        let text = render(&at_limit);
        assert_eq!(text.len(), MAX_BYTES);
        assert_eq!(parse(text.as_bytes()), Ok(at_limit));
        if let Some(last) = paths.last_mut() {
            last.push('b');
        }
        let over = render(&excluding_owned(&paths));
        assert_eq!(over.len(), MAX_BYTES + 1);
        assert!(parse(over.as_bytes()).is_err());
    }

    #[test]
    fn cmd_03_apply_changes() {
        let base = excluding("a", Some(Layout::Single), &["b"]);
        for (change, expected) in [
            (
                Change::SetLayout(Layout::Monorepo),
                excluding("a", Some(Layout::Monorepo), &["b"]),
            ),
            (Change::UnsetLayout, excluding("a", None, &["b"])),
            (
                Change::AddExclude("a".to_owned()),
                excluding("a", Some(Layout::Single), &["a", "b"]),
            ),
            (
                Change::AddExclude("c".to_owned()),
                excluding("a", Some(Layout::Single), &["b", "c"]),
            ),
            (
                Change::RemoveExclude("b".to_owned()),
                excluding("a", Some(Layout::Single), &[]),
            ),
        ] {
            assert_eq!(base.apply(&change), Some(expected), "{change:?}");
        }
        assert_eq!(
            manifest("a", None).apply(&Change::SetLayout(Layout::Single)),
            Some(manifest("a", Some(Layout::Single)))
        );
    }

    #[test]
    fn cmd_03_apply_in_effect() {
        let base = excluding("a", Some(Layout::Single), &["b"]);
        for change in [
            Change::SetLayout(Layout::Single),
            Change::AddExclude("b".to_owned()),
            Change::RemoveExclude("z".to_owned()),
        ] {
            assert_eq!(base.apply(&change), None, "{change:?}");
        }
        assert_eq!(manifest("a", None).apply(&Change::UnsetLayout), None);
    }

    #[test]
    fn cmd_07_done_and_in_effect_texts() {
        let examples = || "examples".to_owned();
        for (change, done, in_effect) in [
            (
                Change::SetLayout(Layout::Monorepo),
                "layout = \"monorepo\"",
                "layout is already \"monorepo\"",
            ),
            (Change::UnsetLayout, "layout removed", "layout is not set"),
            (
                Change::AddExclude(examples()),
                "\"examples\" excluded",
                "\"examples\" is already excluded",
            ),
            (
                Change::RemoveExclude(examples()),
                "\"examples\" no longer excluded",
                "\"examples\" is not excluded",
            ),
            (
                Change::AddExclude("a\"b\\c".to_owned()),
                "\"a\\\"b\\\\c\" excluded",
                "\"a\\\"b\\\\c\" is already excluded",
            ),
        ] {
            assert_eq!(change.done(), done);
            assert_eq!(change.in_effect(), in_effect);
        }
    }

    #[test]
    fn cmd_04_by_hand_names_tables_and_keys() {
        let examples = || "examples".to_owned();
        for (change, text) in [
            (
                Change::SetLayout(Layout::Single),
                "in the project table, set layout = \"single\"",
            ),
            (Change::UnsetLayout, "in the project table, remove layout"),
            (
                Change::AddExclude(examples()),
                "in the detection table, add \"examples\" to the exclude array \
                 (create them if missing)",
            ),
            (
                Change::RemoveExclude(examples()),
                "in the detection table, remove \"examples\" from the exclude array",
            ),
        ] {
            assert_eq!(change.by_hand(), text);
        }
        // The path is written as TOML, ready to paste.
        let pasted = Change::AddExclude("a\"b".to_owned()).by_hand();
        let value = pasted
            .strip_prefix("in the detection table, add ")
            .and_then(|rest| rest.strip_suffix(" to the exclude array (create them if missing)"))
            .unwrap_or_default();
        let parsed: toml::Table = toml::from_str(&format!("x = {value}")).unwrap_or_default();
        assert_eq!(parsed.get("x").and_then(toml::Value::as_str), Some("a\"b"));
    }

    #[test]
    fn cmd_04_canonical_check() {
        let decided = excluding("acme", Some(Layout::Single), &["x"]);
        let bytes = render(&decided);
        assert!(is_canonical(bytes.as_bytes(), &decided));
        assert!(!is_canonical(
            format!("{bytes}# note\n").as_bytes(),
            &decided
        ));
        assert!(!is_canonical(bytes.trim_end().as_bytes(), &decided));
        let inline = "schema = 0\nproject = { name = \"acme\", layout = \"single\" }\n\
                      detection = { exclude = [\"x\"] }\n";
        assert_eq!(parse(inline.as_bytes()).as_ref(), Ok(&decided));
        assert!(!is_canonical(inline.as_bytes(), &decided));
    }

    #[test]
    fn man_06_special_characters_round_trip() {
        for name in ["a\"b", "a\\b", "#x", "'q'", "a'''b", "\"\"\"", "é ü"] {
            let original = manifest(name, Some(Layout::Single));
            assert_eq!(parse(render(&original).as_bytes()), Ok(original), "{name}");
        }
    }

    fn valid_name() -> impl Strategy<Value = String> {
        prop::collection::vec(any::<char>(), 1..=100)
            .prop_map(String::from_iter)
            .prop_filter("a valid name", |name| validate_name(name).is_ok())
    }

    fn valid_path() -> impl Strategy<Value = String> {
        let component = prop::collection::vec(
            prop::sample::select(vec!['a', 'b', '.', '-', ' ', 'é', '"', '\\', '\'']),
            1..6,
        )
        .prop_map(String::from_iter);
        prop::collection::vec(component, 1..4)
            .prop_map(|components| components.join("/"))
            .prop_filter("a valid path", |path| validate_exclude(path).is_ok())
    }

    fn any_layout() -> impl Strategy<Value = Option<Layout>> {
        prop_oneof![
            Just(None),
            Just(Some(Layout::Single)),
            Just(Some(Layout::Monorepo))
        ]
    }

    proptest! {
        #[test]
        fn man_01_arbitrary_bytes_never_panic(bytes in prop::collection::vec(any::<u8>(), 0..2048)) {
            let _ = parse(&bytes);
        }

        #[test]
        fn man_06_valid_names_round_trip(name in valid_name(), layout in any_layout()) {
            let original = manifest(&name, layout);
            prop_assert_eq!(parse(render(&original).as_bytes()), Ok(original));
        }

        #[test]
        fn cfg_03_valid_paths_round_trip(
            name in valid_name(),
            layout in any_layout(),
            mut exclude in prop::collection::vec(valid_path(), 0..8),
        ) {
            exclude.sort_unstable();
            exclude.dedup();
            let original = Manifest { name, layout, exclude };
            prop_assert_eq!(parse(render(&original).as_bytes()), Ok(original));
        }

        #[test]
        fn cfg_03_changes_commute_to_the_same_bytes(
            (paths, shuffled) in prop::collection::vec(valid_path(), 0..8)
                .prop_flat_map(|paths| (Just(paths.clone()), Just(paths).prop_shuffle())),
        ) {
            let start = manifest("acme", None);
            let apply_all = |from: &Manifest, changes: Vec<Change>| {
                changes.iter().fold(from.clone(), |current, change| {
                    current.apply(change).unwrap_or(current)
                })
            };
            let adds = |order: &[String]| order.iter().cloned().map(Change::AddExclude).collect();
            let removes =
                |order: &[String]| order.iter().cloned().map(Change::RemoveExclude).collect();
            let added = apply_all(&start, adds(&paths));
            let mut expected = paths.clone();
            expected.sort_unstable();
            expected.dedup();
            prop_assert_eq!(&added.exclude, &expected);
            prop_assert_eq!(render(&added), render(&apply_all(&start, adds(&shuffled))));
            prop_assert_eq!(render(&apply_all(&added, removes(&shuffled))), render(&start));
        }
    }
}
