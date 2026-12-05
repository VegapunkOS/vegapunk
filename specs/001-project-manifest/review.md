# Spec 001 — Review

This file records the reviews of Spec 001 and, at close-out, the evidence for each acceptance criterion.

## 1. Review of the spec and plan before implementation

| Field | Value |
|---|---|
| Date | 2026-12-04 |
| Reviewer | Codex CLI 0.169.1 (`codex exec`, workspace-write sandbox, no network), a different model family from the author |
| Target | `spec.md`, `plan.md`, and ADR-004 as approved by the maintainer on 2026-12-04, in a private clone |
| Rounds | One, decided in plan D-12 |

The reviewer ran `scripts/check --offline` on the existing code (exit 0) and small probes of `toml`, `serde_json`, clap, Cargo, and clippy from the local crate cache. The author then changed the spec and plan. **These changes were written by the author and have not been re-verified by the reviewer.** The code-review rounds at close-out cover them.

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Blocker | Path checks do not hold against another process that changes the directory between check and use; the rename and the clean-up could replace or remove a file someone else put there. | Accepted as a threat-model question. The spec now states that concurrent changes to the project directory are outside the threat model (section 2) and adds 001-FS-04: Vegapunk never removes or replaces a file it did not create, and never removes recursively. Clean-up uses `remove_dir`, which removes only an empty directory. File types are checked again on the opened handle. Anchored operations were rejected for now (plan, risks). |
| 2 | Blocker | The entry budget did not bound the work of listing and sorting a huge directory, and stopping partway would depend on listing order. | Fixed. Every listed entry counts, skipped ones included. A directory that would pass the budget, or that fails partway, contributes nothing, and the walk stops at the budget (001-DET-05, plan D-05). Failing to list the project directory is a runtime error. |
| 3 | Blocker | `NoProjects` was both conclusive (exit 0) and undecided (exit 2). | Fixed. "Nothing to decide" is its own outcome in 001-DET-04 and 001-INI-03, and AC-001 covers a directory with only technology markers. |
| 4 | Major | A declaration alone could assert `monorepo`; `members = [42]` passed; duplicate JSON keys; Cargo's implicit members; Maven and Gradle wording; AC-003 was vague. | Fixed. `monorepo` now needs a declaration and project markers in at least two directories (001-DET-04, plan D-07). Declaration rules require string members, and a duplicate `workspaces` key counts by its last value, as in npm (plan D-06). The known gaps are stated exactly. AC-003 has an exact fixture and a negative case. |
| 5 | Major | A FIFO at the manifest path would block the read. | Fixed. Only regular files are opened, checked before opening and again on the handle (001-FS-01, 001-FS-03, plan D-02). AC-007 covers it. |
| 6 | Major | "All or nothing" hid three cases: detected failures, interruption, and crash durability, plus partial standard output. | Fixed. 001-INI-05 and 001-INI-06 state each case; plan D-04 syncs `.vegapunk` and the project directory and has an outcome table. AC-017 covers a failing write and flush. |
| 7 | Major | Case-insensitive lookups, normalization, and non-UTF-8 names could make output differ between platforms. | Fixed. Names are compared and sorted as raw bytes, markers match exactly, and files are opened by the name the listing returned (001-DET-06, 001-FS-02, plan D-05). The case-insensitive behavior is an edge case in the spec. |
| 8 | Major | The exit code depended on which check ran first, and a name's source was not classified. | Fixed. 001-INI-08 fixes the order; plan D-03 classifies names by source. AC-016 covers it. |
| 9 | Major | The claim that an escaped argument can never parse was false (backslashes are valid in `--name`); help and version surface undefined; suggested commands could lose `--json` or misread a name starting with `-`. | Fixed. The original parse decides the outcome; the escaped re-parse only supplies text, with a fallback message (001-CLI-05, plan D-08). There is no `help` command, and `--version` is top-level only (001-CLI-01). Suggestions repeat `--json` and quote `--name='...'`. |
| 10 | Major | TOML errors lose their position after converting a generic table, and `Display` reproduces the source line. | Fixed. The typed parse runs on the original text; diagnostics use the message and span, never `Display`, and quoted values are escaped and cut to 100 characters (001-PRJ-05, plan D-02). |
| 11 | Major | AC-008 to AC-011 allowed inconsistent fixtures or assertions. | Fixed. Each criterion now names its fixture and expected result; AC-011 exercises the real walk on disk. |
| 12 | Minor | The lint list missed `Path` methods; existing tests need `disallowed_methods`; the marker-table test was a substring check; the README transcript was missing; accepted ADR-003 sat under "not accepted". | Fixed in plan D-10, D-06, D-13, and in `docs/architecture.md` §2. |

