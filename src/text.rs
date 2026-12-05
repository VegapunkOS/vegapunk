//! Text shown to people.
//!
//! File names, file contents, and arguments are untrusted. Before Vegapunk
//! shows them, [`escape`] replaces every control character with a visible
//! escape sequence, so they cannot inject terminal escape sequences or forge
//! extra lines (001-FS-02, 001-CLI-05).

/// Replaces every control character, newline and tab included, with its
/// escaped form, such as `\n`, `\t`, or `\u{1b}`.
#[must_use]
pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if character.is_control() {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
    escaped
}

/// `text` in double quotes, with `"` and `\\` escaped by a backslash and
/// every control character escaped as by [`escape`], so that a list of
/// quoted paths cannot be misread (002-PRJ-01).
#[must_use]
pub fn quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        if character == '"' || character == '\\' {
            quoted.push('\\');
            quoted.push(character);
        } else if character.is_control() {
            quoted.extend(character.escape_default());
        } else {
            quoted.push(character);
        }
    }
    quoted.push('"');
    quoted
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fs_02_escape_replaces_every_control_character() {
        assert_eq!(
            escape("a\nb\tc\u{1b}d\u{9b}e\u{7f}"),
            "a\\nb\\tc\\u{1b}d\\u{9b}e\\u{7f}"
        );
    }

    #[test]
    fn s002_prj_01_quoted_escapes_quotes_backslashes_and_controls() {
        assert_eq!(quoted("a, b"), "\"a, b\"");
        assert_eq!(quoted("a\"b\\c\u{1b}é"), "\"a\\\"b\\\\c\\u{1b}é\"");
    }

    #[test]
    fn fs_02_escape_keeps_other_characters() {
        assert_eq!(escape("é ü \\ \" ' #"), "é ü \\ \" ' #");
    }
}
