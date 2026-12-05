# Spec 004 — Technical Plan

This plan describes how to meet [spec.md](spec.md), under [ADR-007](../../docs/adr/007-questions-only-when-asked.md). The plans of Specs 001 to 003 still apply unless a section below changes them. Revised after the Codex review of the spec and this plan ([review.md](review.md), section 1).

## 1. Modules

One new module, no new dependency:

| File | Change | Requirements |
|---|---|---|
| `src/interview.rs` (new) | Reading and validating answers, writing questions, and the parser of each answer. No filesystem access: it reads from a `BufRead` and writes to a `Write` it is given. | 004-INT-03 to 004-INT-06, 004-INT-08 |
| `src/project.rs` | `init` runs the interview when it is given one, then runs again as the equivalent command | 004-INT-01, 004-INT-02, 004-INT-07 |
| `src/cli.rs` | The `--interactive` option; `run` receives standard input and passes standard error to `init` | 004-INT-01 |
| `src/main.rs` | Passes the locked standard input to `run` | 004-INT-01 |
| `src/detect.rs` | The suggested exclusion names, and which components are excludable and suggested | 004-SUG-01 |
| `src/report.rs` | The undecided message gains the suggestion and `--interactive` lines; the explanation, numbered or not, is shared with the interview; the equivalent command | 004-SUG-02, 004-INT-04, 004-INT-05, 004-INT-07 |
| `src/error.rs` | Three usage errors of the interview | 004-INT-06 |
| `skills/vegapunk/SKILL.md` (new) | The Agent Skill | 004-AGT-01 |

## 2. Technical decisions

### D-01 · Plumbing

`cli::run(args, current_dir, stdin: &mut dyn BufRead, stdout, stderr)`. `cli::run` takes `interview_streams: &mut dyn FnMut() -> Result<Streams, Error>` instead of standard input; `main` passes `files::interview_streams`, which duplicates the descriptors of standard input and standard error through `File`, because the standard library reads a descriptor not open for reading as ended input and discards writes to one not open for writing, which would hide a failure ADR-007 requires to stop the command. `dispatch` opens them only for `--interactive`, so every other command, and every diagnostic, keeps the standard library's streams. `InitOptions` gains `interactive: bool`. `dispatch` builds an `Interview` over `stdin` and `stderr` only when `--interactive` is given, and calls `project::init_interactive` with it; otherwise it calls `project::init` as before, and nothing touches `stdin`, which keeps 004-INT-01 true by construction. Tests in `cli.rs` pass `&mut &b""[..]`.

### D-02 · Reading answers and writing questions

```rust
pub struct Interview<'a> { input: &'a mut dyn BufRead, output: &'a mut dyn Write, asked: bool }
pub const MAX_ANSWER_BYTES: usize = 4096;
pub const ATTEMPTS: usize = 3;
pub enum Topic { Name, Exclusions, Layout }   // "the project name", "the excluded directories", "the layout"
impl Interview<'_> {
    pub fn show(&mut self, text: &str) -> Result<(), Error>;   // writes and flushes
    pub fn ask<T>(&mut self, topic: Topic, prompt: &str, parse: impl Fn(&str) -> Result<T, String>) -> Result<T, Error>;
    pub fn asked(&self) -> bool;
}
```

- `show` writes and flushes; any failure, broken pipe included, is `Error::Io { action: "write", path: "standard error" }` (exit 3). `ask` shows the prompt before every read, so no answer is read after a failed write (ADR-007, rule 2).
- A line is read with `read_until(b'\n')` through `take(MAX_ANSWER_BYTES + 1)`. Zero bytes is the end of input. When 4,097 bytes came without `\n`, the answer is too long unless the last byte is `\r`; then one more byte is read, and only `\n` keeps it. So a line never costs more than 4,098 bytes, and reading stops as soon as the line cannot end within the limit. The ending `\n` or `\r\n` is removed; more than 4,096 bytes remaining is `Error::AnswerTooLong`. A last line without `\n` is still an answer, and a lone `\r` is part of it.
- The answer is the line as UTF-8, with surrounding spaces and tabs removed; invalid UTF-8 is an invalid answer (`it is not valid UTF-8`).
- `ask` writes the prompt, reads, parses, and on an invalid answer writes `Invalid answer: <reason>` and a line break, then the prompt alone again, up to `ATTEMPTS` answers. A read error is `Error::Io { action: "read", path: "standard input" }` (exit 3). The end of input is `Error::InputEnded(topic)`, and the third invalid answer `Error::NoValidAnswer(topic)`, both usage errors.
- Reasons quote the answer with `text::quoted`, so control and bidirectional characters are escaped (004-INT-08).

