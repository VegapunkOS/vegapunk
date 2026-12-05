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
