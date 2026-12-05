# Spec 004 — Tasks

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement these tasks one at a time. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `vegapunk init --interactive` asks only what detection could not settle (the name, the excluded directories, the layout), each answer adapting the next question, and ends as its equivalent command; the undecided message suggests exclusions by name; an Agent Skill teaches coding agents the same adoption.

**Architecture:** a new module `interview` reads bounded answers from a `BufRead` and writes questions to a `Write`, with pure parsers for each answer. `project::init` runs it after its checks, then runs again as the equivalent command ([ADR-007](../../docs/adr/007-questions-only-when-asked.md)). `detect` holds the excludable and suggestion rules; `report` shares the explanation of an undecided layout between the error and the interview.

**Tech stack:** as in Spec 001. No new dependency.

**Spec:** [spec.md](spec.md) (what), [plan.md](plan.md) (how), and ADR-007. Read all three before any task. Plan decisions are cited as D-NN.

Each task is one reviewable change. A task is done only when its **Done when** conditions are verified, not when its files exist. **Status** records the verified state; evidence goes in [review.md](review.md). **Sizes:** `S` is up to half a session, `M` about one session.

## Global constraints

- Every constraint of [Spec 001's tasks](../001-project-manifest/tasks.md#global-constraints) still applies: `scripts/check` after every task, the lints, no environment variables, network, or child processes in Vegapunk itself, fixtures built in code.
- Test names start with the requirement ID: `int_04_...` for 004-INT-04, `sug_01_...`, `agt_01_...`, and `s004_doc_01_...`.
- Every child process in a test has a timeout; children under coverage get `LLVM_PROFILE_FILE=/dev/null`.
- Each task updates the documents its change touches, so that `scripts/check` passes after it (D-08); AI-006 writes the rest and audits all of it.
- Local commits and pushes to the goal's branch are authorized (2026-12-05); never merge without the maintainer.

## Review focus

Inputs the spec implies but no acceptance criterion names. Each has a test in the task listed.

1. An answer of only spaces to the name question takes the default (AI-002 `int_03_blank_answer_takes_the_default`).
2. Numbers are plain decimal digits: `0`, `+1`, `1.0`, and `-1` are invalid, and `01` is 1 (AI-002 `int_04_numbers_are_plain_digits`).
3. The layout words ignore ASCII case: `Single` and `MONOREPO` are accepted (AI-002 `int_05_layout_words_ignore_case`).
4. Ten or more numbered directories keep the rows aligned, with the numbers right-aligned (AI-001 `int_04_numbers_are_right_aligned`).
5. A line of exactly 4,096 bytes followed by `\r\n` is a valid answer, and 4,096 bytes followed by `\r` and another byte is too long (AI-002 `int_06_carriage_return_at_the_limit`).

## Dependency graph

```mermaid
graph LR
  AI001[AI-001 Suggestions and messages] --> AI003[AI-003 The interview in init]
  AI002[AI-002 Reading answers] --> AI003
  AI003 --> AI004[AI-004 Black-box tests]
  AI004 --> AI006[AI-006 Documentation]
  AI005[AI-005 Agent Skill] --> AI006
  AI006 --> AI007[AI-007 Close-out]
```

AI-001, AI-002, and AI-005 can run in parallel.

## Backlog

### Task 1 · AI-001 · Suggestions and messages

- **Status:** Done. The new tests were red as compile failures (no `excludable`, `explanation`, or `equivalent`). Every existing test and copy of the undecided message (the README, `docs/cli.md`, `tests/project.rs`) gained the new lines in the same commit. `vendor` left the suggested names in AI-004, because detection never enters it.
- **Depends on:** nothing
- **Size:** M
- **Covers:** 004-SUG-01, 004-SUG-02, and the shown parts of 004-INT-04, 004-INT-05, and 004-INT-07 (D-04, D-05)
- **Deliverables:** `src/detect.rs`, `src/report.rs`; `docs/cli.md`'s undecided message and any README transcript of it.

**Interfaces (produces):** `detect::SUGGESTED_NAMES: [&str; 14]`; `detect::excludable(&[Component]) -> Vec<&str>`; `detect::suggested(&[Component]) -> Vec<&str>`; `report::explanation(&Detection, numbered: bool) -> String`; `report::equivalent(Option<Layout>, &str, &[String], bool) -> String`.

- [x] **Step 1: Write the failing tests:** `sug_01_suggested_by_path_component` (AC-008's tree; case ignored for ASCII only; `.` never); `int_04_excludable_directories` (control and bidirectional characters, invalid UTF-8, 256 characters: not excludable); `sug_02_message_lists_the_suggestions`; `sug_02_message_ends_with_interactive` (every undecided reason, with `--name`, `--exclude`, and `--json` repeated; AC-013); `int_04_numbered_explanation` (numbers before each excludable directory only); `int_04_numbers_are_right_aligned` (ten directories); `int_07_equivalent_command` (with and without a layout, exclusions, `--json`, a name with `'`).
- [x] **Step 2: Run** `cargo test --locked --lib`: failures.
- [x] **Step 3: Implement** D-04 and D-05; update the existing tests of the undecided message.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Suggest exclusions by name and offer the interview`.

**Done when:** the tests pass and every existing test of the undecided message expects the new lines.

### Task 2 · AI-002 · Reading answers

- **Status:** Done. Red as compile failures. After the spec review, the tests for failed writes and early stopping were rewritten first; `int_06_reading_stops_when_the_line_cannot_fit` was checked to fail with the earlier read limit of 4,098 bytes before the fix.
- **Depends on:** nothing
- **Size:** M
- **Covers:** 004-INT-06, 004-INT-08, and the parsers of 004-INT-03 to 004-INT-05 (D-02, D-06)
- **Deliverables:** `src/interview.rs`, `src/error.rs`, `src/lib.rs`; the module map in `AGENTS.md` and `docs/architecture.md`.

**Interfaces (produces):** `Interview::new(&mut dyn BufRead, &mut dyn Write)`, `show`, `ask`, `asked`; `Topic`; `interview::{name, numbers, layout}`; `Error::{InputEnded, NoValidAnswer, AnswerTooLong}`.

- [x] **Step 1: Write the failing tests:** `int_03_name_answers` (default, no default, invalid with the reason, U+202E escaped); `int_03_blank_answer_takes_the_default`; `int_04_number_answers` (empty, several, duplicates, out of range); `int_04_numbers_are_plain_digits`; `int_05_layout_answers`; `int_05_layout_words_ignore_case`; `int_06_line_endings` (`\n`, `\r\n`, none, a lone `\r`); `int_06_answer_length` (4,096 accepted, 4,097 an error); `int_06_long_input_is_read_only_to_the_limit`; `int_06_carriage_return_at_the_limit`; `int_06_invalid_utf8_is_asked_again`; `int_06_third_invalid_answer_stops`; `int_06_ended_input_stops`; `int_06_read_failure_is_a_runtime_error`; `int_06_failed_write_stops_before_reading` (a recording reader is never read); the messages and statuses of the three errors.
- [x] **Step 2: Run** `cargo test --locked --lib interview`: failures.
- [x] **Step 3: Implement** D-02 and D-06.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Read and validate interview answers`.

**Done when:** the tests pass.

### Task 3 · AI-003 · The interview in `init`

- **Status:** Done, with one deviation. Red as compile failures (no `init_interactive`, no `interactive` option). The interview is a separate function, `project::init_interactive`, instead of an `Option<&mut Interview>` argument of `init`: `init` and its callers stay unchanged, and the last step calls `init` itself, which is how plan D-03 makes the equivalence hold. Plan D-01 says so now.
- **Depends on:** AI-001, AI-002
- **Size:** M
- **Covers:** 004-INT-01, 004-INT-02, 004-INT-03 to 004-INT-05 in `init`, 004-INT-07 (D-01, D-03)
- **Deliverables:** `src/cli.rs`, `src/main.rs`, `src/project.rs`; the `init` usage in `docs/cli.md`.

- [x] **Step 1: Write the failing tests** in `src/project.rs` and `src/cli.rs`: `int_02_checks_come_before_questions` (existing `.vegapunk`, invalid `--exclude`, an oversized manifest from the options, unlistable directory: no question written and no answer read); `int_07_ends_as_the_equivalent_command` (the final run's error when `.vegapunk` appears during the interview); `int_01_without_the_option_input_is_not_read` (the input reader is left untouched); `int_01_option_is_parsed` (`--interactive` alone and with every other option).
- [x] **Step 2: Run** `cargo test --locked --lib`: failures.
- [x] **Step 3: Implement** D-01 and D-03.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Ask what detection cannot settle with init --interactive`.

**Done when:** the tests pass and every existing test still passes unchanged, except those of the undecided message changed in AI-001.

### Task 4 · AI-004 · Black-box tests

- **Status:** Done. Twelve black-box tests. Their first run failed twice, on real problems: `vendor/lib` was never a component, because detection skips `vendor` (the name left the list, and a unit test keeps skipped names out); and a standard error opened read-only does not fail writes, because the Rust standard library discards writes to a bad standard stream (documented as a known limitation; AC-011 uses a pipe with no reader). The ended-input message was reworded for grammar. Tests that passed at once are acceptance tests written after the code; mutation testing in AI-007 checks that they bite.
- **Depends on:** AI-003
- **Size:** M
- **Covers:** 004-INT-01 to 004-INT-08 and 004-SUG-02 end to end; AC-001 to AC-012
- **Deliverables:** `tests/interview.rs`.

- [x] **Step 1: Write the black-box tests,** one or more per criterion, with standard input piped and a timeout: `int_01_full_interview` (AC-001, the exact transcript, and the equivalent command run in a second copy); `int_05_layout_settled_by_exclusions` (AC-002); `int_03_only_the_name` (AC-003, three runs); `int_06_invalid_answers` (AC-004, three runs); `int_06_ended_long_and_killed` (AC-005); `int_02_checks_before_questions` (AC-006); `sug_02_without_the_option` (AC-007); `sug_01_suggestions` (AC-008); `int_08_hostile_directory_names` (AC-009); `int_04_incomplete_detection` (AC-010); `int_06_failed_question_write` (AC-011); `int_07_tree_changes_during_the_interview` (AC-012).
- [x] **Step 2: Run** `cargo test --locked --test interview`. Tests that pass at once are acceptance tests written after the code; mutation testing in AI-007 checks that they bite.
- [x] **Step 3: Run** `scripts/check`. **Commit:** `Test the interview end to end`.

**Done when:** every criterion from AC-001 to AC-012 has a passing black-box test.

### Task 5 · AI-005 · Agent Skill

- **Status:** Done. Red as a compile failure (no skill file). A misspelled option in a fenced example was checked to fail the test.
- **Depends on:** nothing
- **Size:** S
- **Covers:** 004-AGT-01, AC-013 (D-07)
- **Deliverables:** `skills/vegapunk/SKILL.md`, a test in `src/cli.rs`.

- [x] **Step 1: Write the failing test:** `agt_01_skill_front_matter_and_commands` (at least three examples; a line with shell syntax other than single quotes fails).
- [x] **Step 2: Run** it: it fails, because the file does not exist.
- [x] **Step 3: Write** the skill.
- [x] **Step 4: Run** the test and `scripts/check`. **Commit:** `Add an Agent Skill for adopting a repository`.

**Done when:** the test passes.

### Task 6 · AI-006 · Documentation

- **Status:** Done. `s004_doc_01_suggested_names_match_docs` was red before the section existed. Two more docs tests compare the transcript in `docs/cli.md` and the README's interview with the binary's output. The audit (review section 2) fixed three statements.
- **Depends on:** AI-004, AI-005
- **Size:** M
- **Covers:** 004-DOC-01, AC-014
- **Deliverables:** `docs/cli.md`, `docs/project.md`, `docs/security.md`, `docs/architecture.md`, `docs/adr/README.md` (ADR-007), `AGENTS.md`, `docs/roadmap.md`, `README.md`; the docs test in `src/detect.rs`.

- [x] **Step 1: Write the failing test:** `s004_doc_01_suggested_names_match_docs`.
- [x] **Step 2: Write** the documents.
- [x] **Step 3: Audit** `docs/cli.md`, `docs/security.md`, ADR-007, and the skill against the code and the tests, and record it in review.md.
- [x] **Step 4: Run** `scripts/check`. **Commit:** `Document the interview and the skill`.

**Done when:** the docs tests pass and the audit is recorded.

### Task 7 · AI-007 · Close-out

- **Status:** Done. Dogfooding, the agent evaluation, traceability (12 of 12), mutation testing, coverage, both code-review rounds, and the acceptance table are recorded (review sections 3 to 7). The branch is pushed as draft pull request [#5](https://github.com/VegapunkOS/vegapunk/pull/5), stacked on #4; ratifying ADR-007 is the maintainer's, by merging.
- **Depends on:** AI-006
- **Size:** M
- **Covers:** AC-015, AC-016, AC-017
- **Deliverables:** `review.md`.

- [x] The agent evaluation (AC-015) and dogfooding (AC-016).
- [x] Traceability: every requirement ID has a test named after it.
- [x] Mutation testing restricted to this spec's lines, and coverage.
- [x] Up to two Codex review rounds on the code; each finding fixed test first or accepted with a reason.
- [x] Push, the pull request, and CI.

**Done when:** every acceptance criterion has its evidence in review.md.
