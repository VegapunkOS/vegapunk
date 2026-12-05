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
