# Spec 004 — Technical Plan

This plan describes how to meet [spec.md](spec.md). The plans of Specs 001 to 003 still apply unless a section below changes them.

## 1. Modules

One new module, no new dependency:

| File | Change | Requirements |
|---|---|---|
| `src/interview.rs` (new) | Reading and validating answers, the questions' texts, and the parsers of each answer. No filesystem access: it reads from a `BufRead` and writes to a `Write` it is given. | 004-INT-03 to 004-INT-06, 004-INT-08 |
| `src/project.rs` | `init` runs the interview when it is given one, between the checks and the creation | 004-INT-01, 004-INT-02, 004-INT-07 |
| `src/cli.rs` | The `--interactive` option; `run` receives standard input and passes standard error to `init` | 004-INT-01 |
| `src/main.rs` | Passes the locked standard input to `run` | 004-INT-01 |
| `src/detect.rs` | The suggested exclusion names and `suggested(&[Component])` | 004-SUG-01 |
| `src/report.rs` | The undecided message gains the suggestion and `--interactive` lines; the explanation and the rows, numbered or not, are shared with the interview; the equivalent command | 004-SUG-02, 004-INT-04, 004-INT-05, 004-INT-07 |
| `src/error.rs` | Three usage errors of the interview | 004-INT-06 |
| `skills/vegapunk/SKILL.md` (new) | The Agent Skill | 004-AGT-01 |

## 2. Technical decisions

### D-01 · Plumbing

`cli::run(args, current_dir, stdin: &mut dyn BufRead, stdout, stderr)`. `main` passes `std::io::stdin().lock()`. `InitOptions` gains `interactive: bool`. `dispatch` builds an `Interview` over `stdin` and `stderr` only when `--interactive` is given, and passes `Option<&mut Interview>` to `project::init`; without it, nothing touches `stdin`, which keeps 004-INT-01 true by construction. Tests in `cli.rs` pass `&mut &b""[..]`.

### D-02 · Reading answers

```rust
pub struct Interview<'a> { input: &'a mut dyn BufRead, output: &'a mut dyn Write, asked: bool }
pub const MAX_ANSWER_BYTES: usize = 4096;
pub const ATTEMPTS: usize = 3;
pub enum Topic { Name, Exclusions, Layout }   // "the project name", "the excluded directories", "the layout"
impl Interview<'_> {
    pub fn show(&mut self, text: &str);                     // writes and flushes; a failed write is ignored
    pub fn ask<T>(&mut self, topic: Topic, prompt: &str, parse: impl Fn(&str) -> Result<T, String>) -> Result<T, Error>;
    pub fn asked(&self) -> bool;
}
```

- A line is read with `read_until(b'\n')` through `take(MAX_ANSWER_BYTES + 3)`, so a line never costs more than 4,099 bytes of memory. Zero bytes is the end of input. The ending `\n` or `\r\n` is removed; more than 4,096 bytes remaining, or 4,099 bytes read with no `\n`, is `Error::AnswerTooLong`. A last line without `\n` is still an answer.
- The answer is the line as UTF-8, with surrounding spaces and tabs removed; invalid UTF-8 is an invalid answer (`it is not valid UTF-8`).
- `ask` writes the prompt, reads, parses, and on an invalid answer writes `Invalid answer: <reason>` and asks again, up to `ATTEMPTS` answers. A read error is `Error::Io { action: "read", path: "standard input" }` (exit 3). The end of input is `Error::InputEnded(topic)`, and the third invalid answer `Error::NoValidAnswer(topic)`, both usage errors.
- Reasons quote the answer with `text::quoted`, so control and bidirectional characters are escaped (004-INT-08).

Parsers, pure and unit-tested:

- `name(answer, default: Option<&str>) -> Result<String, String>`: empty takes the default; otherwise `manifest::validate_name`, with the problem's description as the reason.
- `numbers(answer, count) -> Result<Vec<usize>, String>`: tokens separated by spaces or tabs, each made of ASCII digits only, with a value from 1 to `count`; duplicates collapse; empty is none. A bad token: `'<token>' is not one of the numbers shown`.
- `layout(answer) -> Result<Layout, String>`: `1` or `single`, `2` or `monorepo`, the words ignoring ASCII case; anything else: `answer 1, 2, single, or monorepo`.

### D-03 · The flow of `init`

Without an interview, `init` is unchanged. With one:

1. The name from `--name`, if given, and each `--exclude`, validated as today.
2. `files::ensure_absent`, then `files::walk` and `detect::analyze`.
3. If `--name` was not given: the default is the directory's name when `project_name` accepts it; ask `Topic::Name`.
4. If `--layout` was not given and the layout is `Ambiguous(SeveralProjects)`: show the numbered explanation, ask `Topic::Exclusions`; add the chosen paths, sort and deduplicate, and walk and analyze again if any was added.
5. If `--layout` was not given and the layout is `Ambiguous(_)`: show the explanation unless step 4 was answered with nothing, then ask `Topic::Layout`.
6. If any question was asked, show `Same as: ` and the equivalent command.
7. `within_limit` on the rendered manifest, then create and report as today, with the last detection and findings.

