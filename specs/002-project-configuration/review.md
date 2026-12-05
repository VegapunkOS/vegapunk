# Spec 002 — Review

This file records the reviews of Spec 002 and, at close-out, the evidence for each acceptance criterion.

## 1. Review of the spec and plan before implementation

| Field | Value |
|---|---|
| Date | 2026-12-04 |
| Reviewer | Codex CLI 0.169.1 (`codex exec`, workspace-write sandbox, no network), a different model family from the author |
| Target | Commit `64480c3`: `spec.md`, `plan.md`, and ADR-005 as first written under the maintainer's delegation, in a private clone |
| Rounds | One |

The reviewer read the spec, the plan, ADR-004 and ADR-005, and the Spec 001 code they build on. It ran the baseline tests (222 passed; `scripts/check` itself could not finish because the disk was full) and probes of the pinned `toml`, `serde`, and clap crates. Verdict: revise before implementation. The author then revised the spec, the plan, and ADR-005. **These revisions were written by the author and have not been re-verified by the reviewer.** The code-review rounds at close-out cover them.

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Blocker | Valid exclusions can produce a manifest over 64 KiB, which Vegapunk itself then cannot read: with the name `acme`, 252 paths of 255 characters make 65,409 bytes and 253 make 65,668. | Fixed. 002-CFG-04: Vegapunk never writes more than it reads; the request is a usage error (2), checked before anything is created. AC-012 tests the exact boundary for `init` and `config` (plan D-01). |
| 2 | Major | Exit code 3 can arrive after the change took effect: a failed sync of `.vegapunk` after the rename, or a failed success line. | Fixed. 002-CMD-08 states the outcome before and after the rename, and every message says whether the change was made. Running the same command again is always safe, because changes are idempotent; `config` does not try to restore the old file (plan D-04). AC-015 and AC-016. |
| 3 | Major | A rename publishes the temporary file's mode, owner, and inode: a private manifest could become readable, and hard links would be separated. | Fixed. The temporary file is created with mode `0600` and given the manifest's permission bits before any byte is written; a manifest with other hard links, or a different owner or group, is refused (002-CMD-05, 002-CMD-06, ADR-005 rule 4). Access control lists, extended attributes, and file flags are documented as not preserved. AC-013 and AC-014. |
| 4 | Major | Adding a key to schema 0 contradicts ADR-004 rule 6. | Resolved by ADR-005 rule 7, which amends rule 6: a new key means a new schema once that schema is released. No release has shipped schema 0, and Spec 001 and Spec 002 both ship in v0.1. ADR-004 notes the amendment. Decided under the maintainer's delegation; the maintainer ratifies it by merging, with ADR-005. |
| 5 | Major | serde reads an array as a struct, so `detection = [["x"]]` would pass as one exclusion. | Fixed in the plan: `detection` is checked to be a table before the typed parse (plan D-01). The same probe showed that `project = [...]` was already accepted in Spec 001: fixed there first, in commit `f88ddfa` (Spec 001 review, section 11). |
| 6 | Major | The no-op and canonical rules were unclear; the refusal claimed the file was edited by hand; the suggested edit did not work for inline tables; the `project` report still advised editing by hand. | Fixed. A change in effect always exits 0 (002-CMD-03). The refusal says the file differs from the form Vegapunk writes (002-CMD-04), and the edit names tables and keys, so it works for any TOML form (plan D-02). The report's advice now names the `config` commands (002-PRJ-02). |
| 7 | Major | An interrupted `init` can leave `.vegapunk` without a manifest, and every suggested command then fails; any entry can sit at the temporary path; concurrent Vegapunk commands were not addressed. | Fixed. 002-PRJ-03 adds a message for `.vegapunk` without a manifest. Anything at the temporary path is reported and left alone (002-CMD-05). The no-concurrency assumption, including two Vegapunk commands, is in the spec (section 2), ADR-005 rule 6, and the documents of 002-DOC-01. |
| 8 | Major | The order of checks was incomplete where it decides the exit code. | Fixed. 002-INI-03 and 002-CMD-09 give the full order, including the current directory and the no-op; a path given twice to `init` is recorded once. AC-005 and AC-008 test combined failures. |
| 9 | Minor | Paths that start with `-`, a comma-joined line that cannot tell `a, b` from two paths, unquoted retry commands, unpinned `config` help, and the README transcript. | Fixed. 002-CLI-01 documents `--exclude=-x` and `--`; the `Excluded:` line quotes each path (002-PRJ-01); suggested commands quote every option (002-INI-02); `tests/docs.rs` will pin every `config` help, and the transcript will be regenerated (plan D-10). |
| 10 | Minor | The budget test could not tell "counts once" from "costs nothing"; unreadable excluded directories, excluded file names, root declarations, and the `.Vegapunk` spelling were unspecified. | Fixed. AC-010 uses paired trees at the budget and one over, and an unreadable excluded directory. 002-DET-01 and 002-DET-02 say what counts and that only directories are excluded; the edge cases cover root declarations and `.Vegapunk`. Membership is a binary search on the sorted list (plan D-05). |
| 11 | Minor | Several acceptance criteria could pass without proving their claim. | Fixed. AC-001 to AC-017 now name exact fixtures, contents, and outputs; AC-004 checks every intermediate manifest and report; AC-011 checks the raw JSON of both commands. |

