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
