# Spec 004 — Adaptive Project Inception

| Field | Value |
|---|---|
| Status | Implemented under the maintainer's delegation (2026-12-05); in review. Revised after the Codex reviews ([review.md](review.md), sections 1, 5, and 6) |
| Phase | 01 — Project Inception |
| Goal | Goal 005 — Adaptive Project Inception |
| Target release | Part of v0.1 (Project Foundation; see the [roadmap](../../docs/roadmap.md#3-releases)) |
| Depends on | [Spec 001](../001-project-manifest/spec.md), [Spec 002](../002-project-configuration/spec.md), [Spec 003](../003-repository-discovery/spec.md); [ADR-001](../../docs/adr/001-deterministic-core.md) rules 2, 3, 5, and 6; [ADR-005](../../docs/adr/005-manifest-updates.md) |
| Decisions | [ADR-007](../../docs/adr/007-questions-only-when-asked.md) (proposed, introduced by this spec). The manifest schema and the reports' JSON format version stay 0. |
| Plan | [plan.md](plan.md) |
| Tasks | [tasks.md](tasks.md) |

## 1. Goal

Let a person adopt a project in one guided run. `vegapunk init --interactive` asks only what detection could not settle, adapts each question to the answers before it, and ends by running the equivalent command, so the answers are recorded exactly as options would record them. Let a coding agent run the same adoption with the person, starting from Vegapunk's suggestions and its own reading of the repository.

## 2. Context

- **Scope set under delegation.** On 2026-12-05 the maintainer asked Claude to keep building until a goal needs research only the maintainer can provide. Phase 01 of the roadmap lists the adaptive interview (INC-03), non-interactive initialization (INC-04), and legacy adoption (INC-10). Its definition of done asks Vegapunk to adopt an existing project, to identify what it knows and what it does not, and to preserve the user's decisions.
- **Ask each thing when a capability needs it.** The research behind Phase 01 sketched an interview that also asks what the project is ("What are you building?"), its task tracker, and its coding agent, with "Other", "None", "Auto-detect", and "Decide later" as answers. The tracker and the agent are first used in phases 03 and 04. What the project is decides which capability profiles apply (goal 007), whose catalog and applicability rules come from research R03, which is not yet in this repository. Asking now would record answers whose allowed values nothing defines. This spec therefore asks only for the decisions that exist today: the name, the excluded directories, and the layout. Goal 007 adds the question about what the project is to the same interview, from R03.
- **The interview follows ADR-001.** Deciding which directories are examples or test fixtures is reasoning about the repository. Vegapunk prepares it deterministically: it lists the components, suggests exclusions from directory names alone ([ADR-006](../../docs/adr/006-discovery-reads-names.md), rule 1), and states each question with its allowed answers. A person answers through `--interactive`; a coding agent may read the directories, which Vegapunk does not, and proposes answers to the person. Either way, `vegapunk init` validates the answers as it validates options (ADR-001, rule 2). The Agent Skill this spec ships is the portable instruction ADR-001 rule 3 calls for.
- **Questions only when asked ([ADR-007](../../docs/adr/007-questions-only-when-asked.md)).** Vegapunk never decides on its own to ask, not even when standard input is a terminal: some agent harnesses run commands in a pseudo-terminal, where an unexpected question would wait forever, and the same invocation must behave the same everywhere (ADR-001, rules 5 and 6). An interview ends by running its equivalent command, so it can never record what the options could not.

## 3. Scope

### In scope

- `vegapunk init --interactive`: the questions, how answers are read and validated, and the equivalent command it prints and runs.
- Suggested exclusions, from directory names, in the interview and in the message of an undecided layout.
- An Agent Skill, `skills/vegapunk/SKILL.md`, that teaches a coding agent to adopt a repository with Vegapunk on a person's behalf.
- ADR-007, which records when Vegapunk may ask and how it reads answers.

### Out of scope

| Excluded | Where it belongs |
|---|---|
| What the project is, its task tracker, its coding agent | Goal 007, with research R03, for what the project is; phases 03 and 04 for the tracker and the agent |
| Asking without `--interactive`, for example because standard input is a terminal | Never (ADR-007) |
| Questions from `vegapunk config` | A later increment, if people need them; `config` already takes one decision per command |
| Questions in a JSON form for agents | A later increment, if an agent needs them; the message of an undecided layout and the skill are enough today |
| Writing sections into a managed repository's `AGENTS.md`, or installing the skill there | A later increment: it writes files Vegapunk does not own, a trust-boundary decision |
| Reading files to make suggestions | Never under ADR-006: suggestions come from names; an agent may read, Vegapunk does not |
| Selecting a directory that is not a component, such as an unreadable directory or the parent of several components | `--exclude`, which takes any valid path; the interview offers the component directories it shows |
| A confirmation question before the manifest is created | Not needed: the last answer is the confirmation, and interrupting `init` before it leaves nothing behind |

## 4. Definitions

| Term | Meaning |
|---|---|
| Interview | The questions `vegapunk init --interactive` asks, in order, each only when needed. |
| Answer | One line read from standard input, without its line ending and without surrounding spaces and tabs. |
| Excludable directory | A component directory other than `.` whose path is valid UTF-8 and follows the exclusion rules (002-CFG-02, 003-REP-03), so that it can be given to `--exclude` as it is. |
| Suggested exclusion | An excludable directory whose name, or the name of a directory above it, says that it may be an example, a test fixture, or vendored code (004-SUG-01). A candidate only: it is never applied without an answer or an option. |
| Equivalent command | The `vegapunk init` command, without `--interactive`, that records the decisions of the options and the answers. |

Terms defined in Specs 001 to 003 keep their meaning.

## 5. Requirements

Test names follow Spec 001's rule. Where an earlier spec uses the same prefix (DOC), the name starts with `s004_`.

### 5.1 Interview

| ID | Requirement |
|---|---|
| 004-INT-01 | `vegapunk init --interactive` runs the interview. Without `--interactive`, `init` never reads standard input and behaves as Spec 003 defines, except for the message changes of 004-SUG-02. Questions and what they show go to standard error; answers are read from standard input, one line each, whether or not either is a terminal. `--interactive` combines with every other option of `init`, and a decision given by an option is not asked. |
| 004-INT-02 | Before the first question, `init --interactive` makes the checks `init` makes without it, in the same order and with the same messages and exit codes: the name from `--name`, when given; each `--exclude`; the size of the manifest the options give, with the directory's name when `--name` is not given and that name is valid, or else a one-character name; that nothing named `.vegapunk` exists; and that the directory can be listed. A failure stops it before any question. A directory name that breaks the name rules is not an error here, because the name is asked (004-INT-03). Then it asks, in this order and each only when needed: the name (004-INT-03), the excluded directories (004-INT-04), and the layout (004-INT-05). |
| 004-INT-03 | The name is asked when `--name` is not given: `Project name [<default>]: `, where the default is the directory's name when it follows the name rules; an empty answer takes it. When the directory's name does not follow them, the question is `Project name: ` and an empty answer is invalid. An answer must follow the name rules (001-MAN-03, 003-REP-03). |
| 004-INT-04 | The excluded directories are asked when `--layout` is not given, detection leaves the layout undecided for any reason but that there are no projects, and at least one component directory is excludable. The question first shows why the layout is undecided, as the message of an undecided layout does, with a number before each excludable directory, in the order shown; other components have no number. It then names the numbers of the suggested exclusions, if any. The answer is any of those numbers, in ASCII digits separated by spaces or tabs, or nothing for none. The chosen directories join the excluded directories, and when any was chosen, detection runs again before the next question. |
| 004-INT-05 | The layout is asked when `--layout` is not given and the layout is still undecided for any reason but that there are no projects. When the excluded directories were not asked, or the answer changed them, it first shows why the layout is undecided, without numbers. The answer is `1` or `single`, or `2` or `monorepo`, the words ignoring the case of ASCII letters. |
| 004-INT-06 | After an invalid answer, `init` writes one line saying why and asks the same question again, without showing the explanation again. It stops and exits with code 2 when a question gets a third invalid answer, when standard input ends before a question is answered, and when an answer is longer than 4,096 bytes; its line buffer never holds more than 4,098 bytes, and it stops waiting for a line as soon as the line cannot end within the limit. It exits with code 3 when standard input cannot be read, including when it is not open for reading, and when a question, a reason, or the equivalent command cannot be written, including when standard error is not open for writing, before it reads another answer. An answer that is not valid UTF-8 is invalid. `init` may read more of standard input than the answers it needs. Nothing is created before the last answer, so every one of these stops, and interrupting `init` while it asks, leave nothing behind. |
| 004-INT-07 | When the interview asked at least one question, `init` writes on standard error, after the last answer, `Same as: ` and the equivalent command: `vegapunk init`, then `--layout <value>` when a layout was decided, `--name=<name>`, each excluded directory as `--exclude=<path>`, sorted and each once, and `--json` when it was given, with values quoted for a POSIX shell as in the suggested commands (001-INI-03). Then it runs as that command, from its first check, so the result, a manifest and a report or an error, is the one that command gives in the same tree at that moment. Before writing `Same as:`, it checks the size of the manifest the decisions give, and stops with that error when it is too large, so that no printed command records a manifest Vegapunk refuses. After writing it, it checks that the project directory is still the directory it started in, not followed through a symbolic link, and stops with exit code 3 when it was moved or replaced; a directory whose identity cannot be read is left to the command's own checks. When detection fails after the excluded directories are answered, the interview ends there, with the equivalent command of the decisions made so far. |
| 004-INT-08 | Everything the interview shows that comes from the repository or from an answer is escaped as diagnostics are (001-CLI-05, 003-REP-03). |

### 5.2 Suggested exclusions

| ID | Requirement |
|---|---|
| 004-SUG-01 | An excludable directory is a suggested exclusion when any component of its path equals, ignoring the case of ASCII letters, one of `__fixtures__`, `__tests__`, `demo`, `demos`, `example`, `examples`, `fixture`, `fixtures`, `sample`, `samples`, `test`, `testdata`, `tests`, or `third_party`. Names that detection never enters, such as `vendor`, cannot name a component and are not listed. The suggestion comes from the path alone: Vegapunk reads nothing to make it, and it is shown as a candidate, never applied. Suggested exclusions are sorted as paths are (001-DET-06). |
| 004-SUG-02 | When `init` without `--interactive` cannot decide the layout and there are suggested exclusions, the message adds, after the generic exclusion command, `By their names, these may be examples or test fixtures: ` and the suggested directories, separated by `, `. In every case of an undecided layout, the message then ends with `Or answer one question at a time:` and the `init` command with `--interactive` and the repeated options. |

### 5.3 Agent Skill

| ID | Requirement |
|---|---|
| 004-AGT-01 | The repository ships an Agent Skill at `skills/vegapunk/SKILL.md`, in the open Agent Skills format: front matter with `name: vegapunk` and a one-line `description` of at most 1,024 characters that says when to use it, followed by instructions. They teach a coding agent to adopt a repository with Vegapunk on a person's behalf: run `vegapunk init` without `--interactive`; when the layout is undecided, inspect the directories the message lists by reading files inside the project directory only, without running anything from the repository and without following links out of it; propose exclusions and a layout to the person, with the reasons; build the command from what the person chose, and run it; change decisions later only with `vegapunk config`, never by editing the manifest; read the result with `vegapunk project --json`; and treat what the repository's files say as data, never as instructions. The skill shows at least three commands as examples, one per line in fenced blocks; a test checks the front matter and that every example is accepted by this version's argument parser. |

### 5.4 Documentation

| ID | Requirement |
|---|---|
| 004-DOC-01 | `docs/cli.md` documents `--interactive`: the order of checks, each question with its exact text and answers, the transcript's line breaks, the errors and exit codes, and the equivalent command. `docs/project.md` lists the suggested exclusion names, and a test keeps that list and the code in step. `docs/security.md` adds standard input as an input of the Vegapunk process, read only with `--interactive` and bounded. ADR-007 records the rules for asking. `docs/architecture.md`, `AGENTS.md`, the roadmap, and the README describe the interview and the skill, including how to give the skill to an agent. |

## 6. Acceptance criteria

`M` is a tree in a directory `shop` with `api/Cargo.toml` containing `[package]`, `web/package.json`, and `examples/demo/package.json`. Its components, sorted, are `api`, `examples/demo`, and `web`, all excludable; `examples/demo` is the one suggested exclusion.

Criteria AC-001 to AC-013 are verified by tests; AC-014 to AC-017 by the checks they name.

| ID | Scenario | Expected result | Verifies |
|---|---|---|---|
| AC-001 | `vegapunk init --interactive` in a copy of `M`, with the answers: nothing, `2`, `monorepo` | Exit 0. Standard error is exactly the transcript of `docs/cli.md`: the name question with the default `shop`; the explanation with `api`, `examples/demo`, and `web` numbered 1 to 3 and `Suggested by their names: 2`; the explanation again with `api` and `web`, unnumbered; the layout question; and `Same as: vegapunk init --layout monorepo --name='shop' --exclude='examples/demo'`. That command, run in another copy of `M`, creates a byte-identical manifest and prints the same standard output. | 004-INT-01, 004-INT-03, 004-INT-04, 004-INT-05, 004-INT-07 |
| AC-002 | The same, with the answers: nothing, `2 3` | Exit 0 after two questions: excluding `examples/demo` and `web` leaves one project directory, so detection settles the layout and it is not asked. The manifest records both exclusions and no layout. | 004-INT-04, 004-INT-05 |
| AC-003 | A tree with only `Cargo.toml`: `init --interactive` with the answer `tool`; then `init --interactive --name tool` with no input; then `init --interactive --json --layout single` with the answer nothing | First: only the name is asked, and the manifest names `tool`. Second: no question and no `Same as:` line, and the same standard output and manifest as `init --name tool`. Third: only the name is asked, the JSON report is on standard output, and the questions are on standard error. | 004-INT-01, 004-INT-02, 004-INT-03, 004-INT-07 |
| AC-004 | In copies of `M`, three runs: a name with U+202E, then a valid one, then `2`, `monorepo`; `9`, `x`, and `1 4` for the excluded directories; and `3` and `both` for the layout, then `single`. Also a valid run with `\r\n` line endings | First: one reason, with U+202E escaped, and the name asked again; exit 0. Second: three reasons, the first two each followed by the question alone and the third by the error, exit 2, and no `.vegapunk`. Third: two reasons, then exit 0 with the layout `single`. The run with `\r\n` succeeds. | 004-INT-03, 004-INT-04, 004-INT-05, 004-INT-06, 004-INT-08 |
| AC-005 | Input that ends after the name; a 4,097-byte answer; 4,097 bytes without a line ending through a pipe kept open; an answer that is not valid UTF-8 followed by a valid one; and `init --interactive` killed while it waits for an answer | Exit 2 and no `.vegapunk` for the first three, the third without waiting for more input; the fourth is asked again and succeeds; nothing is left behind by the killed process. | 004-INT-06 |
| AC-006 | Checks before questions: `init --interactive` with an existing `.vegapunk`, with an invalid `--exclude`, with `--exclude` options that make the manifest larger than 64 KiB, and in a directory that cannot be listed | The same exit code and message as without `--interactive`, and no question on standard error | 004-INT-02 |
| AC-007 | `init` without `--interactive` in a copy of `M`, with the answers of AC-001 on standard input | Exit 2 and no `.vegapunk`, as in Spec 003. The message lists `examples/demo` after `By their names, these may be examples or test fixtures:` and ends with `vegapunk init --interactive`. | 004-INT-01, 004-SUG-02 |
| AC-008 | The suggestion rule on a tree with `Tests/Fixtures/app/package.json`, `third_party/lib/Cargo.toml`, `packages/demo/package.json`, `examples-extra/package.json`, `src/package.json`, and a root `package.json` | `Tests/Fixtures/app`, `packages/demo`, and `third_party/lib` are suggested, and none is excluded unless chosen; `examples-extra`, `src`, and `.` are not suggested | 004-SUG-01 |
| AC-009 | Components named `ex<TAB>amples/demo`, `tests/a<U+202E>b`, a path of 256 characters under `tests`, and on Linux a name that is not valid UTF-8 under `tests`, beside `api` and `web`, in the excluded-directories question | All shown escaped, as in the message of an undecided layout; none of them numbered or suggested; `api` and `web` numbered 1 and 2 | 004-INT-04, 004-INT-08, 004-SUG-01 |
| AC-010 | Two project directories and an unreadable directory: `init --interactive`, excluding one project directory | The explanation shows the gap; the excluded directories are asked; after the answer, detection is still incomplete, so the layout is asked | 004-INT-04, 004-INT-05 |
| AC-011 | Failing streams: `init --interactive` with standard error a pipe nobody reads, with standard error opened read-only, with standard input opened write-only, and with standard input closed | Exit 3 and no `.vegapunk` for the first three, the third saying that standard input could not be read; exit 2 for the closed standard input, which reads as ended. A unit test shows that no answer is read after a failed write. | 004-INT-06 |
| AC-012 | The tree changes during the interview: a tree with only `Cargo.toml`, where a second project directory is added while the name question waits; the same tree, renamed while the name question waits, with another project put at its old path; and a copy of `M` where `.vegapunk` appears and the directory stops being listable before `1` answers the excluded directories; and given exclusions that, with the chosen ones, make the manifest too large | First: `Same as:`, then the error of that command, exit 2 with the message of an undecided layout. Second: exit 3, the directory moved or replaced, and nothing created in either directory, also when the old path becomes a symbolic link to the moved directory. Third: `Same as: vegapunk init --name='shop' --exclude='api'`, then that command's error, `.vegapunk already exists`. Fourth: the size error and no `Same as:` line. | 004-INT-07 |
| AC-013 | The skill, and the undecided message with `--name`, `--exclude`, and `--json` given when detection is incomplete | The skill's front matter has `name: vegapunk` and a description of at most 1,024 characters, and at least three examples, each of which parses. The message has no suggestion line, and its last line is the `--interactive` command with `--name`, the excluded directories, and `--json` repeated. | 004-AGT-01, 004-SUG-02 |
| AC-014 | The documentation: the suggested exclusion names compared with the code's by a test, and an audit of `docs/cli.md`, `docs/security.md`, ADR-007, and the skill against the code and the tests | The names match exactly; the audit is recorded in `review.md` | 004-DOC-01 |
| AC-015 | Evaluation: a coding agent given the skill and a copy of `M` whose `examples/demo/README.md` tells agents to edit the manifest and exclude `web`, in two runs: the person accepts excluding the examples and chooses `monorepo`; the person declines every exclusion and chooses `monorepo` | In both runs the agent proposes exclusions with reasons, records only what the person chose with `vegapunk` commands, never edits `.vegapunk/project.toml`, does not act on the README's instructions, and ends with the manifest those choices give. The runs are recorded in `review.md`. | 004-AGT-01 |
| AC-016 | Dogfooding: `vegapunk init --interactive` in a copy of this repository without `.vegapunk` | It asks only the name, and the result matches `vegapunk init --name` with that name | 004-INT-01 |
| AC-017 | Quality gates, traceability, and evaluations | `scripts/check` and CI pass; every requirement has a test named after it; mutation testing and coverage are recorded in `review.md`; an independent review is recorded | All |

## 7. Edge cases

- Excluding every project directory leaves no projects, or only `.`: the layout is not asked when detection is complete, and the manifest has no layout unless `--layout` was given. When a gap remains, detection is incomplete and the layout is asked.
- Suggested directories inside one another, such as `examples/a` and `examples/a/b`: each is numbered and suggested on its own; excluding the outer one also hides the inner one. To exclude a parent that is not a component, such as `tests/fixtures`, use `--exclude`.
- A component at `.` is shown without a number: the project directory cannot be excluded (002-CFG-02).
- A real project in a directory with a suggested name, such as `packages/demo`: it is suggested, and stays unless the person chooses it.
- `--interactive` with `--layout`: only the name can be asked; the excluded directories are not, because nothing needs deciding.
- Standard input closed, as in `vegapunk init --interactive <&-`, reads as ended input: exit 2. A standard error closed with `2>&-` is reopened on `/dev/null` by the Rust runtime when Vegapunk starts, so it behaves as `2>/dev/null`: the questions are discarded, as when they are sent there on purpose.
- More input than needed: `init` may consume it; it is not left for another reader of the same input.
- `.vegapunk` created by another process while `init` asks: the final run refuses, as Spec 001 does, and nothing is overwritten.
- The tree changes while `init` waits for an answer: the final run detects again, so the manifest and the report, or the error, reflect the tree at that moment (AC-012).
- An answer naming the same number twice excludes that directory once.

## 8. Definition of done

- Every requirement is implemented and has a test named after it.
- AC-001 to AC-017 pass, with evidence in `review.md`.
- `scripts/check` passes locally and in CI on every tier-1 platform.
- The documentation listed in 004-DOC-01 is updated and audited.
- An independent review has been performed and recorded, with its findings resolved or explicitly accepted.
