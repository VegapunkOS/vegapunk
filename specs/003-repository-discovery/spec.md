# Spec 003 — Repository Discovery

| Field | Value |
|---|---|
| Status | Implemented under the maintainer's delegation (2026-12-05); in review. Revised after the Codex reviews ([review.md](review.md), sections 1, 5, and 6) |
| Phase | 01 — Project Inception |
| Goal | Goal 004 — Repository Discovery |
| Target release | Part of v0.1 (Project Foundation; see the [roadmap](../../docs/roadmap.md#3-releases)) |
| Depends on | [Spec 001](../001-project-manifest/spec.md), [Spec 002](../002-project-configuration/spec.md); [ADR-004](../../docs/adr/004-project-manifest.md) |
| Decisions | [ADR-006](../../docs/adr/006-discovery-reads-names.md) (proposed, introduced by this spec). The reports' JSON format version stays 0, as in Spec 002. |
| Plan | [plan.md](plan.md) |
| Tasks | [tasks.md](tasks.md) |

## 1. Goal

Show what an existing repository already has around its code: its version control, CI, test configuration, code-quality tooling, instructions for coding agents, and project documents. Report each as an observation with the files that prove it, never as a guess, so that people, agents, and the next increments start from what the repository actually contains.

## 2. Context

- **Scope set under delegation.** On 2026-12-05 the maintainer asked Claude to continue with goal 004. The roadmap assigns this increment "the deeper discovery: CI, tests, conventions, and architecture" (Phase 01, scope of goal 002), and the research behind Phase 01 lists "identify repositories, branches, and configuration" (INC-06) and "identify observable configuration" for an existing project. Claude chose the facts that file names can prove and that the next goals consume:
  - goal 005, the adaptive interview, should not ask what the repository already answers;
  - goal 006, the project doctor, diagnoses from these facts, for example a project without CI or without a license;
  - goal 007, capability profiles, decides which requirements apply partly from them.
- **The security gate for this goal** ([docs/security.md](../../docs/security.md), section 5; research R07, sections 7 and 10): discovery reads files and runs nothing, Git included, and records no secrets. Running `git` would apply the repository's own configuration, which can run programs, and Git's configuration can hold credentials in remote URLs. So Vegapunk learns about Git from file names and from one small file, `.git/HEAD`, whose content it shows only when it is a valid branch name. ADR-006 makes these rules binding on later specs.
- **Names, not contents.** Spec 001 detects technologies from file names. This spec keeps that rule: a fact is proven by a file or directory with a given name in a given place. Vegapunk does not read the files it reports. Instructions for agents, in particular, are untrusted text aimed at agents; Vegapunk reports that they exist and never reads them.
- **Hidden directories.** Detection skips hidden directories (001-DET-01), but CI and some agent tools keep their files in them, such as `.github/workflows`. This spec lists a few hidden directories at fixed paths, looking only for the names its tables give there, without walking them. They have their own entry limit, so the walk's budget, and with it every result of Specs 001 and 002, stays the same.

## 3. Scope

### In scope

- A repository section in the text and JSON reports of `vegapunk init` and `vegapunk project`, with six categories of findings.
- The marker tables for those categories, with where each marker may appear, in `docs/project.md`.
- Listing seven hidden directories at fixed paths, and reading `.git/HEAD` to tell the current branch.
- Discovery gaps, which make detection incomplete without changing the layout rule.
- Escaping Unicode bidirectional formatting characters in text output, for every name shown.
- ADR-006, which records what discovery may read and run.

### Out of scope

| Excluded | Where it belongs |
|---|---|
| Running `git` or any other program | Never for discovery (ADR-006); running tools waits for the execution trust policy of goal 008 |
| Reading Git configuration, remote URLs, history, tags, or any file in `.git` other than `HEAD` | Never under ADR-006: remote URLs can carry credentials |
| Tools configured inside other files, such as `[tool.pytest]` in `pyproject.toml` or `jest` in `package.json` | A later increment that parses those files; documented as a known gap |
| Test files and test commands, such as `*_test.go` or `cargo test` | Goal 008 (Engineering Checks), which runs tests |
| Frameworks and databases, such as React or PostgreSQL | Goal 007 (Capability Profiles), or a later detection increment |
| Judging what is found or missing, such as "no license" | Goal 006 (Project Doctor) |
| Recording findings in the manifest | Never: the manifest records decisions only (001-MAN-05) |
| Attributing tools to components | Later, if goal 006 or 007 needs it; findings are repository-wide, and their evidence shows where each file is |

## 4. Definitions

| Term | Meaning |
|---|---|
| Finding | A fact about the repository, such as "CI: GitHub Actions", with the files or directories that prove it as its evidence. |
| Category | One of six groups of findings, in this order: version control, CI, test configuration, code quality, agent instructions, documents. |
| Discovery marker | A name pattern that proves a finding when an entry of the right type has it in the right place, as the tables of `docs/project.md` define. |
| Listed hidden directory | One of `.git`, `.github`, `.github/workflows`, `.circleci`, `.buildkite`, `.cursor`, and `.claude`, at exactly that path below the project directory. |
| Discovery gap | A listed hidden directory that could not be listed completely or has more entries than its limit. |
| Head | What `.git/HEAD` says: a branch, a detached commit, or nothing Vegapunk recognizes. |

Terms defined in Specs 001 and 002 keep their meaning.

## 5. Requirements

Test names follow Spec 001's rule. Where an earlier spec uses the same prefix (DET, FS, DOC), the name starts with `s003_`, for example `s003_det_01_...`.

### 5.1 Discovery

| ID | Requirement |
|---|---|
| 003-DIS-01 | `vegapunk init` and `vegapunk project` report the repository's findings in six categories: version control, CI, test configuration, code quality, agent instructions, and documents. Each finding has a name from the tables of `docs/project.md` and its evidence: every entry that proves it. Findings are recomputed every time and never written to the manifest (001-MAN-05). |
| 003-DIS-02 | Discovery works from names only. It matches the names the filesystem lists against the discovery markers, and never reads a file to find a finding, except `.git/HEAD` (003-VCS-02). It never runs a program, Git included, and never reads Git's configuration, remote URLs, history, or hooks, nor the contents of any file it reports. |
| 003-DIS-03 | Each discovery marker names the type of entry it needs, a regular file or a directory, and where it may appear: anywhere the walk goes outside hidden directories, or only in the directories its table lists. An entry of another type or in another place proves nothing, and neither does a directory whose own path is excluded; exclusion applies to directories only, as for detection (002-DET-02). Symbolic links are never followed and prove nothing (001-DET-01, 001-FS-01). The technology table of Spec 001 and the discovery tables are independent: one file may match a marker in each. |
| 003-DIS-04 | File names are compared as bytes (001-DET-06), except in the documents category, whose names are compared ignoring the case of ASCII letters, as code hosts do for files such as `README.md` and `readme.md`. |
| 003-DIS-05 | Hidden directories are still not walked, except that Vegapunk lists each listed hidden directory that is a directory, and in it looks only for the names the tables give for that path. It enters no other directory below them. Each listed hidden directory has its own limit of 1,000 entries, and its entries do not count against the walk's entry limit (001-DET-05), which keeps counting exactly what it counted before. When the walk's limit is reached, the listed hidden directories already found are still listed. An excluded listed hidden directory is not entered (002-DET-01). |
| 003-DIS-06 | The same tree always gives the same findings in the same order: categories in their fixed order, findings in each category sorted by name, and evidence sorted as paths are (001-DET-06). |

### 5.2 Version control

| ID | Requirement |
|---|---|
| 003-VCS-01 | Only the project directory is examined. A `.git` directory there is Git, whose head is read (003-VCS-02). A `.git` regular file is Git too, but Vegapunk neither reads it nor claims what it points to. `.hg`, `.svn`, and `.jj` directories are Mercurial, Subversion, and Jujutsu. Several can apply at once, as with Jujutsu next to Git. |
| 003-VCS-02 | When `.git` is a directory whose listing has `HEAD` as a regular file with no other hard link, Vegapunk reads at most 1 KiB of it, and one byte more to tell a larger file. The head is a branch when the content is exactly `ref: refs/heads/` and a valid branch name, with an optional final newline; a valid branch name is 1 to 255 bytes of UTF-8 that follow Git's rules for reference names, as `docs/project.md` lists them. The head is detached when the content is exactly 40 or 64 lowercase hexadecimal digits, with an optional final newline. In every other case the head is unknown: other content, and a `HEAD` that is missing, of another type, hard-linked, unreadable, or larger than 1 KiB. Vegapunk never shows the content of a `HEAD` it does not recognize, and a problem with `HEAD` is not a gap. |

### 5.3 Detection

| ID | Requirement |
|---|---|
| 003-DET-01 | A discovery gap makes detection incomplete and is reported like any gap, but Spec 001's layout rule (001-DET-04) does not count it, because a listed hidden directory can hide no project marker or workspace declaration. The walk goes on after a discovery gap. Every other gap, and the layout rule itself, stay as Specs 001 and 002 define them. |

### 5.4 Reports

| ID | Requirement |
|---|---|
| 003-REP-01 | The text report has a repository section after the components and before the detection line. Each finding is a row with the category on its first row, the name, and the evidence: up to three paths, separated by `, `, and the first three with a count, as in `(+2 more)`, when there are more. Git's name says its head: `Git, branch main`, `Git, detached HEAD`, `Git, head unknown`, or `Git, .git is a file`. A final `Not found:` row lists the categories without findings, in order; when detection is incomplete, it ends with `(detection is incomplete)`. With no finding at all, the section is the single line `Repository: nothing found`, followed by the same note when detection is incomplete. |
| 003-REP-02 | The JSON report has a `repository` object between `components` and `detection`, with the keys `version_control`, `ci`, `test_configuration`, `code_quality`, `agent_instructions`, and `documents`, in that order. Each is an array of findings with `name` and `evidence` (every path, sorted). A version-control finding also has `head`: for Git an object with `state` (`branch`, `detached`, `unknown`, or `file`) and `branch` (the name, or null); null for the others. An empty array means that no evidence was observed; it proves absence only when `detection.complete` is true. The JSON format version stays 0. |
| 003-REP-03 | Names that come from the filesystem are shown as 001-FS-02 requires: JSON escaping in JSON, and bytes that are not valid UTF-8 as U+FFFD. Unicode bidirectional formatting characters (U+061C, U+200E, U+200F, U+202A to U+202E, and U+2066 to U+2069) are escaped like control characters in every text report and diagnostic. In JSON, they, DEL, and the C1 control characters are written as `\uXXXX` escapes, so that no report holds them raw. A project name or an excluded directory may not contain one, which narrows 001-MAN-03 and 002-CFG-02: such an argument is a usage error, and such a manifest is invalid, so no manifest, suggested command, or edit by hand holds one either. |

### 5.5 Filesystem safety

| ID | Requirement |
|---|---|
| 003-FS-01 | Discovery writes nothing. Besides what Spec 001 reads, it lists only the listed hidden directories and opens only `.git/HEAD`, checked as a regular file with one link on the open handle. It never follows a symbolic link or the path in a `.git` file, and never reads or lists anything outside the project directory. |

### 5.6 Documentation

| ID | Requirement |
|---|---|
| 003-DOC-01 | `docs/project.md` documents the categories, every discovery marker with its entry type and places, the listed hidden directories and their limit, the head rule with the branch-name rules, discovery gaps, what an empty category proves, and the known gaps; a test keeps its tables and the code in step. `docs/cli.md` documents the repository section of both reports. ADR-006 records what discovery may read and run. `docs/security.md`, `docs/architecture.md`, `AGENTS.md`, the roadmap, and the README describe the new behavior. |

## 6. Acceptance criteria

`R` is a tree in a directory `acme` with: a root `Cargo.toml` with `[package]`; `.git/HEAD` containing `ref: refs/heads/main` and a newline; `.github/workflows/ci.yml`, `.github/workflows/release.yaml`, and `.github/workflows/notes.txt`; `.github/CODEOWNERS`; `.gitlab-ci.yml`; `crates/web/eslint.config.js`; `.editorconfig`; `AGENTS.md` and `crates/web/AGENTS.md`; `CLAUDE.md`; a directory `.cursor/rules`; `README.md`; `LICENSE-MIT` and `LICENSE-APACHE`; and a directory `docs/adr`.

Criteria AC-001 to AC-013 are verified by tests; AC-014 to AC-016 by the checks they name.

| ID | Scenario | Expected result | Verifies |
|---|---|---|---|
| AC-001 | `vegapunk init`, then `vegapunk project`, each in text and with `--json`, in copies of `R` | Exit 0. Version control: Git on branch `main`, evidence `.git`. CI: GitHub Actions with `ci.yml` and `release.yaml` but not `notes.txt`, and GitLab CI. Code quality: EditorConfig and ESLint. Agent instructions: AGENTS.md with both files, Claude Code, Cursor. Documents: Architecture decisions, Code owners, License with both files, README. `Not found: test configuration`. The JSON has the same findings, every key in order, and `head` with `state` `branch` and `branch` `main`. The layout is `single`, from `Cargo.toml`. `init` and `project` show the same repository section. | 003-DIS-01, 003-DIS-03, 003-DIS-05, 003-VCS-01, 003-VCS-02, 003-REP-01, 003-REP-02 |
| AC-002 | `.git/HEAD` holding, in turn: `feature/x`; 40 and 64 lowercase hexadecimal digits; 40 uppercase; `ref: refs/heads/` alone; `ref: refs/remotes/origin/main`; a branch line ending with `\r\n`; branch names breaking each rule of the list (`..`, `@{`, a space, an escape character, a trailing `.lock`, a leading `-`, 256 bytes, invalid UTF-8); a valid line followed by a second line; and a secret-like text. Then `HEAD` as a directory, a FIFO, a symbolic link to a valid file, a file with a second hard link, 1,025 bytes long, unreadable, and missing; `.git/head` instead of `HEAD`; `.Git` instead of `.git`. Then `.git` as a regular file. | `feature/x` is the branch; detached for both lowercase digests; unknown for every other content and case, with no part of the content in either report and no wait on the FIFO; no version control for `.Git`; `file` for the `.git` file, whose content is never read. Detection stays complete in every case. | 003-VCS-01, 003-VCS-02, 003-REP-03 |
| AC-003 | Markers in the wrong place or of the wrong type: `Jenkinsfile`, `README.md`, and `.gitlab-ci.yml` only in a subdirectory; `ci.yml` directly in `.github`; `workflows/ci.yml` at the root; `sub/.github/workflows/ci.yml`; `docs/adr` as a file; `.husky` as a file; `LICENSE` as a directory; `.github/workflows/.yml`; `jest.config.js.bak`, `eslint.config.js.example`, and `README.md.orig` | No finding from any of them | 003-DIS-03 |
| AC-004 | Symbolic links: `.github` linked to a directory holding `workflows/ci.yml`; `.git` linked to a Git directory; `.github/workflows` linked; `README.md`, `AGENTS.md`, and `docs/adr` as links | No finding from any of them, and nothing behind the links is read | 003-DIS-03, 003-FS-01 |
| AC-005 | Names in hidden directories that are not listed, or below a listed one: `.config/jest.config.js`, `.github/ISSUE_TEMPLATE/AGENTS.md`, `.git/AGENTS.md`, `.vscode/settings.json`; then `.github/ISSUE_TEMPLATE` and `.git/hooks` made unreadable; then a FIFO named `AGENTS.md` | No finding; detection stays complete, which shows that the unreadable directories were never listed; no wait on the FIFO | 003-DIS-05, 003-FS-01 |
| AC-006 | `R` with, in turn, `.github`, `crates/web`, `docs`, `docs/adr`, and `.cursor/rules` excluded | Excluding `.github` removes GitHub Actions and Code owners; `crates/web` removes ESLint and that `AGENTS.md`; `docs` and `docs/adr` remove Architecture decisions; `.cursor/rules` removes Cursor | 003-DIS-03, 003-DIS-05 |
| AC-007 | `R` with `.github/workflows` unreadable; then `R` with `crates/web` unreadable | First: detection incomplete with the gap `.github/workflows`, GitHub Actions absent, `Not found:` ending with `(detection is incomplete)`, `detection.complete` false, the layout still `single`, and `init` succeeds in a copy without a manifest. Second: the layout is undecided because detection is incomplete, as before. | 003-DET-01, 003-REP-01, 003-REP-02 |
| AC-008 | A tree at exactly the walk's entry budget, with a `.git` of 50 entries and five workflows; the same tree with 1,001 workflows | The first is complete, as it is without the hidden entries. The second has a discovery gap at `.github/workflows` and keeps its layout, and the walk still visits every other directory. | 003-DIS-05, 003-DET-01 |
| AC-009 | Property test: trees with project, technology, and discovery markers, at their places and elsewhere, created on disk in arbitrary orders and read by the real walk | The same findings and the same report for the same tree | 003-DIS-06 |
| AC-010 | An empty directory, after `init` | `Repository: nothing found` in text; every `repository` array empty in JSON | 003-REP-01, 003-REP-02 |
| AC-011 | Five workflow files; `readme.md` and `README.rst` together; `License.txt`; `docs/README.md` | Text shows three workflows and `(+2 more)`, JSON all five; one README finding with the three files; `License.txt` is a license | 003-REP-01, 003-DIS-04 |
| AC-012 | A workflow file whose name has a tab, one whose name has U+202E, and one that is not valid UTF-8 | Escaped in text (`\t`, `\u{202e}`), JSON-escaped in JSON, U+FFFD for the invalid byte, and no raw control or bidirectional formatting character in any field of either report | 003-REP-03 |
| AC-013 | A tree with an executable `.git/hooks/post-checkout`, `.husky/pre-commit`, and a `package.json` whose scripts would create a file, each written to create a marker file if run | No marker file is created by `init` or `project`. This complements the static guarantees: the lint that bans starting processes, and the test that keeps processes out of `src/files.rs`. | 003-DIS-02, 003-FS-01 |
| AC-014 | The documentation: the marker tables compared with the code's by a test, and an audit of `docs/cli.md`, `docs/security.md`, and ADR-006 against the code and the tests | The tables match exactly; the audit is recorded in `review.md` | 003-DOC-01 |
| AC-015 | Dogfooding: `vegapunk project` in this repository | Git, GitHub Actions, Clippy and cargo-deny, AGENTS.md and Claude Code, and the README, license, contributing guide, security policy, and architecture decisions | 003-DIS-01 |
| AC-016 | Quality gates, traceability, and evaluations | `scripts/check` and CI pass; every requirement has a test named after it; mutation testing and coverage are recorded in `review.md`; an independent review is recorded | All |

## 7. Edge cases

- The project directory is inside a repository whose root is above it: no version control is reported, because Vegapunk never looks outside the project directory (003-VCS-01).
- A `.git` file: Git is reported, with `.git is a file`; the path it holds is never read or followed.
- `.git` is a symbolic link: not followed; no version control is reported from it.
- Jujutsu colocated with Git: both are reported.
- `README` without an extension, `README.md`, and `readme.rst` are all the README; `README-dev.md` and `README.md.orig` are not (the tables give the exact patterns).
- Several files prove the same finding, such as two licenses or nested `AGENTS.md` files: one finding with all of them as evidence.
- Excluding a listed hidden directory, such as `.github`, stops discovery from entering it, and excluding a directory marker's own path, such as `docs/adr`, keeps it from being evidence. Excluding any other hidden directory still has no effect (002-DET-02).
- A marker name inside an excluded or skipped directory, such as `node_modules/jest.config.js`, is not found.
- An agent instructions file contains instructions for agents: Vegapunk reports that it exists and never reads it.
- A `.git` directory with many top-level entries: they count against its own limit of 1,000, never against the walk's budget; past the limit, the head may be unknown and there is a discovery gap.
- A file name with a comma or one that ends like `(+2 more)` reads ambiguously in text; the JSON report is the unambiguous form, as for components.

## 8. Definition of done

- Every acceptance criterion passes, with evidence in `review.md`.
- An independent review is recorded, and every finding is fixed or explicitly accepted.
- ADR-006 is accepted, or rejected and this spec updated.
- `scripts/check` passes locally and in CI on both tier-1 platforms.