Parsers, pure and unit-tested:

- `name(answer, default: Option<&str>) -> Result<String, String>`: empty takes the default; otherwise `manifest::validate_name`, with the problem's description as the reason.
- `numbers(answer, count) -> Result<Vec<usize>, String>`: words separated by spaces or tabs, each made of ASCII digits only, with a value from 1 to `count`; duplicates collapse; empty is none. A bad word: `"<word>" is not one of the numbers shown`.
- `layout(answer) -> Result<Layout, String>`: `1` or `single`, `2` or `monorepo`, the words ignoring ASCII case; anything else: `"<answer>" is not 1, 2, single, or monorepo`.

### D-03 · The flow of `init`

`init` is unchanged. `init_interactive` does this:

1. **Preflight**, as `init` without the interview, stopping at the first failure with the same error: the name from `--name`, if given; each `--exclude`; `within_limit` on the manifest the options give, named by `--name`, else by the directory's name if valid, else `x`; `files::ensure_absent`; `files::walk` and `detect::analyze`.
2. **Name**, if `--name` was not given: the default is the directory's name when `project_name` accepts it; ask `Topic::Name`.
3. **Excluded directories**, if `--layout` was not given, the layout is `Ambiguous(_)`, and some component is excludable: show `report::explanation(&detection, true)` and the suggestion line, then ask `Topic::Exclusions`. If the answer chose any directory, merge, sort, and deduplicate the exclusions, then walk and analyze again.
4. **Layout**, if `--layout` was not given and the layout is `Ambiguous(_)`: show `report::explanation(&detection, false)` unless step 3 was asked and answered with nothing; then ask `Topic::Layout`.
5. **Same as.** If any question was asked, `finish` shows `Same as: ` and `report::equivalent(...)` after its checks.
6. **The equivalent command,** in `finish`: check the size of the manifest the decisions give; show `Same as:`; then check that `files::identity(root)`, the device and inode of the entry at `root` (not followed through a symbolic link) recorded after the first walk, has not changed, a failed read being left to `init`; and call `init` without the interview, with the decided options. Its result is the result. A walk that fails after step 3 goes straight to `finish` with the decisions made so far, so the error is the equivalent command's.

Step 6 repeats the checks of step 1 and walks once more. That is the price of the equivalence ADR-007 promises: whatever the tree became while the person answered, the result is the equivalent command's.

### D-04 · Excludable and suggested directories

`detect.rs` holds `pub const SUGGESTED_NAMES: [&str; 14]`, sorted and lowercase, with no name that detection skips, and two functions over `Detection::components`:

- `pub fn excludable(components: &[Component]) -> Vec<&str>`: every component path other than `.` that is valid UTF-8 and passes `manifest::validate_exclude`, in the order of the components.
- `pub fn suggested(components: &[Component]) -> Vec<&str>`: the excludable paths with a `/`-separated component equal to one of the names under `eq_ignore_ascii_case`.

Components are sorted, so both results are too. The numbers of the interview are positions in `excludable`.

### D-05 · Messages

`report.rs` splits the undecided message into the explanation (the reason line, the gaps when incomplete, and the rows) and the answers:

- `pub fn explanation(detection, numbered: bool) -> String`. With `numbered`, each excludable directory gets a right-aligned number in a column before its path, in the order shown, and the other components get blanks; the rows are otherwise those of the message.
- `undecided` keeps its text and adds, when there are suggested exclusions, the line `By their names, these may be examples or test fixtures: ` with the paths, shown as in the rows and separated by `, `, after the generic exclusion command; then, in every case, `Or answer one question at a time:` and `  vegapunk init --interactive<options>`, where `<options>` is the same repeated options as the other commands.
- `pub fn equivalent(layout: Option<Layout>, name: &str, exclude: &[String], json: bool) -> String`: `vegapunk init[ --layout <v>] --name=<name>[ --exclude=<p>…][ --json]`, with `shell()` quoting, as the suggested commands write them.

The transcript of AC-001, exactly, with the answers in brackets (they are not echoed when input is piped):

