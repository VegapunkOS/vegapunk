# Spec 003 — Review

This file records the reviews of Spec 003 and, at close-out, the evidence for each acceptance criterion.

## 1. Review of the spec and plan before implementation

| Field | Value |
|---|---|
| Date | 2026-12-05 |
| Reviewer | Codex CLI 0.169.1 (`codex exec`, read-only sandbox), a different model family from the author |
| Target | Commit `01d9882`: `spec.md` and `plan.md` as first written under the maintainer's delegation |
| Rounds | One |

The reviewer read the spec, the plan, Specs 001 and 002, the security, project, and CLI documents, and the detection, walk, and report code. Verdict: revise before implementation. The author then revised the spec and the plan and wrote ADR-006. **These revisions were written by the author and have not been re-verified by the reviewer.**

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Blocker | Any bytes after `ref: refs/heads/` would be shown as the branch, so a hostile or malformed `HEAD` could put arbitrary text, secrets included, into reports. | Fixed. A branch is shown only when it is 1 to 255 bytes of UTF-8 that follow Git's reference-name rules; any other content is `unknown` and never echoed (003-VCS-02, plan D-03, ADR-006 rule 6). |
| 2 | Major | A `.git/HEAD` hard-linked to a file elsewhere would let the new reader consume bytes of that file. | Fixed. `HEAD` is read only when it has one link, checked on the open handle (003-VCS-02, 003-FS-01); AC-002 has a hard-linked `HEAD`. With finding 1, nothing but a valid branch name could be shown anyway. |
| 3 | Major | "Reaching the entry limit still makes the layout undecided wherever it happens" contradicted Spec 001's table, where a declaration and two project directories give `monorepo` even with a gap. | Fixed: the author's wording was wrong. 003-DET-01 now changes nothing in Spec 001's table except that discovery gaps do not count; plan D-08 tests the `monorepo` precedence. |
| 4 | Major | Counting the hidden directories' entries in the walk's budget would change results of Specs 001 and 002: `.git` sorts first and could use up the budget. | Fixed. Each listed hidden directory has its own limit of 1,000 entries, outside the walk's budget, which counts exactly what it did before; past the limit there is a discovery gap and the walk goes on (003-DIS-05, 003-DET-01, plan D-02). AC-008 tests both. |
| 5 | Major | The plan stripped only a final `\n`, so a branch line ending in `\r\n` would keep the `\r` in the name, against AC-002. | Fixed by finding 1's grammar: a `\r`, any control character, or a second line makes the head `unknown`. AC-002 lists each case. |
| 6 | Major | A missing finding does not prove that a directory was never listed or a file never opened; special files and case variants were missing. | Fixed in the criteria. AC-005 makes `.github/ISSUE_TEMPLATE` and `.git/hooks` unreadable: detection stays complete only if they are never listed. AC-002 adds a FIFO `HEAD`, `.git/head`, and `.Git`; AC-005 a FIFO `AGENTS.md`. Starting a process stays banned statically by the lint and the source test (AC-013). |
| 7 | Major | With `.github/workflows` unreadable, the reports would say "not found: CI" although CI was never searched. | Fixed. An empty category proves absence only when detection is complete; the text says `(detection is incomplete)` after `Not found:` (003-REP-01, 003-REP-02). AC-007 checks both reports. |
| 8 | Minor | An unread `.git` file proves neither a linked worktree nor a submodule. | Fixed. It is reported as `Git, .git is a file`, with the state `file`, and no claim about its target (003-VCS-01). |
| 9 | Minor | Excluding a directory marker's own path, such as `docs/adr`, still reported it. | Fixed. An entry whose own path is excluded proves nothing (003-DIS-03); AC-006 excludes `docs/adr` and `.cursor/rules` directly. |
| 10 | Minor | Open-ended prefixes such as `jest.config.*` matched backups and templates, and could overlap the technology table. | Fixed. Configuration names take an explicit list of extensions, and document names a single extension (plan D-01); AC-003 has `jest.config.js.bak`, `eslint.config.js.example`, and `README.md.orig`. The two tables are independent by rule (003-DIS-03). |
| 11 | Minor | `.claude/CLAUDE.md`, `.github/README.md`, and `docs/README.md` are documented locations that the tables missed. | Fixed. `.claude` is a listed hidden directory, and README is found at `.`, `.github`, and `docs` (plan D-01). |
| 12 | Minor | Comma-joined paths are ambiguous, and the text escaper left Unicode bidirectional formatting characters intact. | Bidirectional characters: fixed for every text output (003-REP-03, AC-012). Comma-joined paths: kept, as for components since Spec 001; the JSON report is the unambiguous form (spec, section 7). |
| 13 | Minor | AC-001 checked only `project`; documentation beyond the tables was unchecked; the plan claimed a black-box test for every criterion. | Fixed. AC-001 compares `init` and `project`; AC-014 adds an audit of `docs/cli.md`, `docs/security.md`, and ADR-006; the spec and plan say which criteria are tests and which are checks. |
| 14 | Minor | Reading Git metadata crosses a boundary the security baseline listed as closed, which AGENTS.md says needs an ADR. | Fixed. [ADR-006](../../docs/adr/006-discovery-reads-names.md) records what detection and discovery may read and run, for this and later specs. Decided under the maintainer's delegation; the maintainer ratifies it by merging. |

