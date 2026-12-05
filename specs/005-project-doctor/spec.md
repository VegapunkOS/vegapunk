# Spec 005 — Project Doctor

| Field | Value |
|---|---|
| Status | Drafted under the maintainer's delegation (2026-12-05) |
| Phase | 01 — Project Inception |
| Goal | Goal 006 — Project Doctor |
| Target release | Part of v0.1 (Project Foundation; see the [roadmap](../../docs/roadmap.md#3-releases)) |
| Depends on | [Spec 001](../001-project-manifest/spec.md) to [Spec 004](../004-adaptive-inception/spec.md); [ADR-003](../../docs/adr/003-exit-code-contract.md), [ADR-006](../../docs/adr/006-discovery-reads-names.md) |
| Decisions | No new ADR. `vegapunk doctor` is the first command to emit exit code 1, the negative outcome ADR-003 defines. Its JSON report is a new format, version 0. |
| Plan | [plan.md](plan.md) |
| Tasks | [tasks.md](tasks.md) |

## 1. Goal

Tell a person or an agent, in one command, whether Vegapunk's view of a project is complete and sound, and what to do about each gap: the manifest, the layout, detection, the excluded directories, and the repository basics that discovery observes. `vegapunk doctor` judges what Specs 001 to 004 only observe, and its exit code makes the judgment usable in scripts and CI.

## 2. Context

- **Scope set under delegation.** On 2026-12-05 the maintainer asked Claude to keep building until a goal needs research only the maintainer can provide. Phase 01 lists the project doctor (INC-08, "diagnose the state of the project"), and earlier specs left it three judgments: a recorded layout that disagrees with detection (Spec 001, section 3), what discovery finds or misses, such as no license or no CI (Spec 003, section 3), and name-based facts that may be wrong (ADR-006).
- **The doctor judges; profiles come later.** Capability profiles (goal 007) will decide which engineering requirements apply to a project from what it is, with the catalog of research R03. The doctor judges only what every project managed by Vegapunk needs, whatever it is: a sound manifest, a decided layout, complete detection, exclusions that apply, version control, a README, a license, CI, and instructions for coding agents. It does not judge test configuration, code-quality tools, or other documents, which depend on the kind of project: a Rust project needs no test configuration file.
- **It works before `init` too.** A doctor that fails on the problem it should report is of little use. `vegapunk doctor` runs with a missing, invalid, or interrupted manifest, reports that as a problem, and still judges what detection and discovery see.
- **Nothing new is read.** The doctor uses what `vegapunk project` reads, and checks whether `.vegapunk/project.toml.tmp` exists, without opening it (ADR-006). It changes nothing.

## 3. Scope

### In scope

- `vegapunk doctor [--json]`: twelve checks in a fixed order, each with a status, a message, and advice.
- Exit code 1 when any check is a problem.
- The walk records which excluded directories it met, so that the doctor can tell an exclusion that applies from one that does not.

### Out of scope

| Excluded | Where it belongs |
|---|---|
| Fixing anything, such as `--fix` | A later increment, if wanted: every advice is a command or an edit a person or an agent runs |
| Engineering requirements that depend on what the project is, such as tests, a 404 page, or accessibility | Goal 007 (Capability Profiles), with research R03 |
| Running tools, such as a linter or the tests | Goal 008 (Engineering Checks), after the execution trust policy |
| Reading files to judge them, such as an empty README or a CI file that never runs | Never under ADR-006: findings are names; the doctor judges presence |
| Configuring which checks run or their severity | A later increment, if projects need it; the checks are few and their statuses fixed |

## 4. Definitions

| Term | Meaning |
|---|---|
| Check | One judgment with a stable identifier, a title, a status, a message, and advice. |
| Status | `ok`; `warning`, something to look at that does not stop Vegapunk from working; `problem`, something that does; or `unknown`, when the check cannot be judged, because the manifest is not valid or detection is incomplete. |
| Effective exclusion | An excluded directory that the walk met and would otherwise have entered or taken as evidence, so that excluding it changed what detection saw (005-DET-01). |

Terms defined in Specs 001 to 004 keep their meaning.

## 5. Requirements

Test names follow Spec 001's rule. Where an earlier spec uses the same prefix (DOC), the name starts with `s005_`.

### 5.1 The command

| ID | Requirement |
|---|---|
| 005-DR-01 | `vegapunk doctor` reads the manifest as `vegapunk project` does, runs detection and discovery with the manifest's excluded directories, evaluates the checks of section 5.2 in that order, and prints the text report or, with `--json`, the JSON report. It creates, changes, and deletes nothing, and reads nothing `vegapunk project` does not, except that it checks, without opening it, whether anything is at `.vegapunk/project.toml.tmp`. |
| 005-DR-02 | A manifest that is missing, inside a `.vegapunk` without it, invalid, of the wrong file type, or unreadable is not an error of the command: the `manifest` check reports it as a problem, the checks that need the manifest are `unknown`, and detection runs with no excluded directories. The command fails, with the codes of `vegapunk project`, only when the project directory cannot be read or listed, or the report cannot be written. |
| 005-DR-03 | The exit code is 1 when at least one check is a problem, and 0 otherwise; warnings and unknowns never change it. Usage errors keep exit code 2 and runtime errors exit code 3. |

### 5.2 The checks

| ID | Requirement |
|---|---|
| 005-CHK-01 | **`manifest`** (Manifest): `ok` for a valid manifest, with its schema; otherwise `problem`, with the message of the error `vegapunk project` would print, and its advice. |
| 005-CHK-02 | **`manifest_form`** (Manifest form): `ok` when the manifest is in the form Vegapunk writes; `warning` when it is not, because `vegapunk config` will refuse to change it; `unknown` when the manifest is not valid. **`temporary`** (Temporary file): `ok` when nothing is at `.vegapunk/project.toml.tmp`; `warning` when something is, left by an interrupted `vegapunk config`. |
| 005-CHK-03 | **`layout`** (Layout): `ok` when the manifest records the layout, when detection settles it, or when there are no projects yet; `problem` when it is undecided, with why and the commands that decide it: `vegapunk config set layout` with a valid manifest, `vegapunk init --layout` without one. **`layout_agreement`** (Recorded layout): `warning` when the manifest records a layout and detection settles the other one, naming the evidence; `ok` when they agree, when nothing is recorded, or when detection does not settle it; `unknown` when the manifest is not valid. |
| 005-CHK-04 | **`detection`** (Detection): `ok` when complete; `warning` when incomplete, listing each gap as the project report does. **`exclusions`** (Excluded directories): `ok` when there are none, or when every one is effective; `warning` listing each that is not, which therefore has no effect; `unknown` when the manifest is not valid, or when detection is incomplete, because a gap may hide a directory. |
| 005-CHK-05 | The repository checks, from discovery's findings (Spec 003): **`version_control`** (Version control), `ok` with the finding's name, `warning` when there is none or when Git's head is unknown; **`readme`** (README), **`license`** (License), **`ci`** (CI), and **`agent_instructions`** (Agent instructions), each `ok` with the findings and their evidence, or `warning` when there is none. A check that reports absence is `unknown`, not `warning`, when detection is incomplete. Each warning's advice says what would satisfy the check, and the advice for agent instructions names `AGENTS.md`. |

### 5.3 Reports

| ID | Requirement |
|---|---|
| 005-RPT-01 | The text report starts with `Project:` and the name, or `Project:   no manifest` when the manifest is not valid, then one row per check: its status and its title, aligned, then its message, with the advice on the lines below, indented. It ends with a line that counts problems, warnings, and unknowns, such as `Result: 1 problem, 2 warnings`, or `Result: no problems` when there are none of the three. |
| 005-RPT-02 | The JSON report is one object, indented with two spaces, followed by a newline, with every key always present and in this order: `version` (0), `project` (`name`, or null when the manifest is not valid), `checks` (each `{ "id", "title", "status", "message", "advice" }`, in the order of section 5.2, `advice` an array of lines, empty when there is none), and `summary` (`problems`, `warnings`, `unknown`). |
| 005-RPT-03 | Everything shown that comes from the repository or the manifest is escaped as in the project reports (003-REP-03). |

### 5.4 Detection

| ID | Requirement |
|---|---|
| 005-DET-01 | The walk records each excluded directory it meets as a directory entry where, without the exclusion, it would have entered the directory or taken it as evidence of a finding; an exclusion is effective exactly when it was recorded. A skipped name, such as `node_modules`, or a hidden directory that is not listed, such as `.vscode`, is met but would not have been entered, so excluding it has no effect, as 002-DET-02 says. Nothing else about the walk changes. |

### 5.5 Documentation

| ID | Requirement |
|---|---|
| 005-DOC-01 | `docs/cli.md` documents `vegapunk doctor`: each check with its statuses, both reports, and the exit codes, whose table gains exit code 1. `docs/project.md` says how an exclusion that has no effect is reported. `docs/architecture.md`, `docs/security.md`, `AGENTS.md`, the roadmap, the README, and the Agent Skill describe the doctor. |

## 6. Acceptance criteria

`H` is a healthy tree in a directory `acme`: a root `Cargo.toml` with `[package]`, `.git/HEAD` containing `ref: refs/heads/main`, `.github/workflows/ci.yml`, `README.md`, `LICENSE`, and `AGENTS.md`, after `vegapunk init`.

Criteria AC-001 to AC-011 are verified by tests; AC-012 to AC-014 by the checks they name.

| ID | Scenario | Expected result | Verifies |
|---|---|---|---|
| AC-001 | `vegapunk doctor` and `vegapunk doctor --json` in `H` | Exit 0; every check `ok`; `Result: no problems`; the JSON with every key in order and a summary of zeros; nothing in the directory changed | 005-DR-01, 005-DR-03, 005-RPT-01, 005-RPT-02 |
| AC-002 | `vegapunk doctor` with no `.vegapunk`, with an empty `.vegapunk`, with an invalid manifest, and with a manifest that is a symbolic link, each in a copy of `H` | Exit 1; `manifest` a problem with the message and advice `vegapunk project` gives; `manifest_form`, `layout_agreement`, and `exclusions` unknown; the repository checks still judged; `Project:   no manifest` | 005-DR-02, 005-CHK-01 |
| AC-003 | A manifest with a comment added | `manifest_form` a warning; exit 0 | 005-CHK-02 |
| AC-004 | A file, a directory, and a symbolic link at `.vegapunk/project.toml.tmp`, in turn | `temporary` a warning each time; the entry is not opened, and a FIFO there causes no wait | 005-CHK-02, 005-DR-01 |
| AC-005 | Projects in two directories with no layout recorded | `layout` a problem with the `vegapunk config set layout` commands; exit 1. With no manifest, the `vegapunk init --layout` commands. With no projects, `ok`. | 005-CHK-03, 005-DR-03 |
| AC-006 | `layout = "monorepo"` recorded in a tree detection finds single, and `single` recorded in a declared workspace with two members | `layout_agreement` a warning each time, naming the evidence; `layout` ok; exit 0 | 005-CHK-03 |
| AC-007 | An unreadable directory | `detection` a warning with the gap; `exclusions` and the absence checks unknown | 005-CHK-04, 005-CHK-05 |
| AC-008 | Excluded `tests/fixtures` (a directory), `missing`, `Cargo.toml` (a file), `node_modules/x` (inside a skipped directory), and `.vscode` (a hidden directory that is not listed) | `exclusions` a warning naming `.vscode`, `Cargo.toml`, `missing`, and `node_modules/x`, and not `tests/fixtures` | 005-CHK-04, 005-DET-01 |
| AC-009 | A tree with no version control, README, license, CI, or agent instructions; then `.git/HEAD` with an invalid branch name | A warning for each of the five; then `version_control` a warning saying the head is unknown | 005-CHK-05 |
| AC-010 | A README named `README.m<TAB>d` and a license named `LICENSE.<U+202E>txt` | Both escaped in the evidence, in text and in JSON, as in the project reports | 005-RPT-03 |
| AC-011 | `vegapunk doctor --bogus`, and `vegapunk doctor` in a directory that cannot be listed | Exit 2 and exit 3, as for `vegapunk project` | 005-DR-02, 005-DR-03 |
| AC-012 | The documentation: an audit of `docs/cli.md` and the other documents against the code and the tests | The audit is recorded in `review.md` | 005-DOC-01 |
| AC-013 | Dogfooding: `vegapunk doctor` in this repository | Exit 0, and every check `ok` | 005-DR-01 |
| AC-014 | Quality gates, traceability, and evaluations | `scripts/check` and CI pass; every requirement has a test named after it; mutation testing and coverage are recorded in `review.md`; an independent review is recorded | All |

## 7. Edge cases

- An excluded directory inside another excluded one is never met, so it has no effect and is reported, though it is harmless.
- An excluded listed hidden directory, such as `.github`, is met when the walk lists the project directory, so it is effective.
- A manifest valid but not canonical, with an undecided layout: `manifest_form` a warning and `layout` a problem; the advice is still `vegapunk config set layout`, which will refuse and print the edit to make by hand.
- A `.git` regular file is version control, `ok`; its content is never read.
- Several READMEs or licenses: one `ok` check listing every file.
- The doctor in a directory that is itself inside a larger repository: as for discovery, only the project directory is examined.

## 8. Definition of done

- Every requirement is implemented and has a test named after it.
- AC-001 to AC-014 pass, with evidence in `review.md`.
- `scripts/check` passes locally and in CI on every tier-1 platform.
- The documentation listed in 005-DOC-01 is updated and audited.
- An independent review has been performed and recorded, with its findings resolved or explicitly accepted.