Reviewer's questions for the maintainer:

- Whether the filesystem boundary covers concurrent changes by other processes. The author answered it as described in finding 1, as a reversible assumption, and reported it to the maintainer.
- Whether Spec 001 may proceed before Spec 000 closes. The maintainer asked to start Phase 01 on 2026-12-04; Spec 000 still waits on ADR-001 and ADR-002 (its AC-011).

## 2. Documentation audit (AC-014)

Date: 2026-12-04. Performed by the author, not an independent reviewer. Each statement about behavior in the changed documents was traced to a test, to the code, or to a command run by hand.

| Document | Change | Evidence for its behavioral statements |
|---|---|---|
| `docs/project.md` (new) | Manifest format, schema 0, compatibility policy; detection: markers, declarations, layout table, limits, names, known gaps | `src/manifest.rs` tests (`man_*`, `prj_05_*`); `det_02_marker_table_matches_docs` compares the marker tables with the code; `src/detect.rs` and `src/files.rs` tests (`det_*`) |
| `docs/cli.md` | Both commands, check order, undecided-layout message, all-or-nothing creation, reports, JSON keys, escaping, exit codes | `tests/project.rs` (`ini_*`, `prj_*`, `fs_*`, `s001_cli_*`), `tests/cli.rs` (`s001_cli_*`), `src/report.rs` tests (`prj_02_*`, `prj_03_*`, `ini_03_*`), `src/project.rs` tests (`ini_06_*`, `ini_08_*`) |
| `docs/security.md` | Boundary crossed, its controls, the concurrency assumption, four runtime dependencies | `src/files.rs` tests (`fs_01_*`, `fs_03_*`, `fs_04_*`, `det_01_*`, `det_05_*`); `clippy.toml`; review of `src/files.rs` |
| `docs/architecture.md` | Modules as implemented; ADR-004 listed; settled decisions removed from the open list | `src/lib.rs` module list; ADR index |
| `docs/roadmap.md` | Goal 002 scope and status; release pipeline before v0.1; ADR-003 accepted | Spec 001 section 2; maintainer decisions of 2026-12-04 |
| `docs/adr/README.md` | ADR-004 in the index | The ADR file |
| `AGENTS.md` | New modules, `tests/project.rs`, and `docs/project.md` in the map; file-access rule | The tree |
| `README.md` | Status, help transcript, usage example | Transcript regenerated from the release binary; the example matches `prj_01_reports_and_changes_nothing` |

Gaps found and closed during the audit:

- "A directory name that is not valid UTF-8 is a usage error" had no test. Added `ini_02_name_that_is_not_utf8_is_invalid`, which fails when the classification is mutated. **Corrected after the code review (finding 8):** that test passes the name through `--name`, not as a directory name. `ini_02_non_utf8_directory_name_needs_name` now covers the directory, on Linux only, because macOS does not allow such names.
- "With standard output closed, `init` still creates the manifest" had no test. Checked by hand: `vegapunk init >&-` in an empty directory exited 0 and wrote the manifest. It is a documented known limitation, not a guarantee.