Changes the author made beyond the findings:

- The first draft forbade excluding `.vegapunk`. Detection never enters a hidden directory, so the rule had no effect and was dropped (plan D-01).
- `config` has no `--json` option: its one line and its exit code are its whole result (plan D-07).

The reviewer had no questions for the maintainer beyond ratifying ADR-005.

## 2. Documentation audit (PC-007)

Date: 2026-12-04. Performed by the author, not an independent reviewer. Each statement about behavior in the changed documents was traced to a test or to the code. `tests/docs.rs` pins the structure: `s002_cli_01_config_help_is_documented` fails when one line of `config --help` or one action's usage line changes in `docs/cli.md` (checked by editing each), and `s002_doc_01_*` check that every document states the new behavior. Every relative link resolves (a short script, not committed).

The audit found one defect. `docs/cli.md`, following 002-CMD-09, said that hard links, owner, and group are checked before the temporary file, but the code created the temporary file first and then checked all three. A manifest with a second hard link and a stale temporary file got the temporary-file message. `cmd_09_order_of_config_checks` reproduced it, failing first. Links are now checked before the temporary file is created. The owner and group of a new file are known only once it exists, so that check stays after it. 002-CMD-09, plan D-04, and `docs/cli.md` now give this order: links, temporary file, owner and group. `check_replaceable` became `check_owner`.

