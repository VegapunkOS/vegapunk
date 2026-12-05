//! The interview of `vegapunk init --interactive` (Spec 004): questions
//! written to one stream, bounded answers read from another, and the parser
//! of each answer. No filesystem access: the streams are given.

use std::io::{BufRead, Read, Write};

use crate::error::Error;
use crate::manifest::{self, Layout};
use crate::text::quoted;

/// The longest answer, in bytes, without its line ending (004-INT-06).
pub const MAX_ANSWER_BYTES: usize = 4096;

/// How many answers one question gets before `init` stops (004-INT-06).
pub const ATTEMPTS: usize = 3;

/// What a question asks for, as named in errors.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Topic {
    /// The project name (004-INT-03).
    Name,
    /// The excluded directories (004-INT-04).
    Exclusions,
    /// The layout (004-INT-05).
    Layout,
}

impl Topic {
    /// The topic as a noun phrase, such as "the project name".
    #[must_use]
    pub const fn describe(self) -> &'static str {
        match self {
            Self::Name => "the project name",
            Self::Exclusions => "the excluded directories",
            Self::Layout => "the layout",
        }
    }
}

/// One line of standard input.
enum Line {
    /// Standard input ended.
    Ended,
    /// The line is not valid UTF-8.
    NotUtf8,
    /// The answer: the line without its ending and surrounding spaces and tabs.
    Answer(String),
}

/// The questions and answers of one `init --interactive`.
pub struct Interview<'a> {
    input: &'a mut dyn BufRead,
    output: &'a mut dyn Write,
    asked: bool,
}

impl<'a> Interview<'a> {
    /// An interview that reads answers from `input` and writes questions to
    /// `output`.
    pub fn new(input: &'a mut dyn BufRead, output: &'a mut dyn Write) -> Self {
        Self {
            input,
            output,
            asked: false,
        }
    }

    /// Writes `text` and flushes it.
    ///
    /// # Errors
    ///
    /// [`Error::Io`] when it cannot be written: then no answer may be read,
    /// because nobody saw the question (004-INT-06, ADR-007 rule 2).
    pub fn show(&mut self, text: &str) -> Result<(), Error> {
        self.output
            .write_all(text.as_bytes())
            .and_then(|()| self.output.flush())
            .map_err(|source| Error::Io {
                action: "write",
                path: "standard error".to_owned(),
                source,
            })
    }

    /// Whether a question was asked.
    #[must_use]
    pub const fn asked(&self) -> bool {
        self.asked
    }

    /// Asks `prompt` until `parse` accepts an answer, at most [`ATTEMPTS`]
    /// times. After an invalid answer, shows why and asks again (004-INT-06).
    ///
    /// # Errors
    ///
    /// [`Error::InputEnded`] when standard input ends first,
    /// [`Error::NoValidAnswer`] after the last invalid answer,
    /// [`Error::AnswerTooLong`], and [`Error::Io`] when standard input
    /// cannot be read or a question cannot be written.
    pub fn ask<T>(
        &mut self,
        topic: Topic,
        prompt: &str,
        parse: impl Fn(&str) -> Result<T, String>,
    ) -> Result<T, Error> {
        self.asked = true;
        for _ in 0..ATTEMPTS {
            self.show(prompt)?;
            let reason = match self.line()? {
                Line::Ended => return Err(Error::InputEnded(topic)),
                Line::NotUtf8 => "it is not valid UTF-8".to_owned(),
                Line::Answer(answer) => match parse(&answer) {
                    Ok(value) => return Ok(value),
                    Err(reason) => reason,
                },
            };
            self.show(&format!("Invalid answer: {reason}\n"))?;
        }
        Err(Error::NoValidAnswer(topic))
    }

    /// Reads one line, never more than [`MAX_ANSWER_BYTES`] and its ending,
    /// and stops as soon as the line cannot end within the limit.
    fn line(&mut self) -> Result<Line, Error> {
        let mut bytes = Vec::new();
        self.read_line(&mut bytes, MAX_ANSWER_BYTES + 1)?;
        // After the longest answer and `\r`, only `\n` can end the line in time.
        if bytes.len() == MAX_ANSWER_BYTES + 1 && bytes.last() == Some(&b'\r') {
            self.read_line(&mut bytes, 1)?;
        }
        if bytes.is_empty() {
            return Ok(Line::Ended);
        }
        if bytes.last() == Some(&b'\n') {
            bytes.pop();
            if bytes.last() == Some(&b'\r') {
                bytes.pop();
            }
        }
        if bytes.len() > MAX_ANSWER_BYTES {
            return Err(Error::AnswerTooLong);
        }
        Ok(String::from_utf8(bytes).map_or(Line::NotUtf8, |text| {
            Line::Answer(text.trim_matches([' ', '\t']).to_owned())
        }))
    }