The reviewer had no questions for the maintainer.

## 2. Documentation audit (RD-006, AC-014)

The author compared each statement of ADR-006, `docs/cli.md`, `docs/security.md`, and the new sections of `docs/project.md` with the code and the tests. The marker tables are checked by `s003_doc_01_marker_tables_match_docs`, both ways, and the configuration extensions by the same test; the tests cited in `docs/security.md`, section 8, by `doc_03_security_baseline_cites_tests_that_exist`.

| Document | Statement | Evidence |
|---|---|---|
| ADR-006 rules 2 and 4 | Detection and discovery read only the root `Cargo.toml` and `package.json` and `.git/HEAD`; a `.git` file is never read | `files::walk` opens files only through `read_root_file`, for those two names at the root, and `read_head`, for `HEAD` in `.git`; `vcs_02_head_cases` (the path in a `.git` file never appears) |
| ADR-006 rule 3 | Nothing runs | The lint on `std::process::Command`, `s001_cli_04_files_module_starts_no_process_and_uses_no_network`, `dis_02_nothing_runs` |
| ADR-006 rule 6 | A value from a file is shown only when it matches a strict grammar | `parse_head`; `vcs_02_branch_names`, `vcs_02_head_contents`, `vcs_02_head_cases` |
| ADR-006 rule 7 | Hidden directories at fixed paths, with a limit of their own | `enter`, `LISTED_HIDDEN`, `Limits::hidden_entries`; `dis_05_*` |
| `docs/cli.md`, text report | Rows, shortening after three paths, Git's four names, `Not found:` and its note, `nothing found`, the 1,000-entry gap line | `rep_01_*`, `rep_02_discovery_gap_text`, `dis_01_full_repository`, `s003_det_01_discovery_gap`, `dis_05_budget` |
| `docs/cli.md`, JSON report | Key order, `head`, what an empty array proves, escapes | `rep_02_json_repository_shape`, `rep_03_json_*`, `rep_03_hostile_names` |
| `docs/security.md` | What Vegapunk reads and lists, its limits, the hard-link check, the escapes, and the R07 rows | The tests above; `vcs_02_read_head`; `det_05_limits_match_the_documentation` |
| `docs/project.md` | Places, entry types, case folding, notation, the head, discovery gaps, what an empty category proves | `dis_03_*`, `dis_04_*`, `vcs_*`, `s003_det_01_*` |

The audit found two defects, both fixed:

1. **C1 control characters.** The documents said a valid branch name has no control character, but the grammar rejected only ASCII control characters, and `serde_json` writes DEL and the C1 control characters (U+0080 to U+009F) raw, so a file name could put U+009B, which some terminals read as the start of an escape sequence, into the JSON report. Fixed test first: the branch grammar rejects every control character (`vcs_02_branch_names` gained `\u{9b}` and `\u{85}`, red first), and the JSON report writes DEL, C1, and bidirectional characters as `\uXXXX` (`rep_03_json_escapes_delete_and_c1_controls`, red first). 003-REP-03, plan D-03 and D-06, and `docs/cli.md` say so.
2. **Incomplete detection.** `docs/project.md` said detection is incomplete only when something could hide a project marker or a declaration. It now lists discovery gaps too.

