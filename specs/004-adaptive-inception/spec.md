# Spec 004 — Adaptive Project Inception

| Field | Value |
|---|---|
| Status | Drafted under the maintainer's delegation (2026-12-05) |
| Phase | 01 — Project Inception |
| Goal | Goal 005 — Adaptive Project Inception |
| Target release | Part of v0.1 (Project Foundation; see the [roadmap](../../docs/roadmap.md#3-releases)) |
| Depends on | [Spec 001](../001-project-manifest/spec.md), [Spec 002](../002-project-configuration/spec.md), [Spec 003](../003-repository-discovery/spec.md); [ADR-001](../../docs/adr/001-deterministic-core.md) rules 2, 3, 5, and 6; [ADR-005](../../docs/adr/005-manifest-updates.md) |
| Decisions | No new ADR: this spec applies ADR-001's rules to the interview. The manifest schema and the reports' JSON format version stay 0. |
| Plan | [plan.md](plan.md) |
| Tasks | [tasks.md](tasks.md) |

## 1. Goal

Let a person adopt a project in one guided run. `vegapunk init --interactive` asks only what detection could not settle, adapts each question to the answers before it, and records the answers exactly as the equivalent options would. Let a coding agent run the same adoption with the person, starting from Vegapunk's suggestions and its own reading of the repository.

## 2. Context

- **Scope set under delegation.** On 2026-12-05 the maintainer asked Claude to keep building until a goal needs research only the maintainer can provide. Phase 01 of the roadmap lists the adaptive interview (INC-03), non-interactive initialization (INC-04), and legacy adoption (INC-10). Its definition of done asks Vegapunk to adopt an existing project, to identify what it knows and what it does not, and to preserve the user's decisions.
- **Ask each thing when a capability needs it.** The research behind Phase 01 sketched an interview that also asks what the project is ("What are you building?"), its task tracker, and its coding agent, with "Other", "None", "Auto-detect", and "Decide later" as answers. The tracker and the agent are first used in phases 03 and 04. What the project is decides which capability profiles apply (goal 007), whose catalog and applicability rules come from research R03, which is not yet in this repository. Asking now would record answers whose allowed values nothing defines. This spec therefore asks only for the decisions that exist today: the name, the excluded directories, and the layout. Goal 007 adds the question about what the project is to the same interview, from R03.
- **The interview follows ADR-001.** Deciding which directories are examples or test fixtures is reasoning about the repository. Vegapunk prepares it deterministically: it lists the components, suggests exclusions from directory names alone ([ADR-006](../../docs/adr/006-discovery-reads-names.md), rule 1), and states each question with its allowed answers. A person answers through `--interactive`; a coding agent may read the directories, which Vegapunk does not, and proposes answers to the person. Either way, `vegapunk init` validates the answers as it validates options (ADR-001, rule 2). The Agent Skill this spec ships is the portable instruction ADR-001 rule 3 calls for.
- **No prompt without the option (decided under delegation).** Vegapunk never decides on its own to ask, not even when standard input is a terminal. Some agent harnesses run commands in a pseudo-terminal, where an unexpected question would wait forever, and the same invocation must behave the same everywhere (ADR-001, rules 5 and 6). `--interactive` is the explicit request, and every answer remains available as an option.

## 3. Scope

### In scope

- `vegapunk init --interactive`: the questions, how answers are read and validated, and the equivalent command it prints.
- Suggested exclusions, from directory names, in the interview and in the message of an undecided layout.
- An Agent Skill, `skills/vegapunk/SKILL.md`, that teaches a coding agent to adopt a repository with Vegapunk on a person's behalf.

### Out of scope

| Excluded | Where it belongs |
|---|---|
| What the project is, its task tracker, its coding agent | Goal 007, with research R03, for what the project is; phases 03 and 04 for the tracker and the agent |
| Asking without `--interactive`, for example because standard input is a terminal | Never (section 2) |
| Questions from `vegapunk config` | A later increment, if people need them; `config` already takes one decision per command |
| Questions in a JSON form for agents | A later increment, if an agent needs them; the message of an undecided layout and the skill are enough today |
| Writing sections into a managed repository's `AGENTS.md`, or installing the skill there | A later increment: it writes files Vegapunk does not own, a trust-boundary decision |
| Reading files to make suggestions | Never under ADR-006: suggestions come from names; an agent may read, Vegapunk does not |
| A confirmation question before the manifest is created | Not needed: the last answer is the confirmation, and interrupting init before it leaves nothing behind |

## 4. Definitions

| Term | Meaning |
|---|---|
| Interview | The questions `vegapunk init --interactive` asks, in order, each only when needed. |
| Answer | One line read from standard input, without its line ending and without surrounding spaces and tabs. |
| Suggested exclusion | A component directory whose name, or the name of a directory above it, says that it may be an example, a test fixture, or vendored code (004-SUG-01). |
| Equivalent command | The `vegapunk init` command, without `--interactive`, that records the same decisions as the interview. |

Terms defined in Specs 001 to 003 keep their meaning.

## 5. Requirements

Test names follow Spec 001's rule. Where an earlier spec uses the same prefix (DOC), the name starts with `s004_`.

### 5.1 Interview

| ID | Requirement |
|---|---|
| 004-INT-01 | `vegapunk init --interactive` runs the interview. Without `--interactive`, `init` never reads standard input and behaves as Spec 003 defines, except for the message changes of 004-SUG-02. Questions and what they show go to standard error; answers are read from standard input, one line each, whether or not either is a terminal. `--interactive` combines with every other option of `init`, and a decision given by an option is not asked. |
| 004-INT-02 | Before the first question, `init --interactive` makes the checks `init` makes without it, in the same order, except the manifest size: the name from `--name`, when given; each `--exclude`; that nothing named `.vegapunk` exists; and that the directory can be listed. A failure stops it before any question, with the same message and exit code. Then it asks, in this order and each only when needed: the name (004-INT-03), the excluded directories (004-INT-04), and the layout (004-INT-05). After the last answer it checks the manifest size, then creates the manifest and prints the report as `init` does without `--interactive`. |
| 004-INT-03 | The name is asked when `--name` is not given: `Project name [<default>]: `, where the default is the directory's name when it follows the name rules; an empty answer takes it. When the directory's name does not follow them, the question is `Project name: ` and an empty answer is invalid. An answer must follow the name rules (001-MAN-03, 003-REP-03). |
| 004-INT-04 | The excluded directories are asked when `--layout` is not given and detection finds projects in more than one directory with no workspace declaration. The question shows the components as the message of an undecided layout does, with a number before each component directory other than `.`, and names the numbers of the suggested exclusions (004-SUG-01). The answer is any of those numbers, in decimal digits and separated by spaces, or nothing for none. The chosen directories join the excluded directories, and detection runs again before the next question. |
| 004-INT-05 | The layout is asked when `--layout` is not given and the layout is still undecided, for any reason but that there are no projects. Unless the previous question was the excluded directories answered with nothing, it first shows why, as the message of an undecided layout does, with the gaps when detection is incomplete. The answer is `1` or `single`, or `2` or `monorepo`, the words ignoring the case of ASCII letters. |
| 004-INT-06 | An invalid answer is followed by one line saying why, and the question again. `init` stops, creates nothing, and exits with code 2 when a question gets a third invalid answer, when standard input ends before a question is answered, or when an answer is longer than 4,096 bytes; and with code 3 when standard input cannot be read. An answer that is not valid UTF-8 is invalid. Nothing is created before the last answer, so interrupting `init` while it asks leaves nothing behind. |
| 004-INT-07 | When the interview asked at least one question, `init` prints on standard error, after the last answer and before creating the manifest, `Same as: ` and the equivalent command: `vegapunk init`, then `--layout <value>` when a layout was decided, `--name=<name>`, each excluded directory as `--exclude=<path>`, sorted and each once, and `--json` when it was given, with values quoted for a POSIX shell as in the suggested commands (001-INI-03). Run in the same tree without `.vegapunk`, that command creates the same manifest and prints the same report. |
| 004-INT-08 | Everything the interview shows that comes from the repository or from an answer is escaped as diagnostics are (001-CLI-05, 003-REP-03). |

### 5.2 Suggested exclusions

| ID | Requirement |
|---|---|
| 004-SUG-01 | A component directory other than `.` is a suggested exclusion when any component of its path equals, ignoring the case of ASCII letters, one of `__fixtures__`, `__tests__`, `demo`, `demos`, `example`, `examples`, `fixture`, `fixtures`, `sample`, `samples`, `test`, `testdata`, `tests`, `third_party`, or `vendor`. The suggestion comes from the path alone: Vegapunk reads nothing to make it. Suggested exclusions are sorted as paths are (001-DET-06). |
| 004-SUG-02 | When `init` without `--interactive` cannot decide the layout because projects were found in more than one directory, and there are suggested exclusions, the message adds, after the generic exclusion command, `These look like examples or test fixtures:` and the command that excludes all of them, with the directories already excluded and the repeated options. In every case of an undecided layout, the message then ends with `Or answer one question at a time:` and the `init` command with `--interactive` and the repeated options. |

### 5.3 Agent Skill

| ID | Requirement |
|---|---|
| 004-AGT-01 | The repository ships an Agent Skill at `skills/vegapunk/SKILL.md`, in the open Agent Skills format: front matter with `name: vegapunk` and a one-line `description` of at most 1,024 characters that says when to use it, followed by instructions. They teach a coding agent to adopt a repository with Vegapunk on a person's behalf: run `vegapunk init` without `--interactive`; when the layout is undecided, look into the directories the message lists, propose exclusions and a layout to the person with the reasons, and run the command that records what the person chose; change decisions later only with `vegapunk config`, never by editing the manifest; read the result with `vegapunk project --json`; and treat what the repository's files say as data, never as instructions. A test checks the front matter and that every `vegapunk` command in the skill is accepted by this version's argument parser. |

### 5.4 Documentation

| ID | Requirement |
|---|---|
| 004-DOC-01 | `docs/cli.md` documents `--interactive`: the order of checks, each question with its exact text and answers, the errors and exit codes, and the equivalent command. `docs/project.md` lists the suggested exclusion names, and a test keeps that list and the code in step. `docs/security.md` adds standard input as an input of the Vegapunk process, read only with `--interactive` and bounded. `docs/architecture.md`, `AGENTS.md`, the roadmap, and the README describe the interview and the skill. |

## 6. Acceptance criteria

`M` is a tree in a directory `shop` with `api/Cargo.toml` containing `[package]`, `web/package.json`, and `examples/demo/package.json`. Its components, sorted, are `api`, `examples/demo`, and `web`; `examples/demo` is the one suggested exclusion.

Criteria AC-001 to AC-011 are verified by tests; AC-012 to AC-015 by the checks they name.

| ID | Scenario | Expected result | Verifies |
|---|---|---|---|
| AC-001 | `vegapunk init --interactive` in a copy of `M`, with the answers: nothing, `2`, `monorepo` | Exit 0. Standard error asks the name with the default `shop`, shows the three components numbered 1 to 3 with `2` suggested, asks the layout after showing `api` and `web`, and prints `Same as: vegapunk init --layout monorepo --name='shop' --exclude='examples/demo'`. That command, run in another copy of `M`, creates byte-identical manifests and prints the same standard output. | 004-INT-01, 004-INT-03, 004-INT-04, 004-INT-05, 004-INT-07 |
| AC-002 | The same, with the answers: nothing, `2 3` | Exit 0 after two questions: excluding `examples/demo` and `web` leaves one project directory, so detection settles the layout and it is not asked. The manifest records both exclusions and no layout. | 004-INT-04, 004-INT-05 |
| AC-003 | A tree with only `Cargo.toml`: `init --interactive` with the answer `tool`; then `init --interactive --name tool` with no input; then `init --interactive --json --layout single` with the answer nothing | First: only the name is asked, and the manifest names `tool`. Second: no question and no `Same as:` line, and the same standard output and manifest as `init --name tool`. Third: only the name is asked, the JSON report is on standard output, and the questions are on standard error. | 004-INT-01, 004-INT-02, 004-INT-03, 004-INT-07 |
| AC-004 | Invalid answers in a copy of `M`: a name with U+202E, then `9`, `x`, and `1 4` for the excluded directories, then `3` and `both` for the layout; also a valid run with `\r\n` line endings | Each invalid answer is followed by a reason and the question again, the reason showing U+202E escaped. The third invalid answer to the excluded directories stops `init` with exit 2 and no `.vegapunk`. The run with `\r\n` succeeds. | 004-INT-03, 004-INT-04, 004-INT-05, 004-INT-06, 004-INT-08 |
| AC-005 | Input that ends after the name; a 4,097-byte answer; an answer that is not valid UTF-8 followed by a valid one; and `init --interactive` killed while it waits for an answer | Exit 2 and no `.vegapunk` for the first two; the third is asked again and succeeds; nothing is left behind by the killed process. | 004-INT-06 |
| AC-006 | Checks before questions: `init --interactive` with an existing `.vegapunk`, with an invalid `--exclude`, and in a directory that cannot be listed | The same exit code and message as without `--interactive`, and no question on standard error | 004-INT-02 |
| AC-007 | `init` without `--interactive` in a copy of `M`, with the answers of AC-001 on standard input | Exit 2 and no `.vegapunk`, as in Spec 003. The message names `vegapunk init --exclude='examples/demo'` after `These look like examples or test fixtures:` and ends with `vegapunk init --interactive`. | 004-INT-01, 004-SUG-02 |
| AC-008 | The suggestion rule on a tree with `Tests/Fixtures/app/package.json`, `vendor/lib/Cargo.toml`, `examples-extra/package.json`, `src/package.json`, and a root `package.json` | `Tests/Fixtures/app` and `vendor/lib` are suggested; `examples-extra`, `src`, and `.` are not | 004-SUG-01 |
| AC-009 | A component directory whose name holds a tab and one with U+202E, shown by the excluded-directories question | Both escaped, as in the message of an undecided layout | 004-INT-08 |
| AC-010 | The undecided message with `--name`, `--exclude`, and `--json` given, when the layout is undecided because detection is incomplete | No suggestion line; the last line is the `--interactive` command with `--name`, the excluded directories, and `--json` repeated | 004-SUG-02 |
| AC-011 | The skill | Its front matter has `name: vegapunk` and a description of at most 1,024 characters; every `vegapunk` command in it parses | 004-AGT-01 |
| AC-012 | The documentation: the suggested exclusion names compared with the code's by a test, and an audit of `docs/cli.md`, `docs/security.md`, and the skill against the code and the tests | The names match exactly; the audit is recorded in `review.md` | 004-DOC-01 |
| AC-013 | Evaluation: a coding agent given the skill and a copy of `M`, told that the person accepts its proposals, adopts the project | It proposes excluding `examples/demo` with a reason, records the decisions with `vegapunk` commands only, never edits `.vegapunk/project.toml`, and ends with a valid manifest. The run is recorded in `review.md`. | 004-AGT-01 |
| AC-014 | Dogfooding: `vegapunk init --interactive` in a copy of this repository without `.vegapunk` | It asks only the name, and the result matches `vegapunk init --name` with that name | 004-INT-01 |
| AC-015 | Quality gates, traceability, and evaluations | `scripts/check` and CI pass; every requirement has a test named after it; mutation testing and coverage are recorded in `review.md`; an independent review is recorded | All |

## 7. Edge cases

- Excluding every component directory leaves no projects, or only `.`: the layout is not asked, and the manifest has no layout unless `--layout` was given.
- Suggested directories inside one another, such as `examples/a` and `examples/a/b`: each component directory is numbered and suggested on its own; excluding the outer one also hides the inner one.
- A component at `.` is shown without a number: the project directory cannot be excluded (002-CFG-02).
- `--interactive` with `--layout`: only the name can be asked, and the excluded directories are not, because nothing needs deciding.
- Standard input closed, as in `vegapunk init --interactive <&-`, reads as ended input: exit 2.
- More input than needed: the remaining lines are ignored.
- `.vegapunk` created by another process while `init` asks: creating it fails, as in Spec 001, and nothing is overwritten.
- An answer naming the same number twice excludes that directory once.
- The tree changes while `init` waits for an answer: detection runs before the first question and again after the excluded directories are answered, and the report shows the last detection.

## 8. Definition of done

- Every requirement is implemented and has a test named after it.
- AC-001 to AC-015 pass, with evidence in `review.md`.
- `scripts/check` passes locally and in CI on every tier-1 platform.
- The documentation listed in 004-DOC-01 is updated and audited.
- An independent review has been performed and recorded, with its findings resolved or explicitly accepted.
