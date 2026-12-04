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
    fn fs_02_escape_keeps_other_characters() {
        assert_eq!(escape("é ü \\ \" ' #"), "é ü \\ \" ' #");
    }
}