| Document | Statement | Evidence |
|---|---|---|
| `docs/cli.md`, `config` | Bare `config` prints help on standard error, exit 2; `--` before a path starting with `-` | `s002_cli_01_usage_errors` |
| | Order of checks 1 to 9 | `s002_cli_01_usage_errors`, `cmd_09_path_before_manifest`, `cmd_02_manifest_problems`, `cmd_03_change_in_effect_writes_nothing`, `cfg_04_config_size_boundary`, `cmd_04_non_canonical_is_refused`, `cmd_06_hard_link_and_group_change_are_refused`, and `cmd_09_order_of_config_checks` for size before form, form before links, and links before the temporary file |
| | A no-op succeeds whatever the manifest looks like, even with a temporary file | `cmd_03_change_in_effect_writes_nothing` |
| | The edit by hand applies to any TOML form | `cmd_04_non_canonical_is_refused` (inline table), `cmd_04_by_hand_names_tables_and_keys` |
| | Permission bits set before writing | `cmd_05_keeps_the_permission_bits`, `cmd_05_mode_is_kept`; the order of the calls in `files::publish_replacement` |
| | Failures before and after the rename, and running the command again | `cmd_08_failure_before_rename`, `cmd_08_failed_directory_sync`, `cmd_08_full_stdout_keeps_the_change` (Linux), `cmd_08_failing_writer_after_the_change` |
| | A temporary file that cannot be removed is named | Code only: `LeftBehind` in `files::replace_manifest`. No test can make the removal fail without a seam. |
| | Access control lists, extended attributes, and file flags are not kept; no lock | Documented limits, not tested |
| `docs/cli.md`, `init` | Excluded directories checked after the name, in order, once each; `--exclude=-x` | `s002_ini_01_invalid_paths_are_usage_errors`, `s002_ini_03_order_of_checks`, `s002_ini_01_repeated_path_is_recorded_once`, `s002_ini_01_path_starting_with_a_dash` |
| | The 64 KiB check comes before an existing `.vegapunk` | `cfg_04_init_size_boundary`, `s002_ini_03_size_before_existing_vegapunk` |
| | Suggested commands repeat every option, quoted | `s002_ini_02_suggestions_quote_every_option`, `s002_ini_02_suggestions_repeat_every_exclusion` |
| | `project` and `config` explain a `.vegapunk` without a manifest | `s002_prj_03_project_with_vegapunk_but_no_manifest`, `cmd_02_manifest_problems` |
| `docs/cli.md`, reports | `Excluded:` line, quoting, `detection.excluded`, the `config` advice | `s002_prj_01_*`, `s002_prj_02_*`, `cmd_07_success_lines_quote_paths` |
| `docs/project.md` | `project` and `detection` must be tables, in either form | `man_03_project_must_be_a_table`, `cfg_01_detection_must_be_a_table` |
| | The canonical form | `cfg_03_renders_sorted_paths_after_project`, `cfg_03_no_detection_table_when_nothing_is_excluded`, `cmd_04_canonical_check` |
| | Exclusion rules, with positions and duplicates | `cfg_02_path_rules`, `cfg_02_invalid_path_has_its_position`, `cfg_02_duplicate_is_reported_at_its_second_occurrence` |
| | Counted once, never entered, no gap below | `s002_det_01_budget_pair`, `s002_det_01_unreadable_excluded_directory_is_no_gap` |
| | Byte comparison, no effect for missing paths, files, and skipped directories | `s002_det_01_case_must_match`, `s002_det_01_prefix_of_a_sibling_is_not_excluded`, `s002_det_02_missing_path_and_file_are_no_op`, `s002_det_02_exclusions_with_no_effect` |
| | Root files are still read; a root declaration still counts | `s002_det_02_excluded_file_name_is_still_read`, `s002_det_02_root_declaration_still_counts` |
| | Only the exact name `.vegapunk` is exempt from the entry limit | `s002_det_01_only_the_exact_vegapunk_name_is_exempt` |
| `docs/security.md` | `config` replaces only the manifest, leaves the temporary path alone, keeps permission bits, refuses links and other owners, never writes more than 64 KiB | The `cmd_02`, `cmd_05`, `cmd_06`, and `cfg_04` tests above, with snapshots of the whole directory |
| | Two overlapping commands can lose a change | Documented assumption, not tested |
| `docs/architecture.md`, `docs/roadmap.md`, `AGENTS.md`, `README.md` | Modules, ADR-005, goal 003, the map, the help transcript | `s001_doc_02`, `s001_doc_03`, `s001_doc_05`, `s002_doc_01_other_documents_describe_config` |

## 3. Dogfooding

On 2026-12-04, in a scratch clone of `goal-003-project-configuration`, with the release build, on Vegapunk's own manifest:

```
before: 0e059a443c18c79fe9c2203676275a67a090a59f  .vegapunk/project.toml
$ vegapunk config set layout single
Updated .vegapunk/project.toml: layout = "single"
$ vegapunk project
Layout:    single, recorded in .vegapunk/project.toml
$ vegapunk config set layout single
No change: layout is already "single"
$ vegapunk config add exclude tests
Updated .vegapunk/project.toml: "tests" excluded
$ vegapunk config remove exclude tests
Updated .vegapunk/project.toml: "tests" no longer excluded
$ vegapunk config unset layout
Updated .vegapunk/project.toml: layout removed
after:  0e059a443c18c79fe9c2203676275a67a090a59f  .vegapunk/project.toml
```

Every command exited with 0, the manifest returned to its committed bytes, and `git status` was clean. The `project` output is shortened here to its layout line.

## 4. Acceptance criteria

