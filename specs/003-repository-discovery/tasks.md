# Spec 003 — Tasks

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement these tasks one at a time. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** a repository section in `vegapunk init` and `vegapunk project`: version control, CI, test configuration, code quality, agent instructions, and documents, learned from names, with the branch from `.git/HEAD`.

**Architecture:** a new module `discover` with no I/O holds the marker table, the head grammar, and the grouping into findings. `files::walk` lists the listed hidden directories with their own limit and collects discovery entries; `detect::analyze` keeps discovery gaps out of the layout rule; `report` renders the section.

**Tech stack:** as in Spec 001. No new dependency.

**Spec:** [spec.md](spec.md) (what), [plan.md](plan.md) (how), and [ADR-006](../../docs/adr/006-discovery-reads-names.md). Read all three before any task. Plan decisions are cited as D-NN.

Each task is one reviewable change. A task is done only when its **Done when** conditions are verified, not when its files exist. **Status** records the verified state; evidence goes in [review.md](review.md). **Sizes:** `S` is up to half a session, `M` about one session.

## Global constraints

- Every constraint of [Spec 001's tasks](../001-project-manifest/tasks.md#global-constraints) still applies: `scripts/check` after every task, the lints, no environment variables, network, or child processes in Vegapunk itself, fixtures built in code.
- Test names start with the requirement ID: `dis_03_...` for 003-DIS-03, `vcs_02_...`, `rep_01_...`, and `s003_det_01_...`, `s003_fs_01_...`, `s003_doc_01_...` where an earlier spec has the prefix.
- Tests that depend on permissions call `permissions_apply()` first; special files that could block a read are used under a timeout; child processes under coverage get `LLVM_PROFILE_FILE=/dev/null`.
- Local commits are authorized for goal 004. Push and the pull request come after the close-out evidence, with the maintainer's authorization; never merge without it.

## Review focus

Inputs the spec implies but no acceptance criterion names. Each has a test in the task listed.

1. A listed hidden directory that is a regular file, such as a file named `.github`: not listed, no gap, no finding (RD-003 `dis_05_listed_hidden_file_is_not_listed`).
2. An unreadable `.git` directory: Git is found from the root entry, the head is unknown, and there is a discovery gap at `.git` that leaves the layout decided (RD-003 `s003_det_01_unreadable_git_is_a_discovery_gap`).
3. Document names folded for ASCII only: `LİCENSE`, with a dotted capital I, is not a license (RD-002 `dis_04_case_folding_is_ascii_only`).
4. Exactly three evidence paths are shown in full, without `(+0 more)` (RD-004 `rep_01_three_paths_are_not_shortened`).
5. The same document in two places, `README.md` at the root and `docs/readme.md`: one finding with both (RD-002 `dis_01_one_finding_per_name`).

## Dependency graph

```mermaid
graph LR
  RD001[RD-001 Escaping] --> RD004[RD-004 Reports]
  RD002[RD-002 Markers and head] --> RD003[RD-003 Walk]
  RD002 --> RD004
  RD003 --> RD005[RD-005 init and project]
  RD004 --> RD005
  RD005 --> RD006[RD-006 Documentation]
  RD006 --> RD007[RD-007 Close-out]
```

RD-001 and RD-002 can run in parallel.

## Backlog

### Task 1 · RD-001 · Escaping bidirectional characters

- **Status:** Done. Usage errors use the same rule: `error::escape_controls`, the second line of defense for clap's messages, now calls `text::needs_escape` (`rep_03_usage_errors_escape_bidirectional_characters`, red first). `rep_03_bidirectional_characters_in_arguments_are_escaped` in `tests/cli.rs` was written after `escape` changed, so it is a regression test.
- **Depends on:** nothing
- **Size:** S
- **Covers:** 003-REP-03, text part (plan D-06)
- **Deliverables:** `src/text.rs`.

- [x] **Step 1: Write the failing tests:** `rep_03_bidirectional_characters_are_escaped` (each of U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069 becomes `\u{…}`; U+200D, a joiner, and ordinary letters stay); `rep_03_quoted_escapes_bidirectional_characters`.
- [x] **Step 2: Run** `cargo test --locked --lib text`: failures.
- [x] **Step 3: Implement** in `escape`, which `quoted` uses.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Escape bidirectional formatting characters in text output`.

**Done when:** the tests pass and every existing escaping test still passes.

### Task 2 · RD-002 · Discovery markers, the head, and findings

- **Status:** Done. The tests ran red against stubs first (12 of 16 failed; the 4 that passed check rejections and labels). `Category::lowercase` was added for the `Not found:` row, and `Listing`'s new fields are `crate::discover::Entry` and `detect::HeadFile`. `AGENTS.md` and `docs/architecture.md` list the new module, as `tests/docs.rs` requires.
- **Depends on:** nothing
- **Size:** M
- **Covers:** 003-DIS-01, 003-DIS-03, 003-DIS-04, 003-DIS-06, 003-VCS-01, the grammar of 003-VCS-02 (D-01, D-03, D-04)
- **Deliverables:** `src/discover.rs`, declared in `src/lib.rs`; `Listing` gains `discovered` and `head` in `src/detect.rs`, empty in every existing constructor.

**Interfaces (produces):**

```rust
pub enum Category { VersionControl, Ci, TestConfiguration, CodeQuality, AgentInstructions, Documents }
impl Category { pub const ALL: [Category; 6]; pub const fn label(self) -> &'static str; pub const fn key(self) -> &'static str; }
pub enum Entry { File, Directory }
pub fn marker(directory: &RelPath, name: &[u8], entry: Entry) -> Option<&'static Marker>;
pub enum GitHead { Branch(String), Detached, Unknown, File }
pub fn parse_head(bytes: &[u8]) -> GitHead;
pub enum HeadFile { NotRead, Unusable, Read(Vec<u8>) }        // in detect.rs, next to Listing
pub struct Finding { pub category: Category, pub name: &'static str, pub evidence: Vec<RelPath>, pub head: Option<GitHead> }
pub fn findings(listing: &Listing) -> Vec<Finding>;
pub const LISTED_HIDDEN: [&str; 7];
```

- [x] **Step 1: Write the failing tests:** `dis_03_patterns` (each pattern kind with its accepted and rejected names, including the configuration extensions, `jest.config.js.bak`, `eslint.config.js.example`, `README.md.orig`, `LICENSE-MIT`, `.github/workflows/.yml`); `dis_03_places_and_entry_types` (a marker in the wrong directory or of the wrong type matches nothing; `Anywhere` never matches in a hidden directory); `dis_03_no_entry_matches_two_markers` (every pattern's sample names checked against the whole table); `dis_04_documents_ignore_ascii_case`; `dis_04_case_folding_is_ascii_only`; `dis_04_other_categories_compare_bytes`; `vcs_01_version_control_markers`; `vcs_02_branch_names` (each rule of D-03, accepted and rejected, 255 and 256 bytes); `vcs_02_head_contents` (every content of AC-002); `dis_01_findings_group_by_name` and `dis_01_one_finding_per_name`; `dis_06_findings_are_sorted`; `vcs_01_git_file_is_a_file_head`.
- [x] **Step 2: Run** `cargo test --locked --lib discover`: compile failure, then failures.
- [x] **Step 3: Implement** D-01, D-03, and D-04.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Add the discovery markers, the head grammar, and findings`.

**Done when:** the tests pass and no existing test changes.

### Task 3 · RD-003 · The walk lists hidden directories and reads the head

- **Status:** Done. The new tests were red as a compile failure (no `HeadFile`, `HEAD_BYTES`, or `hidden_entries`); mutation testing in RD-007 checks that each one bites. `files.rs`'s private `Entry` became `Named`, to free the name for `discover::Entry`. Spec 001's `det_01_hidden_and_listed_dirs_are_skipped` compared the whole listing, so it now expects `.git` as Git's evidence; its assertion that no marker counts is unchanged. While writing the walk, the spec's wording on excluded entries was aligned with 002-DET-02: exclusion applies to directories only, so an excluded file name still proves its finding (003-DIS-03, plan D-02).
- **Depends on:** RD-002
- **Size:** M
- **Covers:** 003-DIS-05, 003-DET-01, the reading part of 003-VCS-02, 003-FS-01 (D-02, D-05)
- **Deliverables:** `src/files.rs`, `src/detect.rs`.

**Interfaces (produces):** `Limits { entries, file_bytes, hidden_entries }`, with `LIMITS.hidden_entries == 1_000`; `HEAD_BYTES == 1024`; `walk` fills `discovered` and `head`.

- [x] **Step 1: Write the failing tests:** `dis_05_listed_hidden_directories_are_listed` (each of the seven, and the names found there); `dis_05_nothing_below_is_listed` (unreadable `.git/hooks` and `.github/ISSUE_TEMPLATE`: no gap; `.github/ISSUE_TEMPLATE/AGENTS.md` not found); `dis_05_listed_hidden_file_is_not_listed`; `dis_05_hidden_budget_is_separate` (paired fixtures: at the walk's budget with hidden entries, still complete; and the same over the hidden limit, a discovery gap, the walk going on); `dis_05_excluded_hidden_directory_is_not_entered`; `dis_03_excluded_directory_marker_is_no_evidence`; `dis_03_symbolic_links_prove_nothing` (at `.github`, `.github/workflows`, `.git`, `docs/adr`, `README.md`); `vcs_02_read_head` (regular file, FIFO under a timeout, directory, symbolic link, second hard link, 1,024 and 1,025 bytes, unreadable); `s003_det_01_discovery_gap_keeps_the_layout`; `s003_det_01_unreadable_git_is_a_discovery_gap`; `s003_det_01_layout_table_is_unchanged` (`monorepo` with an entry-limit gap after a declaration and two project directories); `s003_fs_01_hidden_project_markers_are_ignored` (`.github/workflows/Cargo.toml` is no component).
- [x] **Step 2: Run** `cargo test --locked --lib files detect`: failures.
- [x] **Step 3: Implement** D-02 and D-05. Extend the `det_06` property test's pool with discovery markers at their places and elsewhere.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `List the hidden directories discovery needs and read the head`.

**Done when:** the tests pass and every Spec 001 and 002 walk test passes unchanged.

### Task 4 · RD-004 · Reports

- **Status:** Done. The tests were red as a compile failure (no `repository` function, no `findings` field). Passing the findings from `init` and `project` was moved here from RD-005, because every whole-report test changes with the section: `prj_02_text_report_matches_d11`, `prj_01_reports_and_changes_nothing`, and the README transcript gained `Repository: nothing found`. RD-005 keeps the black-box tests of the criteria.
- **Depends on:** RD-001, RD-002
- **Size:** S
- **Covers:** 003-REP-01, 003-REP-02 (D-06)
- **Deliverables:** `src/report.rs`; `Report` gains `findings: &[Finding]`.

- [x] **Step 1: Write the failing tests:** `rep_01_repository_rows` (exact text for a set of findings with Git's four heads); `rep_01_evidence_is_shortened_after_three`; `rep_01_three_paths_are_not_shortened`; `rep_01_not_found_row` and `rep_01_not_found_when_incomplete`; `rep_01_nothing_found` (complete and incomplete); `rep_02_json_repository_shape` (key order, `head` for Git and null for others, every path); `rep_02_discovery_gap_text` (`stopped at 1,000 entries in .github/workflows`).
- [x] **Step 2: Run** `cargo test --locked --lib report`: failures.
- [x] **Step 3: Implement** D-06.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Show the repository's findings in both reports`.

**Done when:** the tests pass.

### Task 5 · RD-005 · `init` and `project`

- **Status:** Done, with three deviations. (1) The black-box tests live in a new `tests/discovery.rs`, listed in `AGENTS.md`, instead of the 2,000-line `tests/project.rs`. (2) They passed on their first run, because RD-004 had already wired the findings into `init` and `project`: they are acceptance tests written after the code, and mutation testing in RD-007 checks that they bite. (3) Writing AC-012's test showed that the JSON report held U+202E raw, which the criterion forbids: `report::escape_bidirectional` now writes bidirectional characters as `\uXXXX` escapes (`rep_03_json_escapes_bidirectional_characters`, red first), and 003-REP-03 and plan D-06 say so. AC-012's name that is not valid UTF-8 runs on Linux only, because APFS refuses such names, as in Spec 001. AC-008's paired fixtures at the walk's budget are the unit test `dis_05_hidden_budget_is_separate`, with a small budget; the black-box test covers the hidden limit. AC-009 is the property test extended in RD-003.
- **Depends on:** RD-003, RD-004
- **Size:** M
- **Covers:** 003-DIS-01, 003-DIS-02, and AC-001 to AC-013 end to end
- **Deliverables:** `src/project.rs` (done in RD-004), `tests/discovery.rs`.

- [x] **Step 1: Write the failing black-box tests,** one or more per criterion: `dis_01_full_repository` (AC-001, `init` and `project`, text and JSON); `vcs_02_head_cases` (AC-002); `dis_03_wrong_places_and_types` (AC-003); `dis_03_links_are_not_followed` (AC-004); `dis_05_hidden_directories_stay_unwalked` (AC-005); `dis_05_exclusions` (AC-006); `s003_det_01_discovery_gap` (AC-007); `dis_05_budget` (AC-008); `rep_01_nothing_found` (AC-010); `rep_01_shortening_and_documents` (AC-011); `rep_03_hostile_names` (AC-012); `dis_02_nothing_runs` (AC-013). Update every existing test that compares a whole text report.
- [x] **Step 2: Run** `cargo test --locked --test project`: failures.
- [x] **Step 3: Implement:** compute the findings once per command and pass them to the report.
- [x] **Step 4: Run** the tests and `scripts/check`. **Commit:** `Report the repository in init and project`.

**Done when:** the tests pass, and the README transcript test is regenerated in RD-006.

### Task 6 · RD-006 · Documentation

- **Status:** Done. `s003_doc_01_marker_tables_match_docs` failed before the section existed. The README's example now runs in a repository with Git, CI, and two documents, and `s002_doc_01_readme_examples_match_the_binary` builds the same tree. The audit (review section 2) found two defects, fixed test first: C1 control characters in branch names and in the JSON report, and the wording of incomplete detection.
- **Depends on:** RD-005
- **Size:** M
- **Covers:** 003-DOC-01, AC-014 (D-07)
- **Deliverables:** `docs/project.md` (section "Repository discovery"), `docs/cli.md`, `docs/security.md`, `docs/architecture.md`, `AGENTS.md`, `docs/roadmap.md`, `README.md`; the docs-table test in `src/discover.rs`; `tests/docs.rs` as needed.

- [x] **Step 1: Write the failing test:** `s003_doc_01_marker_tables_match_docs`.
- [x] **Step 2: Write** the documents; the README transcript and its test follow the new report.
- [x] **Step 3: Audit** `docs/cli.md`, `docs/security.md`, and ADR-006 against the code and the tests, and record it in review.md.
- [x] **Step 4: Run** `scripts/check`. **Commit:** `Document repository discovery`.

**Done when:** the docs tests pass and the audit is recorded.

### Task 7 · RD-007 · Close-out

- **Status:** Done. Dogfooding, traceability, mutation testing, coverage, both code-review rounds, and the acceptance table are recorded (review sections 3 to 7). The maintainer authorized the push on 2026-12-05; CI run 47537957146 of [#4](https://github.com/VegapunkOS/vegapunk/pull/4) passed on both platforms. Ratifying ADR-006 is the maintainer's, by merging.
- **Depends on:** RD-006
- **Size:** M
- **Covers:** AC-015, AC-016
- **Deliverables:** `review.md`.

- [ ] Dogfooding on this repository (AC-015).
- [ ] Traceability: every requirement ID has a test named after it.
- [ ] Mutation testing restricted to this spec's lines, and coverage.
- [ ] Up to two Codex review rounds on the code; each finding fixed test first or accepted with a reason.
- [ ] Push, the pull request, and CI, when the maintainer authorizes them; ADR-006 is ratified by the maintainer at merge.

**Done when:** every acceptance criterion has its evidence in review.md.