This audit was done by the author; it is not an independent review.

## 3. Dogfooding (AC-015)

`vegapunk project` in this repository, at commit `8bef596` on branch `goal-004-repository-discovery`, exits 0 with detection complete:

```
Repository:
  Version control      Git, branch goal-004-repository-discovery   .git
  CI                   GitHub Actions                              .github/workflows/ci.yml
  Code quality         Clippy                                      clippy.toml
                       cargo-deny                                  deny.toml
  Agent instructions   AGENTS.md                                   AGENTS.md
                       Claude Code                                 CLAUDE.md
  Documents            Architecture decisions                      docs/adr
                       Contributing guide                          CONTRIBUTING.md
                       License                                     LICENSE
                       README                                      README.md
                       Security policy                             SECURITY.md, docs/security.md
  Not found:           test configuration
```

`vegapunk project --json` gives the same findings, with `head` as `{"state": "branch", "branch": "goal-004-repository-discovery"}`. Every finding AC-015 names is there. Two observations, kept as they are:

- `docs/security.md`, this repository's threat model, counts as a security policy, because code hosts look for `SECURITY.md` in `docs` too and the documents category ignores case. Findings are observations by name, and judging them is goal 006's.
- "Not found: test configuration" for a Rust project with 375 tests: Cargo's test runner needs no configuration file, which `docs/project.md` says next to the table.

## 4. Evaluations

**Traceability.** Each of the 14 requirement IDs in `spec.md` has at least one test named after it (a short script, not committed): from 1 test (003-DIS-02, 003-DIS-06, 003-DOC-01, 003-FS-01) to 11 (003-REP-01). Determinism (003-DIS-06) is also checked by Spec 001's property test `det_06_creation_order_does_not_change_the_listing`, whose pool now holds discovery markers at their places and elsewhere (AC-009).

**Mutation testing.** `cargo mutants` 27.1.0, restricted with `--in-diff` to the lines this spec changed in `src/` (`git diff main...8bef596`), with `-j 2` and the 100,001-file test skipped as before.

- **Run 1** (commit `8bef596`): 146 mutants, 134 caught, 11 unviable, 1 missed, no timeout. The missed mutant turned `if !hidden` into `if hidden` where a listing fails partway, so that a listed hidden directory's entries would count against the walk's budget. A real filesystem cannot make a listing fail after some entries in a test, so the budget's cost is now one function, `files::cost`, used on both paths (commit `106c57f`).
- **Run 2** (commit `106c57f`, `src/files.rs` only): 25 mutants, 24 caught, 1 unviable.

- **Run 3** (commit `974bbfd`, the lines the round-1 fixes changed in `src/`): 20 mutants, 20 caught.

No mutant of this spec's code survives.

**Coverage.** `cargo llvm-cov` 0.9.3, all tests but the 100,001-file one, at commit `106c57f`: 97.50% of regions and 97.25% of lines overall; `discover.rs` 95.81% of lines, `report.rs` 99.80%, `text.rs` 100%, `files.rs` 96.70%, `detect.rs` 95.40%. The uncovered lines of this spec's code are the `const fn` constructors of the discovery table, evaluated at compile time as Spec 001's are, and the unreachable error branch of JSON serialization.

## 5. Code review, round 1

| Field | Value |
|---|---|
| Date | 2026-12-05 |
| Reviewer | Codex CLI 0.169.1 (`codex exec`, workspace-write sandbox in a private clone, no network), a different model family from the author |
| Target | Commit `106c57f`: RD-001 to RD-006 and the first part of RD-007 |