Every relative link and heading anchor in the tracked Markdown files resolves (checked with a short script, not committed).

## 3. Dogfooding (AC-012)

On 2026-12-04, `cargo run --locked -q -- init` at the repository root exited 0 and created `.vegapunk/project.toml`. The report showed layout `single`, detected from `Cargo.toml`, and one component, `.`, with Rust. `cargo run --locked -q -- project --json` then printed, with exit code 0:

```json
{
  "version": 0,
  "project": {
    "name": "vegapunk",
    "manifest": ".vegapunk/project.toml",
    "schema": 0
  },
  "layout": {
    "value": "single",
    "source": "detection",
    "evidence": [
      "Cargo.toml"
    ],
    "undecided": null
  },
  "components": [
    {
      "path": ".",
      "technologies": [
        {
          "name": "Rust",
          "evidence": [
            "Cargo.toml"
          ]
        }
      ]
    }
  ],
  "detection": {
    "complete": true,
    "gaps": []
  }
}
```

## 4. Decisions made during implementation

The author executed the tasks in one session and recorded each deviation from `tasks.md` or `plan.md` as it was made. Each is listed with what it costs if it is wrong.

| Task | Decision | Cost if wrong |
|---|---|---|
| Before 1 | `escape` lives in `src/text.rs`, shared by the domain and interface modules, instead of `report::escape`: the manifest diagnostics (task 1) need it before the report exists (task 5). | One function moves. |
| 1 | `render` writes the keys in code and only the name through `toml::Value::String`'s `Display`, instead of `toml::to_string` of a struct, whose `Result` cannot fail here but would need an unwrap or a silent fallback. Escaping is still the `toml` crate's. | One function. |
| 3 | `tests/supply_chain.rs` gets no `disallowed_methods` allowance: it calls no `std::fs` function. | One line when it starts using files. |
| 3 | A root `Cargo.toml` or `package.json` that cannot be opened or read is gap kind `unreadable`. After the code review, its text is `could not read`, for files and directories alike. | A new gap kind in a 0.x JSON format. |
| 4 | No test injects a failure between `create_dir` and the rename: the standard library offers no seam without a test-only hook. **Wrong:** the code review (finding 6) showed that `umask 0777` is such a seam, and that the untested path claimed files were left behind that were never created. Fixed and tested by `ini_06_failure_after_creating_the_directory_leaves_nothing`. | It did cost a wrong diagnostic. |
| 5 | The plan's sample report listed components unsorted; the sorting rule in the same section wins, and the sample was corrected. | None. |
| 5 | "(+N more)" applies to any technology with several evidence files, not only pattern markers. **Reverted after the code review (finding 8):** it hid names such as `Containerfile` beside `Dockerfile`. Only pattern markers are shortened now, as plan D-06 says. | One condition. |
| 5 | Report wording settled here: `single, recorded in .vegapunk/project.toml`, `Components: none detected`, the four gap lines, and `Found so far:` in the incomplete-layout message. | Wording changes before v0.1. |
| 5 | Tests read JSON through `Value::pointer`: clippy's indexing lint applies to tests, and relaxing it would weaken a gate. | None. |
| 6 | Spec 000's `cli_04_usage_error_has_the_documented_layout` now expects `Usage: vegapunk [COMMAND]`, the usage line clap prints once commands exist. | A documented usage line changes. |
| 7 | `Created::keep` consumes the creation handle explicitly on success. AC-016 is covered by unit tests of the check order in `src/project.rs`. | The order is tested below the command line only. |
| 8 | The fallback message of `escaped_diagnostic` (the escaped parse reports a different kind of error) has no test: no argument was found that makes the two parses differ. It stays as a guard. | An untested branch. |
| 8 | `cli_06_tabs_in_arguments_are_kept_in_errors` was replaced by `s001_cli_05_tabs_are_escaped`: 001-CLI-05 removes the tab exception, and the new test still verifies 000-CLI-06's escaping. | None. |
| 9 | The README gains a short `init` example beyond the help transcript. | One README section. |