    /// Appends to `bytes` up to and including the next `\n`, reading at most
    /// `limit` bytes.
    fn read_line(&mut self, bytes: &mut Vec<u8>, limit: usize) -> Result<(), Error> {
        (&mut *self.input)
            .take(u64::try_from(limit).unwrap_or(u64::MAX))
            .read_until(b'\n', bytes)
            .map(|_| ())
            .map_err(|source| Error::Io {
                action: "read",
                path: "standard input".to_owned(),
                source,
            })
    }
}

/// The name, from an answer to 004-INT-03: empty takes `default`.
///
/// # Errors
///
/// Why the answer breaks the name rules (001-MAN-03), for people to read.
pub fn name(answer: &str, default: Option<&str>) -> Result<String, String> {
    match default {
        Some(default) if answer.is_empty() => Ok(default.to_owned()),
        _ => manifest::validate_name(answer)
            .map(|()| answer.to_owned())
            .map_err(|problem| {
                format!(
                    "{} cannot be the project name: {}",
                    quoted(answer),
                    problem.describe()
                )
            }),
    }
}

/// The numbers chosen in an answer to 004-INT-04, from 1 to `count`, sorted
/// and each once. Empty chooses none.
///
/// # Errors
///
/// The first word that is not one of the numbers, for people to read.
pub fn numbers(answer: &str, count: usize) -> Result<Vec<usize>, String> {
    let mut chosen = Vec::new();
    for word in answer.split([' ', '\t']).filter(|word| !word.is_empty()) {
        let number = Some(word)
            .filter(|word| word.bytes().all(|byte| byte.is_ascii_digit()))
            .and_then(|word| word.parse::<usize>().ok())
            .filter(|number| (1..=count).contains(number))
            .ok_or_else(|| format!("{} is not one of the numbers shown", quoted(word)))?;
        chosen.push(number);
    }
    chosen.sort_unstable();
    chosen.dedup();
    Ok(chosen)
}

/// The layout, from an answer to 004-INT-05.
///
/// # Errors
///
/// Which answers are valid, for people to read.
pub fn layout(answer: &str) -> Result<Layout, String> {
    if answer == "1" || answer.eq_ignore_ascii_case("single") {
        Ok(Layout::Single)
    } else if answer == "2" || answer.eq_ignore_ascii_case("monorepo") {
        Ok(Layout::Monorepo)
    } else {
        Err(format!(
            "{} is not 1, 2, single, or monorepo",
            quoted(answer)
        ))
    }
}

#[cfg(test)]
mod tests {
    use std::io;

    use super::*;
    use crate::error::Status;

    /// Asks one question over `input`; returns the result and what was shown.
    fn ask<T>(
        input: &[u8],
        parse: impl Fn(&str) -> Result<T, String>,
    ) -> (Result<T, Error>, String) {
        let mut reader = input;
        let mut shown = Vec::new();
        let result = Interview::new(&mut reader, &mut shown).ask(Topic::Layout, "Q: ", parse);
        (result, String::from_utf8(shown).expect("UTF-8 output"))
    }

    fn echo(answer: &str) -> Result<String, String> {
        Ok(answer.to_owned())
    }

    #[test]
    fn int_03_name_answers() {
        assert_eq!(name("", Some("shop")), Ok("shop".to_owned()));
        assert_eq!(name("tool", Some("shop")), Ok("tool".to_owned()));
        assert_eq!(name("tool", None), Ok("tool".to_owned()));
        assert_eq!(
            name("", None),
            Err("\"\" cannot be the project name: it is empty".to_owned())
        );
        assert_eq!(
            name("a\u{202e}b", Some("shop")),
            Err(
                "\"a\\u{202e}b\" cannot be the project name: it contains a bidirectional \
                 formatting character"
                    .to_owned()
            )
        );
        assert_eq!(
            name(&"x".repeat(101), None),
            Err(format!(
                "\"{}\" cannot be the project name: it is longer than 100 characters",
                "x".repeat(101)
            ))
        );
    }

    #[test]
    fn int_03_blank_answer_takes_the_default() {
        let (result, _) = ask(b"  \t \n", |answer| name(answer, Some("shop")));
        assert_eq!(result.ok(), Some("shop".to_owned()));
    }

    #[test]
    fn int_04_number_answers() {
        assert_eq!(numbers("", 3), Ok(Vec::new()));
        assert_eq!(numbers("3 1", 3), Ok(vec![1, 3]));
        assert_eq!(numbers("2  2\t2", 3), Ok(vec![2]));
        assert_eq!(
            numbers("1 4", 3),
            Err("\"4\" is not one of the numbers shown".to_owned())
        );
        assert_eq!(
            numbers("x", 3),
            Err("\"x\" is not one of the numbers shown".to_owned())
        );
        assert_eq!(
            numbers("1", 0),
            Err("\"1\" is not one of the numbers shown".to_owned())
        );
    }