| AC | Evidence | Result |
|---|---|---|
| AC-001 | `s002_ini_01_exclusion_decides_the_layout`: exact manifest bytes, the layout line, the `Excluded:` line, and no fixture component | Pass |
| AC-002 | `s002_ini_02_suggestions_quote_every_option`, with `--name 'my app'` and a path holding `'`; the suggested command then succeeds | Pass |
| AC-003 | `s002_ini_01_invalid_paths_are_usage_errors` and `cmd_02_invalid_paths_are_usage_errors` (`config add` and `remove`): every case, the non-UTF-8 path, and the 255-character path | Pass |
| AC-004 | `cmd_01_round_trip_of_every_change`: six changes, each manifest's exact bytes, each `project --json` | Pass |
| AC-005 | `cmd_03_change_in_effect_writes_nothing`: the four no-ops on a canonical manifest, one with a comment, and one with a temporary file; bytes, modification time, and inode unchanged | Pass |
| AC-006 | `cmd_04_non_canonical_is_refused`: a comment and an inline table, exact message | Pass |
| AC-007 | `cmd_02_manifest_problems`: eight cases, whole-directory snapshots | Pass |
| AC-008 | `s002_cli_01_usage_errors`, `cmd_09_path_before_manifest` | Pass |
| AC-009 | `s002_det_02_exclusions_with_no_effect` | Pass |
| AC-010 | `s002_det_01_budget_pair`, `s002_det_01_unreadable_excluded_directory_is_no_gap` | Pass |
| AC-011 | `s002_prj_01_init_json_excluded` (raw output of `init --json` and `project --json`, paths given out of order), `s002_prj_01_json_excluded_before_complete` | Pass |
| AC-012 | `cfg_04_size_boundary`, `cfg_04_init_size_boundary`, `cfg_04_config_size_boundary`: 65,536 bytes written and read back; one byte more refused with exit 2 and nothing written | Pass |
| AC-013 | `cmd_05_mode_is_kept` (under `umask 022`), `cmd_05_keeps_the_permission_bits` | Pass |
| AC-014 | `cmd_06_hard_link_and_group_change_are_refused`; its group half ran on macOS | Pass |
| AC-015 | `cmd_08_failed_directory_sync` (then the same command reports no change), `cmd_08_failing_writer_after_the_change`, and on Linux `cmd_08_full_stdout_keeps_the_change` | Pass; the Linux test passed in CI (section 8) |
| AC-016 | `cmd_08_failure_before_rename` and `cmd_08_failure_before_the_temporary_file_creates_nothing` (the temporary file cannot be created); `cmd_08_failed_write_removes_the_temporary_file` (it is created, the write fails, and it is removed), added after round 1 of the code review | Pass |
| AC-017 | `s002_prj_02_project_advice`, which then follows the advice | Pass |
| AC-018 | Sections 5 to 8 | Pass |

`cmd_02_invalid_paths_are_usage_errors` was added at close-out, after the behavior: it passed on its first run, so it is a regression test for AC-003, not a test that drove the code.

## 5. Evaluations

**Traceability.** Each of the 24 requirement IDs in `spec.md` has at least one test named after it (a short script, not committed). At the close-out commit the counts range from 1 (002-CMD-01) to 10 (002-CMD-08), counting tests that run on one platform only.

**Mutation testing.** `cargo mutants` 27.1.0, restricted with `--in-diff` to the lines spec 002 changed in `src/` (`git diff f88ddfa..d39a2f8`), with `-j 2` and the 100,001-file test skipped as for spec 001.

- **Run 1** (commit `d39a2f8`): 111 mutants, 101 caught, 6 unviable, 1 timeout, 3 missed. The timeout removes `expect_type`'s check, so a test blocks on a FIFO; the suite detects it by not finishing, as in spec 001. The 3 missed mutants were all in the decision to report a temporary file that could not be removed, which no test could reach. `after_cleanup` now takes the removal's result, and `cmd_08_cleanup_outcomes` tests it: 4 caught, 1 unviable.
- **Fixes of the code review** (section 6): 11 mutants, 8 caught, 2 unviable, 1 missed. The missed one made the guard of `with_edit`'s `LeftBehind` arm always true, which changes nothing: the guard was redundant and was removed. A re-run: 2 caught, 1 unviable.