## 5. Acceptance criteria

Status before the code review, as recorded at commit `4662219`. Section 7 records what the review refuted and how each was fixed; section 8 has the status after the fixes. "Pass" means the named tests passed in `scripts/check` (exit code 0, 178 tests) on macOS arm64; Linux-only tests run only in CI, which has not run for this branch.

| AC | Status | Evidence |
|---|---|---|
| AC-001 | Pass | `ini_01_empty_directory` |
| AC-002 | Pass | `ini_03_single_rust_project` |
| AC-003 | Pass | `ini_03_pnpm_monorepo` (both runs) |
| AC-004 | Pass | `ini_03_ambiguous_then_answered` |
| AC-005 | Pass | `ini_04_second_init_changes_nothing` |
| AC-006 | Pass | `prj_01_project_matches_init_report`, `prj_01_reports_and_changes_nothing`, `prj_03_json_is_one_object` |
| AC-007 | Pass | `prj_04_no_manifest_suggests_init`, `prj_05_invalid_manifests`, `prj_05_wrong_file_types_are_refused_without_waiting` |
| AC-008 | Pass | `man_06_det_06_creation_order`; property test `det_06_creation_order_does_not_change_the_listing` |
| AC-009 | Pass | `fs_01_det_01_hostile_trees`, whose unreadable-directory part ran (not as root); `fs_02_non_utf8_names_are_shown_lossily_in_byte_order` is Linux-only and has not run yet |
| AC-010 | Pass | `det_05_entry_limit` (100,001 files) |
| AC-011 | Pass | `man_01_arbitrary_bytes_never_panic`, `fs_03_arbitrary_manifest_bytes`, `det_06_creation_order_does_not_change_the_listing`, `det_06_order_of_the_listing_does_not_matter` |
| AC-012 | Pass | Section 3 |
| AC-013 | Partial | `scripts/check` and `scripts/check --offline` exit 0 locally. CI waits until the maintainer authorizes pushing the branch. |
| AC-014 | Pass | Section 2 |
| AC-015 | Pass | `s001_cli_05_newline_cannot_forge_a_line`, `s001_cli_05_newline_in_layout_is_escaped`; both commands also run by hand on the release binary, exit code 2, `\n` shown escaped |
| AC-016 | Pass | `ini_08_name_is_checked_before_existing_dir`, `ini_08_existing_dir_is_checked_before_layout` |
| AC-017 | Pass | `ini_06_failed_report_write_removes_everything`, `ini_06_failed_flush_removes_everything`; `ini_06_full_stdout_leaves_nothing_behind` is Linux-only and has not run yet |
| AC-018 | Open | Evaluations, the code review, and the maintainer's decision on ADR-004 follow. |

## 6. Evaluations

### Mutation testing

`cargo mutants` 27.1.0 on `src/manifest.rs`, `detect.rs`, `files.rs`, `report.rs`, `project.rs`, `cli.rs`, `text.rs`, and `error.rs`, with `-j 4`. Mutation runs skip `det_05_entry_limit`, the 100,001-file test, to keep each run short; the budget logic it exercises is also covered by small-limit unit tests in `src/files.rs`.

