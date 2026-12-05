//! The project manifest, `.vegapunk/project.toml`: its model, reading, and
//! writing (Spec 001, plan D-02, ADR-004).
//!
//! This module does no I/O. Reading the file is `files`' job; this module
//! turns its bytes into a [`Manifest`] or an [`Invalid`] diagnostic.

use serde::Deserialize;
use toml::Spanned;

use crate::text::escape;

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
    } else if name.starts_with(char::is_whitespace) || name.ends_with(char::is_whitespace) {
        Err(NameProblem::SurroundingWhitespace)
    } else {
        Ok(())
    }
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
    // serde reads an array as a struct's fields in order, so `project` must be
    // checked to be a table before the typed parse (001-MAN-03).
    if let Some(project) = head.project.filter(|project| !project.get_ref().is_table()) {
        return Err(Invalid {
            problem: "`project` must be a table".to_owned(),
            position: position(text, project.span().start),
        });
    }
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
    Ok(Manifest { name, layout })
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
    text
}

/// The part of the manifest read before anything else: `schema`, whatever
/// else the file contains.
#[derive(Deserialize)]
struct Head {
    schema: Option<Spanned<toml::Value>>,
    project: Option<Spanned<toml::Value>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, expecting = "a manifest")]
struct FileIn {
    // Checked by `check_schema`; listed so that `deny_unknown_fields` accepts it.
    #[serde(rename = "schema")]
    _schema: i64,
    project: ProjectIn,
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
        Manifest {
            name: name.to_owned(),
            layout,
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
        // Since `project` is checked to be a table, no manifest reaches
        // serde's string messages, so the message is built as serde writes it.
        for value in [
            format!("{}`{}", "A".repeat(80), "Z".repeat(80)),
            format!("{}\"{}", "A".repeat(80), "Z".repeat(80)),
        ] {
            let problem = sanitize(&format!(
                "invalid type: string {value:?}, expected struct ProjectIn"
            ));
            let quoted = problem
                .strip_prefix("invalid type: string \"")
                .and_then(|rest| rest.rsplit_once("\", expected "))
                .map(|(quoted, _)| quoted)
                .unwrap_or_default();
            assert!(quoted.starts_with(&"A".repeat(80)), "{problem}");
            assert!(quoted.chars().count() <= 100, "{problem}");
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
    }
}