The reviewer ran `cargo test --locked` (375 tests), `scripts/check --offline`, and `git diff --check`, compared 30 runs of the binary against `main` (the same exit codes, diagnostics, manifest bytes, and JSON fields outside `repository`), and probed the hidden budget, symbolic and hard links, FIFOs, case variants, unreadable directories, and escaping with a script of its own. Socket binding was denied by its sandbox, so sockets were checked through the entry-type filter. Verdict: revise.

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Major | Two diagnostics held raw bidirectional characters: the commands `init` suggests for an undecided layout repeat `--name` and `--exclude` in shell quotes, and `config`'s edit by hand writes a TOML string. | Fixed by refusing the characters at the source: a project name or an excluded directory may not contain a bidirectional formatting character (`NameProblem::Bidirectional`, `PathProblem::Bidirectional`), so no manifest, suggested command, or edit by hand can hold one, and a manifest cannot read differently from what it says. 003-REP-03 narrows 001-MAN-03 and 002-CFG-02. `rep_03_bidirectional_characters_are_refused` (unit) and `rep_03_bidirectional_names_are_refused` (black box: `init --name`, `init --exclude`, `config add exclude`, and a directory name) were red first. |
| 2 | Major | When the walk's budget ran out in a directory that sorts before `.git`, such as `!early`, the walk stopped before listing the hidden directories, so Git's head became unknown and CI empty, against 003-DIS-05. | Fixed. After the walk's budget runs out, the walk skips the pending directories without a hidden component, as it stopped before, but still lists the pending listed hidden directories (plan D-02). `dis_05_hidden_directories_are_listed_after_the_walk_stops`, red first. |
| 3 | Minor | `ref: refs/heads/HEAD` was a branch, though `git check-ref-format --branch HEAD` refuses it. | Fixed: `HEAD` is not a valid branch name (`vcs_02_branch_names`, red first); plan D-03 and `docs/project.md` say so. |
| 4 | Minor | The documents promised at most 1 KiB of `HEAD`, but the code reads one byte more to tell a larger file. | Fixed in wording, as for Spec 001's reads: 003-VCS-02 and `docs/project.md` now say "and one byte more". |
| 5 | Minor | The FIFO case of `vcs_02_read_head` had no timeout, and the black-box helper waited for the child before reading its output, which a large report could block. | Fixed. The FIFO case runs on another thread with a five-second limit; `run_in` reads both outputs while the child runs and reaps it on timeout. |
| 6 | Minor | The property test cited for AC-009 compared listings and detection, not findings or reports. | Fixed: it now compares the findings and both rendered reports. |
| 7 | Minor | ADR-006 and the security baseline promised that no secret could reach a report, but a valid branch name is still text the repository chose. | Fixed in wording: the guarantee is that credential files are never read and only a valid branch name is shown; ADR-006, `docs/security.md` (SEC-A01), and `docs/project.md` say so. |
| 8 | Minor | `docs/project.md` said the walk stops at the limit, without the hidden directories' own limit. | Fixed, with finding 2's rule. |
| 9 | Minor | AC-016 was still open: no mutation, coverage, or CI evidence at the reviewed commit. | Mutation testing and coverage were recorded in section 4 after the reviewed commit; CI waits for the maintainer's authorization to push. |

**These fixes were written by the author; round 2 re-verifies them.**

## 6. Code review, round 2

| Field | Value |
|---|---|
| Date | 2026-12-05 |
| Reviewer | Codex CLI 0.169.1, as in round 1 |
| Target | Commit `974bbfd`: the round-1 fixes |

The reviewer reran `scripts/check --offline` (378 tests) and `git diff --check`, its round-1 probes, and new ones: the `!early` case at the real 100,000-entry limit, with an oversized `.buildkite` as well, in two creation orders (byte-identical JSON); every bidirectional case through `init`, `config`, a directory name, and manifests, raw and TOML-escaped; `ref: refs/heads/HEAD` against `git check-ref-format --branch`; a FIFO `HEAD`; and a 220,249-byte report through the new `run_in`. It also ran `cargo mutants` on the fix commit (20 caught) and `cargo llvm-cov` (97.31% of lines).