- **Round 1** (commit `4662219`): 232 mutants, 192 caught, 3 timeouts, 23 unviable, 14 missed. The timeouts are mutants that remove a file-type check, so a test blocks on a FIFO; the suite detects them by not finishing.
- **Response:** 9 tests added: limits match the documentation (two), errors other than "not found" in `expect_type` and `ensure_absent`, clean-up that names a file it could not remove and tolerates entries already gone, `RelPath` comparison, grouping of thousands, and escaping in `Error::Usage` as a second line of defense. `has_control` was removed: escaping arguments without control characters leaves them unchanged, so the re-parse is the same parse.
- **Re-run of the 14:** 13 of them still existed; `has_control`'s went with the function. The author's filters matched 16 mutants, those 13 and 3 others: 12 caught, 4 missed. Round 2 of the code review re-ran the 13 and one more guard mutant: 10 caught, 4 missed.
- **The 4 survivors.** The author first called all four unobservable. Round 2 of the code review refuted two: a test can use `/dev/null` as a device, and `umask 0444` makes the directory sync fail. Both now have tests (`fs_01_devices_are_named`, `ini_06_failed_sync_leaves_nothing`), and a re-run caught both mutants. Two remain:

| Mutant | Why it survives |
|---|---|
| `escaped_diagnostic`: the guard `again.kind() == error.kind()` replaced with `true` | No argument was found that makes the escaped parse report a different kind of error: escaping adds a backslash, which no command, option, or possible value contains. The guard protects against a future clap change. Round 2 agreed. |
| `Created::keep` replaced with `()` | Equivalent: `keep` does nothing by design; it consumes the creation handle. Round 2 agreed. |

### Coverage

`cargo llvm-cov` 0.9.3, after the code-review fixes: 96.2% of lines and 96.6% of regions. Per file, lines: `text.rs` and `main.rs` 100%, `error.rs` 99.5%, `report.rs` 99.4%, `manifest.rs` 98.0%, `detect.rs` 94.9%, `files.rs` 94.5%, `project.rs` 94.0%, `cli.rs` 93.2%. The uncovered lines are failure branches without a reachable trigger (devices and sockets at the manifest path, an error partway through listing a directory, a clean-up failure after a failed write), the fallback of `escaped_diagnostic`, the unreachable dispatch arm, `const fn` marker constructors evaluated at compile time, and lines in tests that run only as root.

The first coverage run crashed `llvm-profdata`: `ini_06_failure_after_creating_the_directory_leaves_nothing` runs the binary with `umask 0777`, so its coverage profile was written without permissions. Under coverage, that test now sends the child's profile to `/dev/null`.

## 7. Code review, round 1

| Field | Value |
|---|---|
| Date | 2026-12-04 |
| Reviewer | Codex CLI 0.169.1 (`codex exec`, no network), the same model family that reviewed the spec, different from the author's |
| Target | Commit `4662219`, the change `43a16ce..4662219` |
| Rounds | Up to two (plan D-12). Round 1 found a blocker and majors, so round 2 verifies the fixes. |

