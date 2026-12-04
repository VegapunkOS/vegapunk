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
