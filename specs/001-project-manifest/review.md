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

- "A directory name that is not valid UTF-8 is a usage error" had no test. Added `ini_02_name_that_is_not_utf8_is_invalid`, which fails when the classification is mutated.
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
| 3 | A root `Cargo.toml` or `package.json` that cannot be opened or read is gap kind `unreadable`. | A new gap kind in a 0.x JSON format. |
| 4 | No test injects a failure between `create_dir` and the rename: the standard library offers no seam without a test-only hook. Clean-up is tested through `Created::undo` and, in task 7, through a failing report writer. | A defect in `create_manifest`'s internal error path would show only in review. |
| 5 | The plan's sample report listed components unsorted; the sorting rule in the same section wins, and the sample was corrected. | None. |
| 5 | "(+N more)" applies to any technology with several evidence files, not only pattern markers. JSON still lists them all. | One condition. |
| 5 | Report wording settled here: `single, recorded in .vegapunk/project.toml`, `Components: none detected`, the four gap lines, and `Found so far:` in the incomplete-layout message. | Wording changes before v0.1. |
| 5 | Tests read JSON through `Value::pointer`: clippy's indexing lint applies to tests, and relaxing it would weaken a gate. | None. |
| 6 | Spec 000's `cli_04_usage_error_has_the_documented_layout` now expects `Usage: vegapunk [COMMAND]`, the usage line clap prints once commands exist. | A documented usage line changes. |
| 7 | `Created::keep` consumes the creation handle explicitly on success. AC-016 is covered by unit tests of the check order in `src/project.rs`. | The order is tested below the command line only. |
| 8 | The fallback message of `escaped_diagnostic` (the escaped parse reports a different kind of error) has no test: no argument was found that makes the two parses differ. It stays as a guard. | An untested branch. |
| 8 | `cli_06_tabs_in_arguments_are_kept_in_errors` was replaced by `s001_cli_05_tabs_are_escaped`: 001-CLI-05 removes the tab exception, and the new test still verifies 000-CLI-06's escaping. | None. |
| 9 | The README gains a short `init` example beyond the help transcript. | One README section. |

## 5. Acceptance criteria

Status as of commit `0c86c5b`, before the code review. "Pass" means the named tests passed in `scripts/check` (exit code 0, 178 tests) on macOS arm64; Linux-only tests run only in CI, which has not run for this branch.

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