    #[test]
    fn int_04_numbers_are_plain_digits() {
        for token in ["0", "+1", "1.0", "-1", "1,2", "99999999999999999999999"] {
            assert_eq!(
                numbers(token, 3),
                Err(format!("\"{token}\" is not one of the numbers shown")),
                "{token}"
            );
        }
        assert_eq!(numbers("01 003", 3), Ok(vec![1, 3]));
    }

    #[test]
    fn int_05_layout_answers() {
        assert_eq!(layout("1"), Ok(Layout::Single));
        assert_eq!(layout("single"), Ok(Layout::Single));
        assert_eq!(layout("2"), Ok(Layout::Monorepo));
        assert_eq!(layout("monorepo"), Ok(Layout::Monorepo));
        for answer in ["3", "both", "", "01", "single monorepo"] {
            assert_eq!(
                layout(answer),
                Err(format!("\"{answer}\" is not 1, 2, single, or monorepo")),
                "{answer}"
            );
        }
    }

    #[test]
    fn int_05_layout_words_ignore_case() {
        assert_eq!(layout("Single"), Ok(Layout::Single));
        assert_eq!(layout("MONOREPO"), Ok(Layout::Monorepo));
        assert!(layout("\u{130}single").is_err());
    }

    #[test]
    fn int_06_line_endings() {
        for input in [&b"a b\n"[..], b"a b\r\n", b"a b", b" a b \t\n"] {
            let (result, shown) = ask(input, echo);
            assert_eq!(result.ok(), Some("a b".to_owned()), "{input:?}");
            assert_eq!(shown, "Q: ");
        }
        // A lone carriage return is part of the answer.
        let (result, _) = ask(b"a\r", echo);
        assert_eq!(result.ok(), Some("a\r".to_owned()));
    }

    #[test]
    fn int_06_answer_length() {
        let longest = "x".repeat(MAX_ANSWER_BYTES);
        for ending in ["\n", "\r\n", ""] {
            let (result, _) = ask(format!("{longest}{ending}").as_bytes(), echo);
            assert_eq!(result.ok(), Some(longest.clone()), "{ending:?}");
        }
        for input in [format!("{longest}y\n"), format!("{longest}y")] {
            let (result, _) = ask(input.as_bytes(), echo);
            assert!(matches!(result, Err(Error::AnswerTooLong)));
        }
    }