The reviewer ran `scripts/check --offline` (exit 0, 178 tests), replayed the CI smoke step, and probed the binary and the lints in scratch copies. **The fixes below were written by the author and are not re-verified until round 2.**

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Blocker | The CI smoke step expects `Usage: vegapunk`; the binary prints `Usage: vegapunk [COMMAND]`. CI would fail. | Fixed. The step expects the new line and also runs `init` and `project` in a fresh directory with an empty environment. Replayed locally: the old check fails, the new step passes. |
| 2 | Major | `layout = { single = {} }` and `{ single = [] }` were accepted as `single`, because serde reads a one-key table as an enum variant. | Fixed. `layout` is read as any value and must be exactly the string `"single"` or `"monorepo"`. `man_03_layout_must_be_a_string`. |
| 3 | Major | The `.vegapunk` that `init` creates took one entry of the budget, so at the limit `project` could report something other than what `init` printed. | Fixed. The project's own `.vegapunk` is not counted (001-DET-05 amended). `det_05_own_directory_does_not_count`; `prj_01_project_matches_init_report` now also compares the JSON reports. |
| 4 | Major | The lint exemption of `src/files.rs` also lifted the process and network bans there; `chown` and `set_current_dir` were not banned. | Fixed. `s001_cli_04_files_module_starts_no_process_and_uses_no_network` fails if the module's code names a process or network API (checked with a scratch `Command`). `clippy.toml` bans `chown`, `fchown`, `lchown`, `chroot`, and `set_current_dir`. `AGENTS.md` and `architecture.md` no longer overstate the lint. |
| 5 | Minor | The walk reads one entry more than the limit, a directory that fails partway used up no budget, and size checks read one byte more than documented. | Fixed. A failing directory's listed entries now count. The documents state the extra entry and byte. |
| 6 | Minor | A failure after creating `.vegapunk`, for example under `umask 0777`, reported files as left behind that were never created; the rollback path had no effective test. | Fixed. `Created` records the one file it created. `ini_06_failure_after_creating_the_directory_leaves_nothing`. Section 4, task 4, corrected. |
| 7 | Minor | A backtick in an unknown key defeated the 100-character cap, and the cap allowed 101 characters with the ellipsis. | Fixed, with a related case found while fixing it: a long string where the `[project]` table belongs was quoted in full. Unknown-key messages are split exactly, every quoted part is cut to at most 100 characters, and a whole message to at most 300. The message no longer names an internal Rust type. Three `prj_05_*` tests. |
| 8 | Minor | "(+N more)" hid exact-name markers; an unreadable file was reported as "could not list"; the two lossy-path tests could not tell order apart; the non-UTF-8 evidence in section 2 used `--name`, not a directory. | Fixed. Only pattern markers are shortened; the text is `could not read`; both tests now give the two paths different technologies; a Linux-only test covers a non-UTF-8 directory name; section 2 corrected. |

The reviewer refuted AC-006 (finding 3), AC-013 (finding 1), and AC-014 (findings 4, 5, 7, 8) at `4662219`, confirmed AC-001 to AC-005, AC-007 to AC-012, and AC-015 to AC-017, and left AC-018 open.

## 8. Code review, round 2

| Field | Value |
|---|---|
| Date | 2026-12-04 |
| Reviewer | Codex CLI 0.169.1, as in round 1 |
| Target | Commit `9558f7b`, the fixes `4662219..9558f7b` |

The reviewer reran `scripts/check --offline` (exit 0, 195 tests), reproduced the coverage figures and the round-1 mutation results exactly, and repeated its round-1 probes against the new binary.

| Round-1 finding | Round 2 |
|---|---|
| 1. CI smoke step | Fixed |
| 2. `layout` accepted tables | Fixed |
| 3. `.vegapunk` used budget | Fixed: identical reports at 99,998 files, and the gap returns with one file more |
| 4. Lint exemption lifted process and network bans | Partly fixed: the guard test stopped at the first `#[cfg(test)]`, so an earlier test-only item could hide code from it |
| 5. Walk limits | Partly fixed: an entry whose type could not be read was not counted, so the budget a failing directory used depended on the entry's position |
| 6. False clean-up message | Fixed |
| 7. Quote cap | Partly fixed: one string value holding a backtick or an escaped quote was split into pieces, each under the cap but together over it |
| 8. Report wording and tests | Fixed |

New findings, all minor, and a nit:

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Minor | Finding 5's remainder, above. | Fixed. The listing goes on after such an entry and counts every entry; the directory then fails, unless it passes the budget first, which ends the walk there with an entry-limit gap as for any directory. Counting moved into `collect`, so a test can inject errors: `det_06_an_entry_whose_type_fails_counts_wherever_it_comes`. |
| 2 | Minor | Finding 7's remainder, above. | Fixed. Messages that quote a string value, as well as unknown fields, are split from both ends, so a value is cut as a whole: `prj_05_one_quoted_value_is_cut_as_a_whole`. |
| 3 | Minor | Finding 4's remainder, above. | Fixed. The guard scans everything before `#[cfg(test)] mod tests {` and checks that this marker appears once; the reviewer's bypass, a test-only constant above production code, now fails the test. |
| 4 | Minor | The new JSON comparison in `prj_01_project_matches_init_report` no longer checked that `project --json` changes nothing. | Fixed: snapshots before and after. |
| 5 | Nit | The plan still said `could not list: secret`; the mutation re-run count in section 6 was imprecise. | Fixed. Section 6 also records the two survivors the reviewer showed to be testable, now tested; the two `umask` tests check up front whether permissions apply, so a wrong success can no longer pass as "running as root". |

