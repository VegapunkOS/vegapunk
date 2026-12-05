# Spec 005 — Project Doctor

| Field | Value |
|---|---|
| Status | Implemented under the maintainer's delegation (2026-12-05); in review. Revised after the Codex reviews ([review.md](review.md), sections 1, 5, and 6) |
| Phase | 01 — Project Inception |
| Goal | Goal 006 — Project Doctor |
| Target release | Part of v0.1 (Project Foundation; see the [roadmap](../../docs/roadmap.md#3-releases)) |
| Depends on | [Spec 001](../001-project-manifest/spec.md) to [Spec 004](../004-adaptive-inception/spec.md); [ADR-003](../../docs/adr/003-exit-code-contract.md), [ADR-006](../../docs/adr/006-discovery-reads-names.md) |
| Decisions | No new ADR. `vegapunk doctor` is the first command to emit exit code 1, the negative outcome ADR-003 defines. Its JSON report is a new format, version 0. |
| Plan | [plan.md](plan.md) |
| Tasks | [tasks.md](tasks.md) |

## 1. Goal

Tell a person or an agent, in one command, whether Vegapunk can work with a project as it is, and what is worth looking at: the manifest, the layout, detection, the excluded directories, and the repository basics that discovery observes, each with advice. `vegapunk doctor` judges what Specs 001 to 004 only observe, and its exit code makes the judgment usable in scripts and CI.

## 2. Context

- **Scope set under delegation.** On 2026-12-05 the maintainer asked Claude to keep building until a goal needs research only the maintainer can provide. Phase 01 lists the project doctor (INC-08, "diagnose the state of the project"), and earlier specs left it three judgments: a recorded layout that disagrees with detection (Spec 001, section 3), what discovery finds or misses, such as no license or no CI (Spec 003, section 3), and name-based facts that may be wrong (ADR-006).
- **What exit code 0 certifies.** Exit code 0, with the report written in full, means that Vegapunk can work with the project as it is (a reader that closes the output early also gets 0, as for every command): the manifest is valid, the layout is decided, by the manifest or by detection, and no interrupted Vegapunk command left anything behind. Only those three checks can be problems. Everything else is advice: a warning never changes the exit code, so a project can keep comments in its manifest, or have no CI, and still pass in CI.
- **Observations, not requirements.** The repository checks report whether discovery saw a version control directory, a README, a license, CI, and instructions for coding agents, at the places its tables name, and say what that does and does not prove. Whether a project must have them depends on what it is, which capability profiles (goal 007, with research R03) decide. The doctor does not judge test configuration, code-quality tools, or other documents at all: a Rust project needs no test configuration file.
- **It works before `init` too.** `vegapunk doctor` runs without a manifest, or with a broken one, reports that as a problem, and still judges what detection and discovery see. An operational failure, such as a manifest that cannot be read, still fails the command with exit code 3, as for `vegapunk project` (ADR-003).
- **Nothing new is read.** The doctor uses what `vegapunk project` reads, and checks whether anything is at `.vegapunk/project.toml.tmp` without opening it, and only inside a `.vegapunk` that is a real directory (ADR-006, 001-FS-01). It changes nothing.

## 3. Scope

### In scope

- `vegapunk doctor [--json]`: twelve checks in a fixed order, each with a status, a message, advice, and evidence.
- Exit code 1 when any check is a problem.
- The walk records which excluded directories have an effect, so that the doctor can report those that do not.

### Out of scope

| Excluded | Where it belongs |
|---|---|
| Fixing anything, such as `--fix` | A later increment, if wanted: every advice is a command or an edit a person or an agent runs |
| Whether a project must have CI, a license, tests, or accessibility, from what it is | Goal 007 (Capability Profiles), with research R03 |
| Running tools, such as a linter or the tests | Goal 008 (Engineering Checks), after the execution trust policy |
| Reading files to judge them, such as an empty README or a CI file that never runs | Never under ADR-006: findings are names; the doctor reports presence |
| Configuring which checks run or their severity | A later increment, if projects need it |

## 4. Definitions

| Term | Meaning |
|---|---|
| Check | One judgment with a stable identifier, a title, a status, a message, advice, and evidence. |
| Status | `ok`; `warning`, something worth looking at that never changes the exit code; `problem`, one of the three conditions exit code 0 certifies; or `unknown`, when the check cannot be judged, because the manifest is not valid or a detection gap could hide what it looks for. |
| Effective exclusion | An excluded directory that the walk met as a directory entry and, without the exclusion, would have entered or taken as evidence of a finding (005-DET-01). |
| Manifest state | One of: valid; missing (no `.vegapunk`); interrupted (`.vegapunk` without a manifest); broken (an invalid manifest, or `.vegapunk` or the manifest of the wrong file type). |

Terms defined in Specs 001 to 004 keep their meaning.

## 5. Requirements

Test names follow Spec 001's rule. Where an earlier spec uses the same prefix (DET, DOC), the name starts with `s005_`.

### 5.1 The command

| ID | Requirement |
|---|---|
| 005-DR-01 | `vegapunk doctor` reads the manifest as `vegapunk project` does, runs detection and discovery with the manifest's excluded directories, evaluates the checks of section 5.2 in that order, and prints the text report or, with `--json`, the JSON report. It creates, changes, and deletes nothing. Besides what `vegapunk project` reads, it only checks whether anything is at `.vegapunk/project.toml.tmp`, without opening or following it, and only when `.vegapunk` is a directory, not a symbolic link. |
| 005-DR-02 | A manifest that is missing, interrupted, or broken is not an error of the command: the `manifest` check reports it as a problem, the checks that need the manifest are `unknown`, and detection runs with no excluded directories. The command fails, with the messages and codes of `vegapunk project`, when the manifest cannot be read for any other reason, when the project directory cannot be read or listed, and when the report cannot be written. |
| 005-DR-03 | The exit code is 1 when at least one check is a problem, and 0 otherwise; warnings and unknowns never change it. A reader that closes standard output early still gets exit code 0, as for every command (ADR-003); usage errors keep exit code 2 and runtime errors exit code 3. |

### 5.2 The checks

| ID | Requirement |
|---|---|
| 005-CHK-01 | **`manifest`** (Manifest): `ok` for a valid manifest, with its schema; otherwise `problem`, with the first line of the error `vegapunk project` would print and advice for its state: `vegapunk init` when it is missing; the advice of that error when it is interrupted; for a broken one, to fix it by hand following `docs/project.md`, or to move `.vegapunk` aside and run `vegapunk init` again. |
| 005-CHK-02 | **`manifest_form`** (Manifest form): `ok` when the manifest is in the form Vegapunk writes; `warning` when it is not, because `vegapunk config` will refuse to change it and print the edit to make by hand; `unknown` when the manifest is not valid. **`temporary`** (Temporary file): `ok` when nothing is at `.vegapunk/project.toml.tmp`, or there is no `.vegapunk` directory; `problem` when something is, because `vegapunk config` refuses to change the manifest while it is there, with the advice that, if an earlier Vegapunk command was interrupted and none is running, it can be removed; `unknown`, with the reason, when it cannot be checked, including when `.vegapunk` is not a directory. |
| 005-CHK-03 | **`layout`** (Layout): `ok` when the manifest records the layout, when detection settles it, or when there are no projects yet; `problem` when it is undecided, with why and advice for the manifest's state: the `vegapunk config set layout` and `vegapunk config add exclude` commands for a valid manifest in the form Vegapunk writes; the edit to make by hand, adding `layout` under `[project]`, for one that is not; the `vegapunk init --layout` and `--exclude` commands when the manifest is missing; and fixing the manifest first otherwise. **`layout_agreement`** (Recorded layout): `warning` when the manifest records a layout and detection settles the other one, naming the evidence; `ok` when they agree, when nothing is recorded, or when detection does not settle it; `unknown` when the manifest is not valid. |
| 005-CHK-04 | **`detection`** (Detection): `ok` when complete; `warning` when incomplete, listing each gap as the project report does. **`exclusions`** (Excluded directories): `ok` when there are none, or when every one is effective; `warning` listing each that is not, which therefore has no effect; `unknown` when the manifest is not valid, and when one that is not effective lies where a gap could have hidden it (005-CHK-06). |
| 005-CHK-05 | The repository checks, from discovery's findings (Spec 003), each reporting what discovery saw at the places its tables name: **`version_control`** (Version control), `ok` with every finding, and `warning` when there is none or when Git's head could not be verified, still listing every finding; **`readme`** (README), **`license`** (License), **`ci`** (CI), and **`agent_instructions`** (Agent instructions), each `ok` with its findings, or `warning` when there is none. The message of a warning for absence says where discovery looked, and its advice says what would satisfy the check and when the absence is expected, such as a project inside a larger repository, a license kept elsewhere, or CI configured outside the repository. The advice for agent instructions names `AGENTS.md`. |
| 005-CHK-06 | A check that reports absence is `unknown`, not `warning`, when a gap could hide what it looks for: a gap from the walk's entry limit, which leaves later directories unvisited, hides everything; any other gap hides only what lies in or below its directory. `version_control` and `license` look only in the project directory, `readme` in it and in `.github` and `docs`, `ci` in it and in `.github/workflows`, `.circleci`, and `.buildkite`, and `agent_instructions` anywhere outside hidden directories and in `.claude`, `.cursor`, and `.github`; a gap at a hidden directory hides only those of these places that lie in or below it. A gap at a file, such as an unparsable `Cargo.toml`, hides none of them; an unreadable directory with a file's name is still a directory. Likewise, an exclusion that has no effect is `unknown` only when it could have had one, in a directory a gap could hide. |

### 5.3 Reports

| ID | Requirement |
|---|---|
| 005-RPT-01 | The text report starts with `Project:   ` and the name, or `Project:   no valid manifest`, then `Checks:` and one row per check: its status and its title, aligned, then its message, with the advice on the lines below, indented to the message. A message names what was found and shows at most three of its paths in all, then a count, as in `(+2 more)`; the JSON message is the same, and its `evidence` lists every path. It ends with a line that counts problems, warnings, and unknowns, such as `Result: 1 problem, 2 warnings`, or `Result: no problems` when there are none of the three. |
| 005-RPT-02 | The JSON report is one object, indented with two spaces, followed by a newline, with every key always present and in this order: `version` (0); `project`, an object with `name`, a string or null when the manifest is not valid; `checks`, each `{ "id", "title", "status", "message", "advice", "evidence" }` in the order of section 5.2, where `advice` is an array of lines, empty when there is none, and `evidence` is every path the check rests on, sorted, empty when there is none; and `summary`, with `problems`, `warnings`, and `unknown`. |
| 005-RPT-03 | Messages, advice, and evidence hold the original text, except the message of a broken manifest, which is the diagnostic `vegapunk project` prints, already escaped. The text report escapes what comes from the repository or the manifest as the project reports do; the JSON report writes it with JSON escapes, and DEL, C1, and bidirectional characters as `\uXXXX`, so that a decoded value holds the original characters and the raw output holds none of them (003-REP-03). |

### 5.4 Detection

| ID | Requirement |
|---|---|
| 005-DET-01 | The walk records each excluded directory it meets as a directory entry where, without the exclusion, it would have entered the directory or taken it as evidence of a finding. A skipped name such as `node_modules`, or a hidden directory that is not listed, such as `.vscode`, is met but would not have been entered, so excluding it has no effect, as 002-DET-02 says; an excluded `.github` or `.jj` has one. Nothing else about the walk changes. |

### 5.5 Documentation

| ID | Requirement |
|---|---|
| 005-DOC-01 | `docs/cli.md` documents `vegapunk doctor`: what exit code 0 certifies, each check with its statuses, both reports, and the exit codes, whose table gains exit code 1; a test keeps its list of checks and the code in step. `docs/project.md` says how an exclusion that has no effect is reported. `docs/architecture.md`, `docs/security.md`, `AGENTS.md`, the roadmap, the README, and the Agent Skill describe the doctor. |

## 6. Acceptance criteria

`H` is a healthy tree in a directory `acme`: a root `Cargo.toml` with `[package]`, `.git/HEAD` containing `ref: refs/heads/main` and a newline, `.github/workflows/ci.yml`, `README.md`, `LICENSE`, and `AGENTS.md`, after `vegapunk init`.

Criteria AC-001 to AC-013 are verified by tests; AC-014 to AC-016 by the checks they name. Tests that need a directory to be unreadable check first that permissions apply, and skip that case when the tests run as root, as in earlier specs.

| ID | Scenario | Expected result | Verifies |
|---|---|---|---|
| AC-001 | `vegapunk doctor` and `vegapunk doctor --json` in `H` | Exit 0; every check `ok`; `Result: no problems`; the JSON with every key in order, the README check's evidence `["README.md"]`, and a summary of zeros; nothing in the directory changed | 005-DR-01, 005-DR-03, 005-RPT-01, 005-RPT-02 |
| AC-002 | In copies of `H`: no `.vegapunk`; an empty `.vegapunk`; an invalid manifest; a manifest that is a symbolic link; a `.vegapunk` that is a regular file | Exit 1; `manifest` a problem with the first line of `vegapunk project`'s error and the advice for each state; `manifest_form`, `layout_agreement`, and `exclusions` unknown; `temporary` unknown when `.vegapunk` is not a directory; the repository checks still judged; `Project:   no valid manifest` | 005-DR-02, 005-CHK-01, 005-CHK-02 |
| AC-003 | A manifest with a comment added; then the same with projects in two directories and no layout | `manifest_form` a warning, exit 0; then `layout` a problem whose advice is the edit by hand, exit 1 | 005-CHK-02, 005-CHK-03 |
| AC-004 | A file, a directory, a symbolic link, and a FIFO at `.vegapunk/project.toml.tmp`, in turn; then `.vegapunk` a symbolic link to a directory holding `project.toml.tmp` | `temporary` a problem each time, exit 1, without waiting on the FIFO; then `temporary` unknown and nothing behind the link read | 005-CHK-02, 005-DR-01 |
| AC-005 | Projects in two directories with no layout recorded; the same with no manifest; no projects | `layout` a problem with the `vegapunk config set layout` commands, exit 1; then with the `vegapunk init --layout` commands; then `ok` | 005-CHK-03, 005-DR-03 |
| AC-006 | `layout = "monorepo"` recorded in a tree detection finds single; `single` recorded in a declared workspace with two members | `layout_agreement` a warning each time, naming the evidence; `layout` ok; exit 0 | 005-CHK-03 |
| AC-007 | `H` without `AGENTS.md`, with `single` recorded, an unreadable directory `secret`, and `secret/x` excluded; the layout is recorded because an incomplete detection never settles it (001-DET-04) | `detection` a warning naming `secret`; `agent_instructions` and `exclusions` unknown; `version_control`, `readme`, `license`, and `ci` still `ok`; exit 0 | 005-CHK-04, 005-CHK-06 |
| AC-008 | `H` with excluded `tests/fixtures` (a directory), `missing`, `Cargo.toml` (a file), `node_modules` and `node_modules/x`, `.vscode`, and `.jj` (a directory) | `exclusions` a warning naming `.vscode`, `Cargo.toml`, `missing`, `node_modules`, and `node_modules/x`, and not `tests/fixtures` or `.jj` | 005-CHK-04, 005-DET-01 |
| AC-009 | A tree with no version control, README, license, CI, or agent instructions; then `.git/HEAD` with an invalid branch name beside a `.jj` directory | A warning for each of the five, saying where discovery looked; then `version_control` a warning naming both findings and saying the head could not be verified | 005-CHK-05 |
| AC-010 | A README named `README.m<TAB>d` and four licenses, one named `LICENSE.<U+202E>txt` | Escaped in text, with three license paths and `(+1 more)`; in JSON, all four in the license check's evidence, decoding to the original names, with no raw control or bidirectional character in the output | 005-RPT-01, 005-RPT-02, 005-RPT-03 |
| AC-011 | `vegapunk doctor --bogus`; `vegapunk doctor` in a directory that cannot be listed; and in a directory whose manifest cannot be read | Exit 2, then exit 3 twice, as for `vegapunk project` | 005-DR-02, 005-DR-03 |
| AC-012 | `vegapunk doctor` with an undecided layout, its output piped into a reader that closes it at once; and with standard output a device that fails every write (`/dev/full`, on Linux; a failing writer in a unit test elsewhere) | Exit 0 for the closed reader; exit 3 for the failed write | 005-DR-03 |
| AC-013 | The list of checks in `docs/cli.md` | Every identifier and title of the code, in order | 005-DOC-01 |
| AC-014 | The documentation: an audit of `docs/cli.md` and the other documents against the code and the tests | The audit is recorded in `review.md` | 005-DOC-01 |
| AC-015 | Dogfooding: `vegapunk doctor` in this repository | Exit 0, and every check `ok` | 005-DR-01 |
| AC-016 | Quality gates, traceability, and evaluations | `scripts/check` and CI pass; every requirement has a test named after it; mutation testing and coverage are recorded in `review.md`; an independent review is recorded | All |

## 7. Edge cases

- An excluded directory inside another excluded one is never met, so it has no effect and is reported, though it is harmless.
- A manifest valid but not in the form Vegapunk writes, with an undecided layout: `manifest_form` a warning and `layout` a problem whose advice is the edit by hand, since `vegapunk config` would refuse.
- A `.git` regular file is version control, `ok`; its content is never read.
- A project inside a larger repository has no version control of its own at its root: `version_control` is a warning whose advice says that this is expected there.
- The doctor in a directory that is itself inside a larger repository: as for discovery, only the project directory is examined.

## 8. Definition of done

- Every requirement is implemented and has a test named after it.
- AC-001 to AC-016 pass, with evidence in `review.md`.
- `scripts/check` passes locally and in CI on every tier-1 platform.
- The documentation listed in 005-DOC-01 is updated and audited.
- An independent review has been performed and recorded, with its findings resolved or explicitly accepted.
