# Spec 005 — Tasks

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement these tasks one at a time. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `vegapunk doctor [--json]` judges the manifest, the layout, detection, the excluded directories, and the repository basics, with advice for each gap, and exits with code 1 when any check is a problem.

**Architecture:** a new module `doctor` with no I/O turns the manifest's state, detection, discovery's findings, the met exclusions, and the temporary file's presence into twelve checks. `files::walk` records the excluded directories it meets; `report` renders the checks; `project::doctor` reads what it can and never fails on a bad manifest; `cli` maps a problem to exit code 1.

**Tech stack:** as in Spec 001. No new dependency.

**Spec:** [spec.md](spec.md) (what) and [plan.md](plan.md) (how). Read both before any task. Plan decisions are cited as D-NN.

Each task is one reviewable change. A task is done only when its **Done when** conditions are verified, not when its files exist. **Status** records the verified state; evidence goes in [review.md](review.md). **Sizes:** `S` is up to half a session, `M` about one session.

## Global constraints

- Every constraint of [Spec 001's tasks](../001-project-manifest/tasks.md#global-constraints) still applies: `scripts/check` after every task, the lints, no environment variables, network, or child processes in Vegapunk itself, fixtures built in code.
- Test names start with the requirement ID: `dr_02_...` for 005-DR-02, `chk_03_...`, `rpt_01_...`, `s005_det_01_...`, and `s005_doc_01_...`.
- Every child process in a test has a timeout; special files that could block are used under a timeout.
- Each task updates the documents its change touches, so that `scripts/check` passes after it; PD-006 writes the rest and audits all of it.
- Local commits and pushes to the goal's branch are authorized (2026-12-05); never merge without the maintainer.

## Review focus

Inputs the spec implies but no acceptance criterion names. Each has a test in the task listed.

1. A `.vegapunk` that is a regular file: `manifest` is a problem with the message `vegapunk project` gives, and `temporary` is unknown (PD-004 `dr_02_vegapunk_as_a_file`).
2. A valid manifest that is not canonical, with an undecided layout: the advice is the edit by hand, not `vegapunk config`, which would refuse (PD-002 `chk_03_advice_with_a_non_canonical_manifest`).
3. Git and Jujutsu together: `version_control` is `ok` and names both (PD-002 `chk_05_several_version_controls`).
4. An excluded directory inside another excluded one is reported as having no effect (PD-001 `s005_det_01_nested_exclusion_is_never_met`).
5. An `ok` check has an empty `advice` array in JSON, never null (PD-003 `rpt_02_advice_is_always_an_array`).

## Dependency graph

```mermaid
graph LR
  PD001[PD-001 Met exclusions and the temporary file] --> PD002[PD-002 Checks]
  PD002 --> PD003[PD-003 Reports]
  PD003 --> PD004[PD-004 The command]
  PD004 --> PD005[PD-005 Black-box tests]
  PD005 --> PD006[PD-006 Documentation]
  PD006 --> PD007[PD-007 Close-out]
```

## Backlog

### Task 1 · PD-001 · Met exclusions and the temporary file

- **Status:** Done. Red as compile failures. Writing the test showed that a met exclusion is not an effective one (`.vscode` and a root `node_modules` are met but would never be entered), so the walk records an exclusion only where it would have entered the directory or taken it as evidence; the review of the spec found the same (review section 1, finding 4). After that review, `temporary_exists` became `temporary`, which never looks through a `.vegapunk` that is not a directory.
- **Depends on:** nothing
- **Size:** S
- **Covers:** 005-DET-01, the reading part of 005-CHK-02 (D-03, D-05)
- **Deliverables:** `src/files.rs`, `src/detect.rs`.

**Interfaces (produces):** `Listing::excluded: Vec<RelPath>`; `files::temporary(&Path) -> doctor::Temporary`.

- [x] **Step 1: Write the failing tests:** `s005_det_01_met_exclusions` (AC-008's tree: `tests/fixtures`, `.github`, and `.jj` have an effect; `missing`, `Cargo.toml`, `node_modules`, `node_modules/x`, and `.vscode` do not); `s005_det_01_nested_exclusion_is_never_met`; `chk_02_temporary` (nothing, a file, a directory, a symbolic link, a FIFO under a timeout); `chk_02_temporary_never_follows_vegapunk` (a `.vegapunk` that is a link or a file).
- [x] **Step 2: Run** `cargo test --locked --lib files`: failures.
- [x] **Step 3: Implement** D-05 and `temporary`.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Record the excluded directories the walk meets`.

**Done when:** the tests pass and every earlier walk test still passes.

### Task 2 · PD-002 · The checks

- **Status:** Done. Red as compile failures. The phrase for an undecided layout moved from `report.rs` to `detect::Reason::describe`, so that the doctor and the report share it.
- **Depends on:** PD-001
- **Size:** M
- **Covers:** 005-CHK-01 to 005-CHK-06 (D-01, D-02)
- **Deliverables:** `src/doctor.rs`, `src/lib.rs`; the module map in `AGENTS.md` and `docs/architecture.md`.

**Interfaces (produces):** `doctor::{Status, Check, ManifestState, Temporary, Input, checks}`.

- [x] **Step 1: Write the failing tests,** one or more per check and status: `chk_01_manifest`; `chk_02_manifest_form`; `chk_02_temporary`; `chk_03_layout` (recorded, detected, no projects, undecided with and without a manifest); `chk_03_layout_agreement`; `chk_03_advice_with_a_non_canonical_manifest`; `chk_04_detection`; `chk_04_exclusions`; `chk_05_repository_checks` (each finding present, absent, and absent with incomplete detection); `chk_05_unknown_git_head`; `chk_05_several_version_controls` (and Jujutsu beside a Git head that is unknown); `chk_06_gaps_hide_only_their_places` (an entry-limit gap hides everything; an unreadable `secret` hides only agent instructions; an unparsable `Cargo.toml` hides nothing); `chk_01_order_and_identifiers` (twelve checks, in order).
- [x] **Step 2: Run** `cargo test --locked --lib doctor`: failures.
- [x] **Step 3: Implement** D-01 and D-02.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Judge what Vegapunk sees of a project`.

**Done when:** the tests pass.

### Task 3 · PD-003 · Reports

- **Status:** Done. Red as compile failures. One test expected the title column one character wider than the plan; the test was fixed. Dogfooding in PD-004 then showed that 21 characters is one short of `Excluded directories`, so the column is now as wide as the longest title and three spaces, and the plan says so.
- **Depends on:** PD-002
- **Size:** S
- **Covers:** 005-RPT-01 to 005-RPT-03 (D-04)
- **Deliverables:** `src/report.rs`.

- [x] **Step 1: Write the failing tests:** `rpt_01_doctor_text` (the layout, advice indentation, `Project:   no manifest`); `rpt_01_result_line` (every combination of counts, and `no problems`); `rpt_02_doctor_json` (keys and order, `project.name` null without a valid manifest, evidence, summary); `rpt_02_advice_is_always_an_array`; `rpt_01_evidence_is_shortened_in_text_only` (four paths); `rpt_03_doctor_escapes` (control and bidirectional characters, escaped in text, decoding to the original in JSON, raw in neither).
- [x] **Step 2: Run** `cargo test --locked --lib report`: failures.
- [x] **Step 3: Implement** D-04.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Report the doctor's checks`.

**Done when:** the tests pass.

### Task 4 · PD-004 · The command

- **Status:** Done. Red as compile failures. `cli::execute` returns the status of a successful command, so that `doctor` can end with exit code 1 without an error message. The README's help, `docs/cli.md`'s command table and exit codes, and the exit-code tests were updated in the same commit; the argument property test also leaves out `doctor`, which needs a project.
- **Depends on:** PD-003
- **Size:** M
- **Covers:** 005-DR-01 to 005-DR-03 (D-03)
- **Deliverables:** `src/project.rs`, `src/cli.rs`, `src/error.rs`, `src/report.rs` (`write_complete`); the README's help transcript, `docs/cli.md`'s command list, and the exit-code table and its tests.

- [x] **Step 1: Write the failing tests:** `dr_01_doctor_is_parsed` (with and without `--json`); `dr_02_manifest_errors_become_a_check` (missing, `.vegapunk` without a manifest, invalid, a symbolic link); `dr_02_vegapunk_as_a_file`; `dr_02_read_failures_stay_runtime_errors`; `dr_03_problems_exit_with_1` (and warnings with 0); `dr_03_closed_output_exits_with_0` (a problem with a broken pipe: 0; another write failure: 3); `dr_01_doctor_changes_nothing`; `Status::Negative` in the exit-code unit test.
- [x] **Step 2: Run** `cargo test --locked --lib`: failures.
- [x] **Step 3: Implement** D-03 and `Status::Negative`.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Add vegapunk doctor`.

**Done when:** the tests pass.

### Task 5 · PD-005 · Black-box tests

- **Status:** Done. Twelve black-box tests. The first run failed on AC-007, whose scenario was wrong: an unreadable directory makes detection incomplete, which leaves the layout undecided unless it is recorded, so the scenario now records it. AC-012's failing write uses `/dev/full` on Linux, because a standard output opened read-only discards writes silently. A first commit of this task went in with lint failures in the tests, through a command chain that did not stop on the failed check; it was amended before any push, and the chain now stops.
- **Depends on:** PD-004
- **Size:** M
- **Covers:** AC-001 to AC-012
- **Deliverables:** `tests/doctor.rs`.

- [x] **Step 1: Write the black-box tests,** one or more per criterion: `dr_01_healthy_project` (AC-001); `dr_02_manifest_problems` (AC-002); `chk_02_non_canonical_manifest` (AC-003); `chk_02_temporary_file` (AC-004); `chk_03_undecided_layout` (AC-005); `chk_03_recorded_layout_disagrees` (AC-006); `chk_04_incomplete_detection` (AC-007); `chk_04_exclusions_without_effect` (AC-008); `chk_05_missing_basics` (AC-009); `rpt_03_hostile_names` (AC-010); `dr_03_usage_and_runtime_errors` (AC-011); `dr_03_closed_output` (AC-012).
- [x] **Step 2: Run** `cargo test --locked --test doctor`. Tests that pass at once are acceptance tests written after the code; mutation testing in PD-007 checks that they bite.
- [x] **Step 3: Run** `scripts/check`. **Commit:** `Test vegapunk doctor end to end`.

**Done when:** every criterion from AC-001 to AC-012 has a passing black-box test.

### Task 6 · PD-006 · Documentation

- **Status:** Done. `s005_doc_01_cli_doc_lists_every_check` was red before the section existed; a second docs test compares the README's doctor transcript with the binary. The audit (review section 2) fixed one statement.
- **Depends on:** PD-005
- **Size:** M
- **Covers:** 005-DOC-01, AC-013, AC-014
- **Deliverables:** `docs/cli.md`, `docs/project.md`, `docs/architecture.md`, `docs/security.md`, `AGENTS.md`, `docs/roadmap.md`, `README.md`, `skills/vegapunk/SKILL.md`; a docs test.

- [x] **Step 1: Write the failing test:** `s005_doc_01_cli_doc_lists_every_check` (every identifier and title of `doctor::checks` appears in `docs/cli.md`).
- [x] **Step 2: Write** the documents.
- [x] **Step 3: Audit** them against the code and the tests, and record it in review.md.
- [x] **Step 4: Run** `scripts/check`. **Commit:** `Document vegapunk doctor`.

**Done when:** the docs test passes and the audit is recorded.

### Task 7 · PD-007 · Close-out

- **Status:** Done. Dogfooding, traceability (14 of 14), mutation testing, coverage, both code-review rounds, and the acceptance table are recorded (review sections 3 to 7). The branch is pushed as draft pull request [#6](https://github.com/VegapunkOS/vegapunk/pull/6), stacked on #5.
- **Depends on:** PD-006
- **Size:** M
- **Covers:** AC-015, AC-016
- **Deliverables:** `review.md`.

- [x] Dogfooding (AC-015).
- [x] Traceability: every requirement ID has a test named after it.
- [x] Mutation testing restricted to this spec's lines, and coverage.
- [x] Up to two Codex review rounds on the code; each finding fixed test first or accepted with a reason.
- [x] Push, the pull request, and CI.

**Done when:** every acceptance criterion has its evidence in review.md.