```
Project name [shop]: [enter]
Projects were found in more than one directory, and no workspace file declares them:
  1  api             Rust      api/Cargo.toml
  2  examples/demo   Node.js   examples/demo/package.json
  3  web             Node.js   web/package.json
Which of these directories are not part of the project, such as examples or test fixtures?
Suggested by their names: 2
Numbers separated by spaces, or nothing for none: [2]
Projects were found in more than one directory, and no workspace file declares them:
  api   Rust      api/Cargo.toml
  web   Node.js   web/package.json
Is this one project or a monorepo?
  1  single     one project
  2  monorepo   several projects in one repository
Answer with a number or a name: [monorepo]
Same as: vegapunk init --layout monorepo --name='shop' --exclude='examples/demo'
```

The `Suggested by their names:` line lists the numbers separated by spaces and is omitted when there are none. After an invalid answer, the transcript has `Invalid answer: <reason>` and a line break, then the prompt alone; with piped answers, the reason follows the prompt on the same line.

### D-06 · Errors

| Variant | Message | Status |
|---|---|---|
| `InputEnded(Topic)` | `error: standard input ended with no answer for the project name` | 2 |
| `NoValidAnswer(Topic)` | `error: no valid answer for the layout after 3 attempts` | 2 |
| `AnswerTooLong` | `error: an answer is longer than 4,096 bytes` | 2 |

Read and write failures reuse `Error::Io` (`could not read standard input`, `could not write standard error`). The exit-code table of `docs/cli.md` lists the new errors.

### D-07 · The skill and its test

`skills/vegapunk/SKILL.md` follows the Agent Skills format: YAML front matter between `---` lines with `name` and `description`, then Markdown. A unit test in `src/cli.rs` reads it with `include_str!`, checks the front matter line by line (no YAML dependency), collects every line of a fenced block that starts with `vegapunk `, requires at least three, and passes each to `command().try_get_matches_from` after splitting it into words as a POSIX shell does for unquoted words and single quotes, the only quoting the skill uses; a line with any other shell syntax fails the test. The skill's commands never include `--interactive`. The README says how to give the skill to an agent: copy `skills/vegapunk` into the agent's skills directory, or point the project's `AGENTS.md` at it.

### D-08 · Documentation in each task

`tests/docs.rs` compares the README's transcripts, `init --help`, and the module map with the code, so each task updates the documents its change touches: AI-001 the README's undecided transcript, if any, and `docs/cli.md`'s message; AI-002 the module map in `AGENTS.md` and `docs/architecture.md`; AI-003 the `init` usage in `docs/cli.md`. AI-006 writes the rest and audits all of it.

### D-09 · Testing

- Unit tests in `src/interview.rs`: each parser; line reading with `\n`, `\r\n`, no ending, a lone `\r`, 4,096 and 4,097 bytes, 4,096 bytes and `\r\n`, invalid UTF-8, end of input; an endless line read only to the limit; three attempts; escaped reasons; failed writes stop before any read.
- Unit tests in `src/detect.rs` for the excludable and suggestion rules, and the docs test comparing `SUGGESTED_NAMES` with `docs/project.md`.
- Unit tests in `src/report.rs` for the numbered explanation, the new message lines, and the equivalent command.
- Unit tests in `src/project.rs` for the order of checks with an interview whose input would answer everything (AC-006), with a reader that records whether it was read.
- Black-box tests in a new `tests/interview.rs`, with standard input piped and a timeout on every child, for AC-001 to AC-012; AC-005's killed process and AC-012's changing tree interleave with the child by reading its standard error until a prompt appears.
- Every existing test of the undecided message gains the new lines.
- AC-014's audit, AC-015's agent evaluation, AC-016's dogfooding, and AC-017's evaluations are recorded in `review.md`: mutation testing restricted to this spec's lines, coverage, and up to two Codex rounds on the code.

## 3. Risks

| Risk | Mitigation |
|---|---|
| A question waits forever in an agent's session | Vegapunk asks only with `--interactive`; the skill never uses it; ended input is an error; a question nobody can see stops the command |
| Unbounded or endless input, such as `yes \| vegapunk init --interactive` | Each line is bounded at 4,098 bytes and each question at three answers |
| A suggestion is wrong, such as a real package named `demo` | Suggestions are listed as candidates, never applied without an answer, and the message has no command that applies them all |
| A path cannot be given to `--exclude` | Only excludable directories are numbered or suggested; the rest are shown escaped and unnumbered |
| Questions and the report mix on one terminal | Questions go to standard error and the report to standard output, which can be redirected apart |
| The interview drifts from the options | It ends by running the equivalent command, so the two cannot differ |
| An agent following the skill trusts repository text or runs repository code | The skill bounds inspection to reading files inside the project, and AC-015 evaluates it against a hostile README |