| Round-1 item | Round 2 |
|---|---|
| 1. Raw bidirectional characters in diagnostics | Fixed |
| 2. The walk's budget hid the hidden directories | Fixed |
| 3. `HEAD` as a branch | Fixed |
| 4. The extra byte read from `HEAD` | Fixed |
| 5. Timeouts in tests | Fixed |
| 6. The property test | Fixed |
| 7. The promise about secrets | Partly fixed: the SEC-A01 row still said secret-like content never appears (new finding below, fixed) |
| 8. The walk's limit in `docs/project.md` | Fixed |
| 9. AC-016's evidence | Partly fixed: CI has not run for the branch |

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Minor | The narrower rules for names and paths have no ADR, and Specs 001 and 002 do not point to them. | Cross-links added to 001-MAN-03 and 002-CFG-02. No ADR: schema 0 is unreleased (ADR-005 rule 7), the per-key rules of the format live in the specifications and `docs/project.md`, as 002-CFG-02's did without an ADR, and narrowing them is reversible: relaxing them later breaks no manifest. Decided under the maintainer's delegation. |
| 2 | Minor | `docs/security.md` said every read limit makes detection incomplete and never fails a command, which is wrong for `HEAD` (the head is unknown) and for the manifest (exit code 3). | Fixed: the row states each limit's outcome. |
| — | Minor | Round-1 item 7: SEC-A01 still promised that secret-like `HEAD` content never appears. | Fixed: the row says that content which is not a valid branch name is withheld, and that a valid name is shown even if it looks like a token. |

**These fixes are wording only, written by the author, and not re-verified by the reviewer.** Plan D-08 allows two rounds; round 2 found no blocker or major issue, so there is no round 3.

## 7. Acceptance criteria

"Pass" means the named tests passed in `scripts/check --offline` on macOS arm64 at the close-out commit, and in CI on Linux x86_64 and macOS arm64: run 47537957146 of [#4](https://github.com/VegapunkOS/vegapunk/pull/4) passed both jobs at `04e565d`, including the Linux-only part of `rep_03_hostile_names`.

| AC | Evidence | Result |
|---|---|---|
| AC-001 | `dis_01_full_repository`: the exact text section of `init`, equal to `project`'s, and the JSON of both | Pass |
| AC-002 | `vcs_02_head_cases` (black box, every content and special file), `vcs_02_read_head`, `vcs_02_head_contents`, `vcs_02_branch_names` | Pass |
| AC-003 | `dis_03_wrong_places_and_types`, `dis_03_patterns`, `dis_03_places_and_entry_types` | Pass |
| AC-004 | `dis_03_links_are_not_followed` (a FIFO behind the linked `.git`, under a timeout), `dis_03_symbolic_links_prove_nothing` | Pass |
| AC-005 | `dis_05_hidden_directories_stay_unwalked`, `dis_05_nothing_below_is_listed` | Pass |
| AC-006 | `dis_05_exclusions`, `dis_03_excluded_directory_marker_is_no_evidence`, `dis_05_excluded_hidden_directory_is_not_entered` | Pass |
| AC-007 | `s003_det_01_discovery_gap`, `s003_det_01_discovery_gap_keeps_the_layout`, `s003_det_01_unreadable_git_is_a_discovery_gap` | Pass |
| AC-008 | `dis_05_hidden_budget_is_separate` (paired fixtures at a small walk budget), `dis_05_budget` (1,001 workflows), `dis_05_hidden_directories_are_listed_after_the_walk_stops` | Pass |
| AC-009 | `det_06_creation_order_does_not_change_the_listing` (findings and both reports), `dis_06_findings_are_sorted` | Pass |
| AC-010 | `rep_01_nothing_found` (black box and unit) | Pass |
| AC-011 | `rep_01_shortening_and_documents`, `rep_01_evidence_is_shortened_after_three` | Pass |
| AC-012 | `rep_03_hostile_names` (the name that is not valid UTF-8 on Linux only), `rep_03_json_escapes_*`, `rep_03_bidirectional_names_are_refused` | Pass (the Linux part in CI run 47537957146) |
| AC-013 | `dis_02_nothing_runs`, with the static ban on starting processes | Pass |
| AC-014 | `s003_doc_01_marker_tables_match_docs` and the audit in section 2 | Pass |
| AC-015 | Section 3 | Pass |
| AC-016 | Sections 4 to 6; CI run 47537957146 | Pass |