**These fixes were written by the author after the last review round and have not been re-verified by an independent reviewer.** Plan D-12 allowed two rounds; a third needs the maintainer's decision.

### Status of the acceptance criteria after the fixes

All of `scripts/check` and `scripts/check --offline` pass locally on macOS arm64 at the commit that records this section (199 tests), and coverage after these fixes is 96.5% of lines and 96.9% of regions. Linux-only tests (`fs_02_non_utf8_names_are_shown_lossily_in_byte_order`, `ini_02_non_utf8_directory_name_needs_name`, `ini_06_full_stdout_leaves_nothing_behind`) have not run anywhere yet; they run in CI.

| AC | Status |
|---|---|
| AC-001 to AC-005 | Pass; confirmed by both review rounds |
| AC-006 | Pass after the fix to round-1 finding 3; confirmed by round 2 at the boundary |
| AC-007 to AC-012 | Pass; confirmed by round 1 |
| AC-013 | Partial: local gates pass, and the CI smoke step was replayed locally by the author and the reviewer. CI itself has not run; it needs the maintainer's authorization to push. |
| AC-014 | Pass after the round-1 and round-2 fixes, which were not re-verified independently |
| AC-015 to AC-017 | Pass; confirmed by round 1 |
| AC-018 | Open: CI. The maintainer accepted ADR-004 on 2026-12-04. |

## 9. Code review, round 3, and CI

The maintainer approved a third verification round, beyond the two of plan D-12.

| Field | Value |
|---|---|
| Date | 2026-12-04 |
| Reviewer | Codex CLI 0.169.1, as before |
| Target | Commit `420c4a9`: the round-2 fixes (`9558f7b..ada636b`) and the acceptance of ADR-004 |

The reviewer reran `scripts/check --offline` (199 tests) and coverage (96.47% of lines, 96.85% of regions), and repeated its round-2 probes.

| Round-2 item | Round 3 |
|---|---|
| Process and network guard | Partly fixed: code placed after the test module escaped the scan |
| Budget when `file_type()` fails | Fixed: the same result with the bad entry in each position |
| 100-character cap | Fixed: exactly 100 characters, ellipsis included, for both cases |
| Read-only check in the JSON comparison | Fixed |
| Plan wording and mutation counts | Fixed |
| Device and directory-sync mutants | Fixed: both caught |

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Minor | Production code after the test module of `src/files.rs` escapes the guard's scan. | Clippy's items-after-test-module lint already rejects any item there (checked: a scratch item after the module fails `cargo clippy` with `-D warnings`). The guard test now also fails if the module silences that lint or `clippy::style`; checked with the reviewer's probe plus such an allowance. Not re-verified independently. |
| 2 | Nit | Section 8 said a type error fails the directory without saying that the budget check comes first. | Fixed in section 8. |

**CI.** Run 47438795390 on commit `420c4a9` passed on `ubuntu-latest` and `macos-latest`, including the smoke step. The Linux-only tests ran for the first time and passed: `fs_02_non_utf8_names_are_shown_lossily_in_byte_order`, `ini_02_non_utf8_directory_name_needs_name`, and `ini_06_full_stdout_leaves_nothing_behind`. With that, AC-013 passes, and every acceptance criterion of spec 001 has its evidence. The fixes recorded in this section run in the CI of the commit that records them.

## 10. Traceability audit after the reviews

Requested by the maintainer on 2026-12-04: everything tested, and every gap named. Every requirement of this spec now has a test whose name starts with its ID. Before this audit, eight had none: their behavior was covered by other tests or by review, but not under their own name.