No mutant of spec 002's code survives.

**Coverage.** `cargo llvm-cov` 0.9.3, all tests but the 100,001-file one: 96.98% of regions and 96.93% of lines overall; `manifest.rs` 99.23% of lines, `report.rs` 99.67%, `text.rs` 100%, `files.rs` 95.75%, `project.rs` 95.75%, `error.rs` 97.54%, `cli.rs` 92.83%. The uncovered lines of spec 002's code are the fallbacks of `cli::change` and `cli::missing`, which clap makes unreachable, as with spec 001's dispatch fallback. A second `lstat` of the manifest in `replace_manifest` could fail only if another process changed it; `expect_type` now returns the metadata it already read, so that line is gone.

## 6. Code review, round 1

| Field | Value |
|---|---|
| Date | 2026-12-04 |
| Reviewer | Codex CLI 0.169.1, as in section 1 |
| Target | Commit `d39a2f8`: the revised spec and tasks, and PC-001 to PC-007 |

The reviewer reran `scripts/check --offline` (307 tests), the requirement-name and link checks, and probes with the built binary: macOS access control lists, a file-size limit (`RLIMIT_FSIZE`) with and without `SIGXFSZ`, special mode bits, and a deleted current directory. It confirmed AC-001 to AC-017 independently, with the reservations below, and found AC-018 incomplete at that commit, which section 5 completes.

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Major | On macOS, an access control list that `.vegapunk` passes to new files applies to the replacement: with `deny read`, `config` reported success and the next `project` could not read the manifest; with `allow read`, a `0600` manifest gained a read grant. ADR-005's claim that a private manifest is never briefly readable by others was stronger than the mode check. | Fixed in part. `replace_manifest` opens the temporary file for reading before the rename, so Vegapunk never publishes a manifest it cannot read back: `cmd_08_unreadable_replacement_is_not_published` (macOS) failed first. An inherited grant cannot be detected without reading access control lists, which needs a platform API; ADR-005 rule 4, 002-CMD-05, `docs/cli.md`, and `docs/security.md` now say that the new file gets the access rules `.vegapunk` gives new files, as the manifest `init` created did, and limit the claim to the permission bits. |
| 2 | Major | With a file-size limit and the default `SIGXFSZ`, `config` dies by the signal mid-write and leaves a partial temporary file; the original manifest survives. | Accepted as an interrupted command. Ignoring the signal needs `unsafe` or a new dependency, which spec 002 does not justify. The outcome is the one already designed for any kill: the old manifest intact, and a temporary file that the next `config` reports. 002-CMD-08, ADR-005 rule 5, and `docs/cli.md` now state it. With the signal ignored, the write fails normally: `cmd_08_failed_write_removes_the_temporary_file` covers that path. |
| 3 | Major | When a refusal's temporary file cannot be removed, `LeftBehind` hid the refusal from `project::config`, so the edit by hand was lost; and the promise that rerunning always recovers is false while the temporary file remains. | Fixed. `with_edit` adds the edit also inside `LeftBehind`: `cmd_06_refusals_carry_the_edit` failed first (it did not compile). 002-CMD-08, ADR-005, and `docs/cli.md` now say that rerunning recovers once any temporary file the message named is removed. |
| 4 | Minor | Setuid, setgid, and sticky bits are dropped; `cmd_05_replaces_atomically` would pass an in-place write. | Documented: Vegapunk keeps the read, write, and execute bits, and the documents now say so. `cmd_05_replaces_atomically` checks that the inode changed. |
| 5 | Minor | Some failures, such as an invalid path or a failed write, do not say whether the change was made. | Fixed in wording: a failure says the change was made when it was, and one that does not say so changed nothing (002-CMD-08, `docs/cli.md`). |
| 6 | Minor | Suggestions repeat excluded directories sorted and once, not as given. | Kept, since the command is equivalent; 002-INI-02 and `docs/cli.md` now describe it. |
| 7 | Minor | The evidence for the clean-up overstated coverage: after the links check moved, the hard-link test no longer creates a temporary file, and a write failure can be caused without a seam. | Fixed. `cmd_08_failed_write_removes_the_temporary_file` makes the write fail with `ulimit -f 0`; `after_cleanup` covers a failed removal; the PC-005 status is corrected; the mutation results are in section 5. |
| 8 | Minor | The change-order property passed if `apply` always returned `None`; the no-op test did not detect an open for writing; the help test pins `config --help` and each action's usage line, not each action's whole help. | Fixed for the first two: the property checks the excluded paths, and `cmd_03_change_in_effect_opens_nothing_for_writing` runs the no-ops with `.vegapunk` and the manifest read-only. The third is accepted, as the PC-007 status says. |
| 9 | Nit | `docs/cli.md` omitted that arguments and the current directory come before `init`'s checks; `docs/project.md` said every command recomputes detection. | Fixed in both documents. |