    #[test]
    fn int_06_long_input_is_read_only_to_the_limit() {
        /// An endless line of `x`, counting what is read.
        struct Endless(usize);
        impl Read for Endless {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                buf.fill(b'x');
                self.0 += buf.len();
                Ok(buf.len())
            }
        }
        let mut endless = Endless(0);
        let result = {
            let mut reader = io::BufReader::with_capacity(64, &mut endless);
            let mut shown = Vec::new();
            Interview::new(&mut reader, &mut shown).ask(Topic::Name, "Q: ", echo)
        };
        assert!(matches!(result, Err(Error::AnswerTooLong)));
        assert!(endless.0 < 2 * MAX_ANSWER_BYTES, "read {} bytes", endless.0);
    }

    #[test]
    fn int_06_invalid_utf8_is_asked_again() {
        let (result, shown) = ask(b"\xff\nok\n", echo);
        assert_eq!(result.ok(), Some("ok".to_owned()));
        assert_eq!(shown, "Q: Invalid answer: it is not valid UTF-8\nQ: ");
    }

    #[test]
    fn int_06_third_invalid_answer_stops() {
        let (result, shown) = ask(b"3\nboth\nx\nsingle\n", layout);
        assert!(matches!(result, Err(Error::NoValidAnswer(Topic::Layout))));
        assert_eq!(
            shown,
            "Q: Invalid answer: \"3\" is not 1, 2, single, or monorepo\n\
             Q: Invalid answer: \"both\" is not 1, 2, single, or monorepo\n\
             Q: Invalid answer: \"x\" is not 1, 2, single, or monorepo\n"
        );
        let (result, _) = ask(b"3\nboth\nsingle\n", layout);
        assert_eq!(result.ok(), Some(Layout::Single));
    }

    #[test]
    fn int_06_ended_input_stops() {
        for input in [&b""[..], b"3\n"] {
            let (result, _) = ask(input, layout);
            assert!(matches!(result, Err(Error::InputEnded(Topic::Layout))));
        }
    }

    #[test]
    fn int_06_read_failure_is_a_runtime_error() {
        struct Failing;
        impl Read for Failing {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::other("broken"))
            }
        }
        let mut reader = io::BufReader::new(Failing);
        let mut shown = Vec::new();
        let error = Interview::new(&mut reader, &mut shown)
            .ask(Topic::Name, "Q: ", echo)
            .expect_err("a read failure");
        assert_eq!(error.status(), Status::Runtime);
        assert_eq!(
            error.to_string(),
            "error: could not read standard input: broken\n"
        );
    }

    #[test]
    fn int_06_errors_are_usage_errors() {
        for (error, message) in [
            (
                Error::InputEnded(Topic::Name),
                "error: standard input ended with no answer for the project name\n",
            ),
            (
                Error::NoValidAnswer(Topic::Exclusions),
                "error: no valid answer for the excluded directories after 3 attempts\n",
            ),
            (
                Error::NoValidAnswer(Topic::Layout),
                "error: no valid answer for the layout after 3 attempts\n",
            ),
            (
                Error::AnswerTooLong,
                "error: an answer is longer than 4,096 bytes\n",
            ),
        ] {
            assert_eq!(error.status(), Status::Usage);
            assert_eq!(error.to_string(), message);
        }
    }

    /// A reader that records whether it was read.
    struct Recording(bool);
    impl Read for Recording {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            self.0 = true;
            Ok(0)
        }
    }

    /// A writer whose every write and flush fails, as a closed pipe's does.
    struct Closed;
    impl Write for Closed {
        fn write(&mut self, _: &[u8]) -> io::Result<usize> {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }
        fn flush(&mut self) -> io::Result<()> {
            Err(io::Error::from(io::ErrorKind::BrokenPipe))
        }
    }

    #[test]
    fn int_06_failed_write_stops_before_reading() {
        let mut recording = Recording(false);
        let error = {
            let mut reader = io::BufReader::new(&mut recording);
            let mut closed = Closed;
            let mut interview = Interview::new(&mut reader, &mut closed);
            assert!(interview.show("text\n").is_err());
            interview
                .ask(Topic::Layout, "Q: ", layout)
                .expect_err("a failed write")
        };
        assert!(!recording.0, "an answer was read after a failed write");
        assert_eq!(error.status(), Status::Runtime);
        assert!(
            error
                .to_string()
                .starts_with("error: could not write standard error: "),
            "{error}"
        );
    }

    #[test]
    fn int_06_failed_reason_write_stops_before_reading_again() {
        /// Accepts the first write only.
        struct Once(bool);
        impl Write for Once {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                if std::mem::replace(&mut self.0, true) {
                    Err(io::Error::other("full"))
                } else {
                    Ok(buf.len())
                }
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut reader = &b"x\nsingle\n"[..];
        let mut once = Once(false);
        let result = Interview::new(&mut reader, &mut once).ask(Topic::Layout, "Q: ", layout);
        assert_eq!(
            result.map_err(|error| error.status()).err(),
            Some(Status::Runtime)
        );
        assert_eq!(reader, b"single\n", "the second answer was read");
    }

    #[test]
    fn int_06_carriage_return_at_the_limit() {
        let longest = "x".repeat(MAX_ANSWER_BYTES);
        let (result, _) = ask(format!("{longest}\r\n").as_bytes(), echo);
        assert_eq!(result.ok(), Some(longest.clone()));
        for input in [format!("{longest}\ry"), format!("{longest}\r")] {
            let (result, _) = ask(input.as_bytes(), echo);
            assert!(matches!(result, Err(Error::AnswerTooLong)), "{input:?}");
        }
    }

    #[test]
    fn int_06_reading_stops_when_the_line_cannot_fit() {
        /// 4,097 bytes without a line ending, then a failure, as from a pipe
        /// whose writer waits: reading on would hang or fail.
        struct Stalled(usize);
        impl Read for Stalled {
            fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
                if self.0 == 0 {
                    return Err(io::Error::other("read past the limit"));
                }
                let count = buf.len().min(self.0);
                buf.iter_mut().take(count).for_each(|byte| *byte = b'x');
                self.0 -= count;
                Ok(count)
            }
        }
        let mut reader = io::BufReader::with_capacity(64, Stalled(MAX_ANSWER_BYTES + 1));
        let mut shown = Vec::new();
        let result = Interview::new(&mut reader, &mut shown).ask(Topic::Name, "Q: ", echo);
        assert!(matches!(result, Err(Error::AnswerTooLong)));
    }

    #[test]
    fn int_06_shown_text_is_written() {
        let mut reader = &b""[..];
        let mut shown = Vec::new();
        let mut interview = Interview::new(&mut reader, &mut shown);
        assert!(!interview.asked());
        assert!(interview.show("text\n").is_ok());
        assert!(!interview.asked());
        assert!(interview.ask(Topic::Name, "Q: ", echo).is_err());
        assert!(interview.asked());
        assert_eq!(shown, b"text\nQ: ");
    }
}