| Requirement | Test added | What it checks | Shown to fail when |
|---|---|---|---|
| 001-CLI-02 | `s001_cli_02_exit_codes_follow_the_contract` | Four usage errors exit 2, four runtime errors exit 3, success exits 0 | `LayoutUndecided` maps to the runtime code |
| 001-DET-07 | `det_07_detection_runs_nothing_and_writes_nothing` | Executable `setup.py`, `build.gradle`, and `CMakeLists.txt` that would leave a trace, an npm `preinstall` script, and a `Makefile` are never run, and nothing but `.vegapunk` changes | The trace script leaves its file when run by hand; Vegapunk has no code that runs programs |
| 001-MAN-05 | `man_05_detected_facts_are_never_written` | After `init` in a monorepo and in a single project, the manifest holds no layout, technology, or marker | `init` writes a layout it did not receive |
| 001-DOC-01 | `s001_doc_01_project_doc_states_the_limits_and_skipped_directories` | `docs/project.md` states the code's limits and every skipped directory | A limit or a directory name is changed in the document |
| 001-DOC-02 | `s001_doc_02_readme_and_cli_doc_show_the_real_help` | The README and `docs/cli.md` show the binary's real help for the program and both commands | One line of either document's help changes |
| 001-DOC-03 | `s001_doc_03_architecture_and_security_describe_the_current_code` | `docs/architecture.md` lists every file in `src/`; `docs/security.md` and the roadmap record the crossed boundary and goal 002 | A module is renamed in the document |
| 001-DOC-04 | `s001_doc_04_adr_index_matches_each_adr` | Every ADR is in the index, with its own status | The index says `Proposed` for an accepted ADR |
| 001-DOC-05 | `s001_doc_05_agents_map_lists_every_source_and_test_file` | `AGENTS.md` lists every file in `src/` and `tests/` | Found a real gap on its first run: `src/lib.rs` was missing, and now `tests/docs.rs`; both added |

The documentation tests are in the new `tests/docs.rs`, which also gives each of Spec 000's fourteen documentation and engineering requirements a structural test (recorded in Spec 000's review, section 11). After this audit, every requirement of both specs has a test named after it: 26 in Spec 000 and 40 in Spec 001. `scripts/check` passes with 222 tests on macOS arm64. The traceability check itself is a short script, not committed: for each requirement ID in `spec.md`, it looks for a test named after it.

## 11. Defect found after the reviews

Found on 2026-12-04 by Codex's review of the spec for goal 003 (spec 002), which read this parser to plan the `[detection]` table. Neither earlier round had reported it.

| Field | Value |
|---|---|
| Requirement | 001-MAN-03: `project` is a table with `name` and an optional `layout` |
| Defect | serde reads an array as a struct's fields in order, so `project = ["acme", "monorepo"]` was accepted as the name `acme` and the layout `monorepo`. Confirmed with the binary: `vegapunk project` exited 0. |
| Fix | `parse` checks that `project` is a table, with the position of its value, before the typed parse. A string or a number for `project` now gets the same message instead of serde's. |
| Test | `man_03_project_must_be_a_table`: two arrays, a string, and a number are refused at line 2, column 11; an inline table is still accepted. Shown to fail before the fix. |
| Other change | `prj_05_one_quoted_value_is_cut_as_a_whole` used `project = "…"` to reach serde's string message, which no manifest reaches now. It gives `sanitize` the message in the form serde writes it. The message form stays handled: spec 002's `exclude` key will reach it again. `prj_05_whole_message_is_bounded` uses a long `layout` value in place of a long `project` string. |

`scripts/check --offline` passes with 223 tests on macOS arm64. With the fixed build, `project = ["acme", "monorepo"]` gives `error: invalid manifest .vegapunk/project.toml:2:11: \`project\` must be a table` and exit code 3.