The checks of step 1 and 2 keep their messages; only the manifest size moves after the questions, because the answers decide it (004-INT-02).

### D-04 · Suggestions

`detect.rs` holds `pub const SUGGESTED_NAMES: [&str; 15]`, sorted, and `pub fn suggested(components: &[Component]) -> Vec<&RelPath>`: every component path other than `.` with a `/`-separated component equal to one of the names under `eq_ignore_ascii_case`. Components are already sorted, so the result is too.

### D-05 · Messages

`report.rs` splits the undecided message into the explanation (the reason line, the gaps when incomplete, and the rows) and the answers:

- `pub fn explanation(detection, numbered: bool) -> String`. With `numbered`, each component directory other than `.` gets a right-aligned number column before its path, in the order shown, and `.` gets blanks; the rows are otherwise the same.
- `undecided` keeps its text and adds, for `SeveralProjects` with suggestions, `These look like examples or test fixtures:` and the command that excludes them, `vegapunk init --exclude='<a>' --exclude='<b>'…`, followed by `--name` and `--json` when given (the suggested directories merged with those already excluded, sorted, once), then in every case `Or answer one question at a time:` and `  vegapunk init --interactive<options>`.
- `pub fn equivalent(layout: Option<Layout>, name: &str, exclude: &[String], json: bool) -> String`: `vegapunk init[ --layout <v>] --name='<name>'[ --exclude='<p>'…][ --json]`, with `shell()` quoting.

The questions, exactly:

```
Project name [shop]: 
Which directories are not part of the project, such as examples or test fixtures?
Suggested by their names: 2
Numbers separated by spaces, or nothing for none: 
Is this one project or a monorepo?
  1  single     one project
  2  monorepo   several projects in one repository
Answer 1 or 2: 
```

The `Suggested by their names:` line lists the numbers separated by spaces and is omitted when there are none.

### D-06 · Errors

| Variant | Message | Status |
|---|---|---|
| `InputEnded(Topic)` | `error: standard input ended before the project name was answered` | 2 |
| `NoValidAnswer(Topic)` | `error: no valid answer for the layout after 3 attempts` | 2 |
| `AnswerTooLong` | `error: an answer is longer than 4,096 bytes` | 2 |

A read failure reuses `Error::Io`. The exit-code table of `docs/cli.md` lists the three new usage errors.

### D-07 · The skill and its test

`skills/vegapunk/SKILL.md` follows the Agent Skills format: YAML front matter between `---` lines with `name` and `description`, then Markdown. A unit test in `src/cli.rs` reads it with `include_str!`, checks the front matter line by line (no YAML dependency), and passes every line of a fenced block that starts with `vegapunk ` to `command().try_get_matches_from`, after splitting it into words with single quotes honored. The skill's commands never include `--interactive`.

### D-08 · Testing

- Unit tests in `src/interview.rs`: each parser; line reading with `\n`, `\r\n`, no ending, 4,096 and 4,097 bytes, invalid UTF-8, end of input; three attempts; escaped reasons.
- Unit tests in `src/detect.rs` for the suggestion rule, and the docs test comparing `SUGGESTED_NAMES` with `docs/project.md`.
- Unit tests in `src/report.rs` for the numbered explanation, the new message lines, and the equivalent command.
- Unit tests in `src/project.rs` for the order of checks with an interview whose input would answer everything (AC-006).
- Black-box tests in a new `tests/interview.rs`, with standard input piped and a timeout on every child, for AC-001 to AC-010; AC-005's killed process is a child killed after the name question appears on its standard error.
- Every existing test of the undecided message gains the `--interactive` lines.
- AC-012's audit, AC-013's agent evaluation, AC-014's dogfooding, and AC-015's evaluations are recorded in `review.md`: mutation testing restricted to this spec's lines, coverage, and up to two Codex rounds on the code.

## 3. Risks

| Risk | Mitigation |
|---|---|
| A question waits forever in an agent's session | Vegapunk asks only with `--interactive`; the skill never uses it; ended input is an error |
| Unbounded or endless input, such as `yes \| vegapunk init --interactive` | Each answer is bounded at 4,096 bytes and each question at three answers |
| A suggestion is wrong, such as a real package named `demo` | A suggestion is never applied without an answer, and the message calls it a suggestion |
| Questions and the report mix on one terminal | Questions go to standard error and the report to standard output, which can be redirected apart |
| The interview drifts from the options | The equivalent command is printed and tested to create the same manifest and report |