**These fixes were written by the author and have not been re-verified by the reviewer.** `scripts/check --offline` passes with 313 tests on macOS arm64.

## 7. Code review, round 2

| Field | Value |
|---|---|
| Date | 2026-12-04 |
| Reviewer | Codex CLI 0.169.1, as before |
| Target | Commit `63d399c`: the round-1 fixes |

The reviewer reran `scripts/check --offline` (313 tests), the `cmd_` tests with no skip notices, the traceability and link checks, the dogfooding sequence, and its round-1 probes with a script of its own: access control lists, the file-size limit with `SIGXFSZ` ignored and by default, an immutable temporary file, a failed clean-up, special mode bits, output failures, and a deleted current directory.

| Round-1 item | Round 2 |
|---|---|
| 1. Inherited access control lists | Partly fixed: a deny-read list now stops `config` before the rename, with the manifest unchanged and no temporary file left; an inherited read grant still applies, as the documents now say |
| 2. Killed by `SIGXFSZ` | Accepted with a sound reason |
| 3. Edit lost when clean-up fails | Partly fixed: the refusal, the edit, and the leftover path now appear together; the retry wording still promised too much (new finding 1) |
| 4. Special mode bits | Accepted with a sound reason; the inode check catches an in-place rewrite |
| 5. Whether the change was made | Accepted: four probes match the convention |
| 6. Sorted suggestions | Accepted: the documents match the output |
| 7. Clean-up evidence | Partly fixed: AC-016 still cited only tests that stop before creating the file (new finding 2) |
| 8. Weak tests | Partly fixed: the property and the read-only no-op test now bite; the help test still checks the action usage lines only, as accepted in PC-007 |
| 9. Order and wording in the documents | Fixed |

No new defect in the production code under the no-concurrent-changes assumption. Deleting the read-back makes the access-list test fail, and removing the clean-up after a failed write makes the failed-write test fail.

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Minor | The recovery text still promised that a rerun recovers once the temporary file is removed; a refusal such as another group, or a persistent deny-read list, repeats. | Fixed: 002-CMD-08, `docs/cli.md`, ADR-005, and plan D-04 now say that a rerun makes at most the one change asked for, reports a change made after the rename as in effect, and repeats a refusal until its cause is removed. |
| 2 | Minor | AC-016's evidence cited only tests that fail before the temporary file exists, and section 5's test counts were stale. | Fixed in section 4 (AC-016) and section 5 (the counts at close-out). |

**These fixes were written by the author and have not been re-verified by the reviewer.** Plan D-12 of spec 001 allows two rounds; round 2 found no blocker or major issue, so there is no round 3.

## 8. CI and acceptance

**CI.** Run [47507297766](https://github.com/VegapunkOS/vegapunk/actions/runs/47507297766) on commit `c5063a9`, the head of pull request #3, passed on `ubuntu-latest` and `macos-latest`, including the smoke step. On Linux, `cmd_08_full_stdout_keeps_the_change` ran for the first time and passed (319 tests on Linux). With that, AC-015 and AC-018 pass, and every acceptance criterion of spec 002 has its evidence.

**ADR-005.** The maintainer accepted ADR-005, and with it the amendment of ADR-004 rule 6, on 2026-12-05 by authorizing the merge of pull request #3.

The changes that record this section, the merge of `main`, and the README update run in the CI of pull request #3 before it is merged.
