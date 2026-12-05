# Spec 002 — Tasks

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement these tasks one at a time. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `vegapunk init --exclude` and `vegapunk config`: record excluded directories and change decisions in the manifest, safely, through Vegapunk.

**Architecture:** Spec 001's modules, unchanged in their roles. `manifest` gains the excluded directories and the changes, `files` the exclusions in the walk and the replacement of the manifest, `report` the new lines, `project` and `cli` the command.

**Tech stack:** as in Spec 001. No new dependency.

**Spec:** [spec.md](spec.md) (what) and [plan.md](plan.md) (how). Read both before any task. Plan decisions are cited as D-NN.

Each task is one reviewable change. A task is done only when its **Done when** conditions are verified, not when its files exist. **Status** records the verified state; evidence goes in [review.md](review.md). **Sizes:** `S` is up to half a session, `M` about one session.

## Global constraints

- Every constraint of [Spec 001's tasks](../001-project-manifest/tasks.md#global-constraints) still applies: `scripts/check` after every task, the lints, no environment variables, network, or child processes in Vegapunk itself, fixtures built in code.
- Test names start with the requirement ID: `cfg_02_...` for 002-CFG-02, `cmd_05_...` for 002-CMD-05, and `s002_det_01_...`, `s002_ini_...`, `s002_prj_...`, `s002_fs_...`, `s002_cli_...`, `s002_doc_...` where an earlier spec has the prefix.
- Tests that depend on permissions call `permissions_apply()` first, and child processes under coverage get `LLVM_PROFILE_FILE=/dev/null` (lessons of Spec 001, review sections 6 to 8).
- Local commits are authorized for goal 003. Push and the pull request come after the close-out evidence; never merge.

## Review focus

Inputs the spec implies but no acceptance criterion names. Each has a test in the task listed.

1. A path with a `"` or a `\`: rendered, parsed back, shown quoted and escaped, and repeated in a suggested command (PC-001 `cfg_03_special_characters_round_trip`, PC-003 `s002_prj_01_paths_are_quoted_and_escaped`, PC-004 `s002_ini_02_suggestions_quote_every_option`).
2. An excluded path that is a prefix of a sibling's name, such as `app` next to `app2`: only `app` is excluded (PC-002 `s002_det_01_prefix_of_a_sibling_is_not_excluded`).
3. Changes applied in a different order reach the same bytes (PC-001, property `cfg_03_changes_commute_to_the_same_bytes`).
4. `config` in a directory whose `.vegapunk` is a symbolic link to a valid project: refused with 3, nothing created at the link's target (PC-006 `s002_fs_01_linked_vegapunk_is_refused`).
5. A manifest that is canonical except for a missing final newline: refused, because the bytes differ (PC-006 `cmd_04_missing_final_newline_is_not_canonical`).

## Dependency graph

```mermaid
graph LR
  PC001[PC-001 Manifest] --> PC003[PC-003 Reports]
  PC002[PC-002 Walk] --> PC004[PC-004 init --exclude]
  PC001 --> PC004
  PC003 --> PC004
  PC001 --> PC005[PC-005 Replacing the manifest]
  PC004 --> PC006[PC-006 vegapunk config]
  PC005 --> PC006
  PC006 --> PC007[PC-007 Documentation]
  PC007 --> PC008[PC-008 Close-out]
```

PC-001 and PC-002 can run in parallel.

## Backlog

### Task 1 · PC-001 · Manifest: excluded directories and changes

- **Status:** Done. `text::quoted` moved here from PC-003, because `Change::done` needs it. `prj_05_one_quoted_value_is_cut_as_a_whole` uses `exclude = "…"` again to reach serde's string message, and fails when that message is not cut as a whole (checked by disabling `quoted_value`).
- **Depends on:** nothing
- **Size:** M
- **Covers:** 002-CFG-01 to 002-CFG-04; the logic of 002-CMD-03 and 002-CMD-04 (D-01, D-02)
- **Deliverables:** `src/manifest.rs`.

**Interfaces (produces):**

```rust
pub struct Manifest { pub name: String, pub layout: Option<Layout>, pub exclude: Vec<String> }
pub const EXCLUDE_MAX_CHARS: usize = 255;
pub enum PathProblem { Empty, TooLong, ControlCharacter, Absolute, TrailingSlash, EmptyComponent, DotComponent }
                                     // + const fn describe(self) -> &'static str
pub fn validate_exclude(path: &str) -> Result<(), PathProblem>;
pub enum Change { SetLayout(Layout), UnsetLayout, AddExclude(String), RemoveExclude(String) }
impl Manifest { pub fn apply(&self, change: &Change) -> Option<Manifest>; }
impl Change { pub fn done(&self) -> String; pub fn in_effect(&self) -> String; pub fn by_hand(&self) -> String; }
pub fn is_canonical(bytes: &[u8], manifest: &Manifest) -> bool;
```

`PathProblem::describe`: `it is empty`, `it is longer than 255 characters`, `it contains a control character`, `it starts with /`, `it ends with /`, `it has an empty component`, `it has a . or .. component`.

- [x] **Step 1: Write the failing tests:** `cfg_02_path_rules` (each problem, in the order of D-01; 255 characters accepted, 256 refused; `a/b`, `-x`, `.github`, `é/ü` accepted); `cfg_01_detection_must_be_a_table` (`detection = [["x"]]`, `detection = "x"`: `` `detection` must be a table `` with the position; an inline table accepted); `cfg_01_exclude_must_be_an_array_of_strings`; `cfg_01_unknown_key_in_detection`; `cfg_02_invalid_path_has_its_position`; `cfg_02_duplicate_is_reported_at_its_second_occurrence`; `cfg_03_renders_sorted_paths_after_project` (exact bytes); `cfg_03_no_detection_table_when_nothing_is_excluded`; `cfg_03_special_characters_round_trip`; `cfg_04_size_boundary` (paths sized so that the render is 65,536 bytes, then 65,537; `parse` reads the first back); `cmd_03_apply_in_effect` and `cmd_03_apply_changes` (each change, each no-op); `cmd_04_by_hand_names_tables_and_keys` (the four texts of D-02); `cmd_07_done_and_in_effect_texts` (the lines of D-07); `cmd_04_canonical_check` (render is canonical; a comment, a missing final newline, or an inline table is not). Properties: `cfg_03_valid_paths_round_trip`; `cfg_03_changes_commute_to_the_same_bytes` (any sequence of changes and its reverse ends at the starting bytes).
- [x] **Step 2: Run** `cargo test --locked --lib manifest`: compile failure, then each test fails.
- [x] **Step 3: Implement** D-01 and D-02. The existing Spec 001 tests keep passing with `exclude: Vec::new()`.
- [x] **Step 4: Run** the tests, then `scripts/check`. **Commit:** `Add excluded directories and changes to the manifest model`.

**Done when:** the tests pass, Spec 001's manifests still parse to the same decisions, and `scripts/check` passes.

### Task 2 · PC-002 · The walk skips excluded directories

- **Status:** Done. With exclusion disabled, the five `s002_det_01_` tests fail; the two `s002_det_02_` tests pass either way, by design: they catch a walk that excludes too much.
- **Depends on:** nothing
- **Size:** S
- **Covers:** 002-DET-01, 002-DET-02 (D-05)
- **Deliverables:** `src/files.rs`; callers pass `&[]` until PC-004.

**Interfaces (produces):** `pub fn walk(root: &Path, limits: &Limits, exclude: &[String]) -> Result<Listing, Error>`, with `exclude` sorted.

- [x] **Step 1: Write the failing tests:** `s002_det_01_excluded_directory_is_not_entered`; `s002_det_01_budget_pair` (with a small `Limits`: a tree at exactly the budget with an excluded directory holding many entries is complete, and the same tree with one more root entry is incomplete); `s002_det_01_unreadable_excluded_directory_is_no_gap` (permissions checked first); `s002_det_01_prefix_of_a_sibling_is_not_excluded`; `s002_det_01_nested_path_is_excluded`; `s002_det_01_case_must_match`; `s002_det_02_missing_path_and_file_are_no_op`; `s002_det_02_excluded_file_name_is_still_read` (excluding `Cargo.toml` leaves the root marker and its declaration).
- [x] **Step 2: Run** `cargo test --locked --lib files`: failures.
- [x] **Step 3: Implement** D-05.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Skip excluded directories during detection`.

**Done when:** the tests pass and Spec 001's walk tests pass unchanged apart from the new argument.

### Task 3 · PC-003 · Reports

- **Status:** Done. `text::quoted` came with PC-001. `vegapunk project` now passes the manifest's excluded directories to the walk, which the black-box tests of PC-006 exercise.
- **Depends on:** PC-001
- **Size:** S
- **Covers:** 002-PRJ-01, 002-PRJ-02 (D-08)
- **Deliverables:** `src/report.rs`, `src/text.rs` (`pub fn quoted(text: &str) -> String`).

- [x] **Step 1: Write the failing tests:** `s002_prj_01_excluded_line` (absent when empty; `Excluded:  "a", "tests/fixtures"` after the layout lines); `s002_prj_01_paths_are_quoted_and_escaped` (`a, b` stays one path; `"` and `\` escaped); `s002_prj_01_json_excluded_before_complete` (raw text order; `[]` when empty); `s002_prj_02_undecided_advice_names_config` (the five lines of D-08, for each ambiguous reason).
- [x] **Step 2: Run** the tests: failures. **Step 3: Implement.** `Report` gains `exclude: &[String]`.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Show excluded directories and the config advice in reports`.

**Done when:** the tests pass and Spec 001's report tests pass with the new advice.

### Task 4 · PC-004 · `vegapunk init --exclude`

- **Status:** Done. The `init --help` block of `docs/cli.md` changed here, because `tests/docs.rs` pins it; the rest of the documentation is PC-007. Three Spec 001 tests of the undecided message (`ini_03_undecided_lists_components_and_commands`, `ini_03_suggestions_repeat_name_and_json`, and the black-box `ini_03_ambiguous_then_answered`) now expect the `--exclude` suggestion (002-INI-02).
- **Depends on:** PC-001, PC-002, PC-003
- **Size:** M
- **Covers:** 002-INI-01 to 002-INI-03, 002-CFG-04 for `init`; AC-001 to AC-003, AC-011, AC-012 (D-06)
- **Deliverables:** `src/project.rs`, `src/cli.rs`, `src/report.rs` (`undecided`), `src/error.rs` (`InvalidExclude`, `TooLarge`), `tests/project.rs`.

**Interfaces (produces):** `pub fn exclude_path(path: &OsStr) -> Result<String, Error>` in `project`, used again by PC-006; `InitOptions { exclude: Vec<OsString>, .. }`.

- [x] **Step 1: Write the failing black-box tests:** `s002_ini_01_exclusion_decides_the_layout` (AC-001, exact manifest bytes and report lines); `s002_ini_01_repeated_path_is_recorded_once`; `s002_ini_01_invalid_paths_are_usage_errors` (AC-003, each case, nothing written; 255 characters accepted); `s002_ini_01_path_starting_with_a_dash`; `s002_ini_02_suggestions_quote_every_option` (AC-002); `s002_ini_03_order_of_checks` (an invalid name and an invalid path: the name; an invalid path and an existing `.vegapunk`: the path; too large and an existing `.vegapunk`: too large); `cfg_04_init_size_boundary` (AC-012); `s002_prj_01_init_json_excluded` (AC-011).
- [x] **Step 2: Run** `cargo test --locked --test project s002_ini`: failures.
- [x] **Step 3: Implement** D-06 and the `--exclude` option (`ArgAction::Append`, `OsString`).
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Add vegapunk init --exclude`.

**Done when:** the tests pass and `vegapunk init --help` lists `--exclude <PATH>`.

### Task 5 · PC-005 · Replacing the manifest

- **Status:** Done. Corrected after the Codex code review (review section 6): the hard-link refusal now comes before the temporary file, so it does not exercise the clean-up. The clean-up is exercised by the group refusal and by `cmd_08_failed_write_removes_the_temporary_file`, where a file-size limit makes the write fail; `after_cleanup` takes the removal's result, so a failed removal is unit-tested. `cmd_08_failed_directory_sync_reports_the_change` covers the failure after the rename here; PC-006 covers it end to end. `s002_prj_03_project_with_vegapunk_but_no_manifest` checks the message through the binary.
- **Depends on:** PC-001
- **Size:** M
- **Covers:** 002-CMD-05, 002-CMD-06, 002-CMD-08 (before and at the rename), 002-PRJ-03, 002-FS-01 (D-04)
- **Deliverables:** `src/files.rs` (`replace_manifest`, `check_owner`, `Owner`, `Refusal`), `src/error.rs` (`StaleTemporary`, `Unreplaceable`, `AfterChange`, `NoManifest { directory }`).

- [x] **Step 1: Write the failing tests** in `src/files.rs`: `cmd_06_check_owner` (owner, group, and both); `cmd_05_replaces_atomically` (new bytes, no temporary file left); `cmd_05_keeps_private_mode` (`0600` and `0640` under umask `022`, in a child process so the umask does not leak); `cmd_05_temporary_path_taken` (a file, a directory, a dangling link: `StaleTemporary`, each untouched); `cmd_06_hard_link_is_refused` (both names keep the old bytes); `cmd_08_failure_before_rename_cleans_up`; `s002_fs_01_wrong_types_are_refused` (`.vegapunk` a link or a file, the manifest a link); `s002_prj_03_vegapunk_without_manifest` (the new message; `vegapunk project` exits 3).
- [x] **Step 2: Run** the tests: failures. **Step 3: Implement** D-04 with `std::os::unix::fs::{OpenOptionsExt, MetadataExt, PermissionsExt}`.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Replace the manifest atomically, keeping its metadata`.

**Done when:** the tests pass, and `check_owner` has no surviving mutant (checked in PC-008).

### Task 6 · PC-006 · `vegapunk config`

- **Status:** Done. `ByHand` always has the runtime status, rather than its cause's as plan D-09 says: both of its causes are runtime errors, and `Error::status` stays a `const fn`. `cmd_06_check_owner`'s black-box companion is `cmd_06_hard_link_and_group_change_are_refused`; its group half ran on macOS, where the user has several groups. The README help transcript changed here, because `tests/docs.rs` pins it.
- **Depends on:** PC-004, PC-005
- **Size:** M
- **Covers:** 002-CMD-01 to 002-CMD-09, 002-CLI-01; AC-004 to AC-010, AC-012 to AC-017 (D-03, D-07, D-09)
- **Deliverables:** `src/project.rs` (`config`), `src/cli.rs`, `src/error.rs` (`NotCanonical`, `ByHand`), `tests/project.rs`, `tests/cli.rs`.

- [x] **Step 1: Write the failing black-box tests**, one per acceptance criterion, named after the requirement each proves: `cmd_01_round_trip_of_every_change` (AC-004, every intermediate manifest and `project --json`); `cmd_03_change_in_effect_writes_nothing` (AC-005, bytes and modification time; with a comment; with a file at the temporary path); `cmd_04_non_canonical_is_refused` (AC-006, a comment and an inline table); `cmd_04_missing_final_newline_is_not_canonical`; `cmd_02_manifest_problems` (AC-007); `s002_cli_01_usage_errors` (AC-008, including bare `config`, which prints help and exits 2, and `config add exclude -- -x`); `cmd_09_path_before_manifest` (AC-008's last case); `s002_det_02_exclusions_with_no_effect` (AC-009); `cfg_04_config_size_boundary` (AC-012); `cmd_05_mode_is_kept` (AC-013); `cmd_06_group_change_is_refused` (AC-014, where the user has two groups); `cmd_08_failed_directory_sync` (AC-015, `.vegapunk` mode `0333`; then the same command exits 0 with `No change:`); `cmd_08_full_stdout_keeps_the_change` (AC-015, Linux, `/dev/full`); `cmd_08_failure_before_rename` (AC-016); `s002_prj_02_project_advice` (AC-017); `s002_fs_01_linked_vegapunk_is_refused`; `cmd_07_success_lines`. Unit test in `src/project.rs`: `cmd_08_failing_writer_after_the_change`.
- [x] **Step 2: Run** `cargo test --locked`: failures.
- [x] **Step 3: Implement** D-03 and D-07: clap subcommands and dispatch, then `project::config`.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Add vegapunk config`.

**Done when:** every acceptance criterion from AC-004 to AC-017 has a passing test, and `scripts/check` passes.

### Task 7 · PC-007 · Documentation

- **Status:** Done. The audit found that links, owner, and group were all checked after the temporary file was created, against 002-CMD-09; links now come first (review section 2). `tests/docs.rs` checks each action's usage line, not its full help, in `docs/cli.md`; `config --help` is pinned in full.
- **Depends on:** PC-006
- **Size:** S
- **Covers:** 002-DOC-01, 002-CLI-01 (help pinned)
- **Deliverables:** `docs/project.md` (the `detection` table, exclusion rules, canonical manifests), `docs/cli.md` (`config`, `init --exclude`, the order of checks, outcomes after the rename, the no-concurrency assumption), `docs/security.md` (001-FS-04 now allows replacing the manifest; metadata rules; concurrency), `docs/architecture.md`, `docs/roadmap.md` (goal 003), `AGENTS.md`, `README.md` (help transcript regenerated), `tests/docs.rs` (`s002_doc_01_...` for each document, and `s002_cli_01_config_help_is_documented`).

- [x] **Step 1: Write** the failing documentation tests, then the documents.
- [x] **Step 2: Audit** each behavioral sentence against a test or the code, as in Spec 001 (review section 2); check every relative link.
- [x] **Step 3:** `scripts/check`. **Commit:** `Document project configuration`.

**Done when:** the documentation tests pass and the audit is recorded in `review.md`.

### Task 8 · PC-008 · Close-out

- **Status:** Done. Dogfooding, traceability, mutation testing, coverage, and both code-review rounds are recorded in review sections 3 to 7, and CI in section 8. The maintainer authorized the push and pull request [#3](https://github.com/VegapunkOS/vegapunk/pull/3) on 2026-12-05, then accepted ADR-005 by authorizing the merge.
- **Depends on:** PC-007
- **Size:** M
- **Covers:** AC-018; the definition of done
- **Deliverables:** `review.md` completed: each AC with its evidence, the traceability check, the evaluations, and the code-review rounds.

- [x] **Step 1: Dogfood** in a scratch clone: `vegapunk config set layout single`, then `unset layout`, on Vegapunk's own manifest; the bytes return to the committed ones. Record the output.
- [x] **Step 2:** `scripts/check` and `scripts/check --offline`; the traceability check (every requirement ID of `spec.md` names a test).
- [x] **Step 3:** `cargo mutants` on the changed modules; kill or justify every survivor in `review.md`.
- [x] **Step 4:** `cargo llvm-cov`; record coverage of the changed modules and explain any uncovered branch.
- [x] **Step 5:** Codex code review, up to two rounds, as for Spec 001. Mark author-written fixes as not re-verified until a reviewer checks them.
- [ ] **Step 6:** Push and open a draft pull request on `goal-002-project-manifest`; record the CI run.
- [ ] **Step 7:** Ask the maintainer to ratify ADR-005, which also amends ADR-004 rule 6.

**Done when:** every acceptance criterion has evidence in `review.md`, and every review finding is fixed or explicitly accepted.
