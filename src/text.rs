//! Text shown to people.
//!
//! File names, file contents, and arguments are untrusted. Before Vegapunk
//! shows them, [`escape`] replaces every control character with a visible
//! escape sequence, so they cannot inject terminal escape sequences or forge
//! extra lines (001-FS-02, 001-CLI-05), and every Unicode bidirectional
//! formatting character, so they cannot reorder what is shown (003-REP-03).

/// True for a character that text output must escape: a control character,
/// or a bidirectional formatting character (U+061C, U+200E, U+200F, U+202A
/// to U+202E, U+2066 to U+2069).
pub(crate) fn needs_escape(character: char) -> bool {
    character.is_control() || is_bidirectional(character)
}

/// True for a Unicode bidirectional formatting character, which can reorder
/// the text around it: U+061C, U+200E, U+200F, U+202A to U+202E, and U+2066
/// to U+2069 (003-REP-03).
#[must_use]
pub const fn is_bidirectional(character: char) -> bool {
    matches!(
        character,
        '\u{61c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

/// Replaces every control character, newline and tab included, and every
/// bidirectional formatting character, with its escaped form, such as `\n`,
/// `\t`, `\u{1b}`, or `\u{202e}`.
#[must_use]
pub fn escape(text: &str) -> String {
    let mut escaped = String::with_capacity(text.len());
    for character in text.chars() {
        if needs_escape(character) {
            escaped.extend(character.escape_default());
        } else {
            escaped.push(character);
        }
    }
    escaped
}

/// `text` in double quotes, with `"` and `\\` escaped by a backslash and
/// every other character escaped as by [`escape`], so that a list of quoted
/// paths cannot be misread (002-PRJ-01).
#[must_use]
pub fn quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);
    quoted.push('"');
    for character in text.chars() {
        if character == '"' || character == '\\' {
            quoted.push('\\');
            quoted.push(character);
        } else if needs_escape(character) {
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

    /// Every bidirectional formatting character of 003-REP-03.
    const BIDIRECTIONAL: [char; 12] = [
        '\u{61c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}',
        '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
    ];

    #[test]
    fn rep_03_bidirectional_characters_are_escaped() {
        for character in BIDIRECTIONAL {
            let expected: String = character.escape_default().collect();
            assert_eq!(escape(&format!("a{character}b")), format!("a{expected}b"));
        }
        assert_eq!(escape("a\u{202e}b"), "a\\u{202e}b");
        // A joiner and the characters next to the ranges are not formatting
        // characters that reorder text, so they stay.
        for kept in ['\u{200d}', '\u{2029}', '\u{206a}', '\u{61b}', '\u{2065}'] {
            assert_eq!(escape(&kept.to_string()), kept.to_string(), "{kept:?}");
        }
    }

    #[test]
    fn rep_03_quoted_escapes_bidirectional_characters() {
        for character in BIDIRECTIONAL {
            let expected: String = character.escape_default().collect();
            assert_eq!(quoted(&character.to_string()), format!("\"{expected}\""));
        }
    }

    #[test]
    fn fs_02_escape_keeps_other_characters() {
        assert_eq!(escape("é ü \\ \" ' #"), "é ü \\ \" ' #");
    }
}
