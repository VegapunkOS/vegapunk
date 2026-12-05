# Spec 003 — Repository Discovery

| Field | Value |
|---|---|
| Status | Draft, written under the maintainer's delegation (2026-12-05) |
| Phase | 01 — Project Inception |
| Goal | Goal 004 — Repository Discovery |
| Target release | Part of v0.1 (Project Foundation; see the [roadmap](../../docs/roadmap.md#3-releases)) |
| Depends on | [Spec 001](../001-project-manifest/spec.md), [Spec 002](../002-project-configuration/spec.md); [ADR-004](../../docs/adr/004-project-manifest.md) |
| Decisions | No new ADR: the reports' JSON format version stays 0, as in Spec 002, and the security rules this spec follows are in [docs/security.md](../../docs/security.md), section 5 |
| Plan | [plan.md](plan.md) |
| Tasks | [tasks.md](tasks.md) |

## 1. Goal

Show what an existing repository already has around its code: its version control, CI, test configuration, code-quality tooling, instructions for coding agents, and project documents. Report each as an observation with the files that prove it, never as a guess, so that people, agents, and the next increments start from what the repository actually contains.

## 2. Context

- **Scope set under delegation.** On 2026-12-05 the maintainer asked Claude to continue with goal 004. The roadmap assigns this increment "the deeper discovery: CI, tests, conventions, and architecture" (Phase 01, scope of goal 002), and the research behind Phase 01 lists "identify repositories, branches, and configuration" (INC-06) and "identify observable configuration" for an existing project. Claude chose the facts that file names can prove and that the next goals consume:
  - goal 005, the adaptive interview, should not ask what the repository already answers;
  - goal 006, the project doctor, diagnoses from these facts, for example a project without CI or without a license;
  - goal 007, capability profiles, decides which requirements apply partly from them.
- **The security gate for this goal** ([docs/security.md](../../docs/security.md), section 5; research R07, sections 7 and 10): discovery reads files and runs nothing, Git included, and records no secrets. Running `git` would apply the repository's own configuration, which can run programs, and Git's configuration can hold credentials in remote URLs. So Vegapunk learns about Git from file names and from one small file, `.git/HEAD`, and from nothing else.
- **Names, not contents.** Spec 001 detects technologies from file names. This spec keeps that rule: a fact is proven by a file or directory with a given name in a given place. Vegapunk does not read the files it reports. Instructions for agents, in particular, are untrusted text aimed at agents; Vegapunk reports that they exist and never reads them.
- **Hidden directories.** Detection skips hidden directories (001-DET-01), but CI and some agent tools keep their files in them, such as `.github/workflows`. This spec lists a few hidden directories at fixed paths, looking only for the names its tables give there, without walking them.

## 3. Scope

### In scope

- A `Repository` section in the text and JSON reports of `vegapunk init` and `vegapunk project`, with six categories of findings.
- The marker tables for those categories, with where each marker may appear, in `docs/project.md`.
- Listing six hidden directories at fixed paths, and reading `.git/HEAD` to tell the current branch.
- A refinement of the layout rule: a problem inside those hidden directories makes detection incomplete without making the layout undecided.

### Out of scope

| Excluded | Where it belongs |
|---|---|
| Running `git` or any other program | Never for discovery (docs/security.md, section 5); running tools waits for the execution trust policy of goal 008 |
| Reading Git configuration, remote URLs, history, tags, or any file in `.git` other than `HEAD` | Remote URLs can carry credentials; a later spec may add facts that need no secrets |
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
| Discovery marker | A name that proves a finding when an entry of the right type has it in the right place, as the tables of `docs/project.md` define. |
| Listed hidden directory | One of `.git`, `.github`, `.github/workflows`, `.circleci`, `.buildkite`, and `.cursor`, at exactly that path below the project directory. |
| Head | What `.git/HEAD` says: a branch, a detached commit, or nothing Vegapunk recognizes. |

Terms defined in Specs 001 and 002 keep their meaning.

## 5. Requirements

Test names follow Spec 001's rule. Where an earlier spec uses the same prefix (DET, FS, DOC), the name starts with `s003_`, for example `s003_det_01_...`.

### 5.1 Discovery

| ID | Requirement |
|---|---|
| 003-DIS-01 | `vegapunk init` and `vegapunk project` report the repository's findings in six categories: version control, CI, test configuration, code quality, agent instructions, and documents. Each finding has a name from the tables of `docs/project.md` and its evidence: every entry that proves it. Findings are recomputed every time and never written to the manifest (001-MAN-05). |
| 003-DIS-02 | Discovery works from names only. It matches the names the filesystem lists against the discovery markers, and never reads a file to find a finding, except `.git/HEAD` (003-VCS-02). It never runs a program, Git included, and never reads Git's configuration, remote URLs, history, or hooks, nor the contents of any file it reports. |
| 003-DIS-03 | Each discovery marker names the type of entry it needs, a regular file or a directory, and where it may appear: anywhere the walk goes outside hidden directories, or only in the directories its table lists. An entry of another type, or in another place, proves nothing. Symbolic links are never followed and prove nothing (001-DET-01, 001-FS-01). |
| 003-DIS-04 | File names are compared as bytes (001-DET-06), except for the documents category, whose names are compared ignoring the case of ASCII letters, as code hosts do for files such as `README.md` and `readme.md`. |
| 003-DIS-05 | Hidden directories are still not walked, except that Vegapunk lists each listed hidden directory that is a directory, and in it looks only for the names the tables give for that path. It enters no other directory below them. Their entries count against the entry limit (001-DET-05), and an excluded listed hidden directory is not entered (002-DET-01). |
| 003-DIS-06 | The same tree always gives the same findings in the same order: categories in their fixed order, findings in each category sorted by name, and evidence sorted as paths are (001-DET-06). |

### 5.2 Version control

| ID | Requirement |
|---|---|
| 003-VCS-01 | Only the project directory is examined. A `.git` directory there is Git; a `.git` regular file is Git in a linked worktree or a submodule, whose head lies outside the project directory and is not read; `.hg`, `.svn`, and `.jj` directories are Mercurial, Subversion, and Jujutsu. Several can apply at once, as with Jujutsu next to Git. |
| 003-VCS-02 | When `.git` is a directory and `.git/HEAD` is a regular file, Vegapunk reads at most 1 MiB of it (001-DET-05). Exactly `ref: refs/heads/` followed by a non-empty name, with an optional final newline, is that branch; exactly 40 or 64 hexadecimal digits, with an optional final newline, is a detached head; anything else, or a `HEAD` that is missing, of another type, unreadable, or larger than 1 MiB, leaves the head unknown. A problem with `HEAD` is not a gap. |

### 5.3 Detection

| ID | Requirement |
|---|---|
| 003-DET-01 | A listed hidden directory that cannot be listed completely is a gap, so detection is incomplete, but the layout rule ignores that gap, because such a directory can hide no project marker or workspace declaration. Every other gap keeps its effect on the layout (001-DET-04), and reaching the entry limit still makes the layout undecided wherever it happens, because the walk stops there. |

### 5.4 Reports

| ID | Requirement |
|---|---|
| 003-REP-01 | The text report has a repository section after the components and before the detection line. Each finding is a row with the category on its first row, the name, and the evidence: up to three paths, and the first three with a count, as in `(+2 more)`, when there are more. Git's name says its head: `Git, branch main`, `Git, detached HEAD`, `Git, head unknown`, or `Git, linked worktree or submodule`. A final `Not found:` row lists the categories without findings, in order. With no finding at all, the section is the single line `Repository: nothing found`. |
| 003-REP-02 | The JSON report has a `repository` object between `components` and `detection`, with the keys `version_control`, `ci`, `test_configuration`, `code_quality`, `agent_instructions`, and `documents`, in that order. Each is an array of findings with `name` and `evidence` (every path, sorted). A version-control finding also has `head`: for Git an object with `state` (`branch`, `detached`, `unknown`, or `linked`) and `branch` (the name, or null); null for the others. The JSON format version stays 0. |
| 003-REP-03 | Names that come from the filesystem, the branch name included, are shown as 001-FS-02 requires: control characters escaped in text, JSON escaping in JSON, and bytes that are not valid UTF-8 as U+FFFD. |

### 5.5 Filesystem safety

| ID | Requirement |
|---|---|
| 003-FS-01 | Discovery writes nothing. Besides what Spec 001 reads, it lists only the listed hidden directories and opens only `.git/HEAD`, as a regular file checked on the open handle. It never follows a symbolic link or the path in a `.git` file, and never reads or lists anything outside the project directory. |

### 5.6 Documentation

| ID | Requirement |
|---|---|
| 003-DOC-01 | `docs/project.md` documents the categories, every discovery marker with its entry type and places, the listed hidden directories, the head rule, the effect on the layout rule, and the known gaps, and a test keeps its tables and the code in step. `docs/cli.md` documents the repository section of both reports. `docs/security.md`, `docs/architecture.md`, `AGENTS.md`, the roadmap, and the README describe the new behavior. |

## 6. Acceptance criteria

`R` is a tree in a directory `acme` with: a root `Cargo.toml` with `[package]`; `.git/HEAD` containing `ref: refs/heads/main` and a newline; `.github/workflows/ci.yml`, `.github/workflows/release.yaml`, and `.github/workflows/notes.txt`; `.github/CODEOWNERS`; `.gitlab-ci.yml`; `crates/web/eslint.config.js`; `.editorconfig`; `AGENTS.md` and `crates/web/AGENTS.md`; `CLAUDE.md`; a directory `.cursor/rules`; `README.md`; `LICENSE-MIT` and `LICENSE-APACHE`; and a directory `docs/adr`.

| ID | Scenario | Expected result | Verifies |
|---|---|---|---|
| AC-001 | `vegapunk project` and `vegapunk project --json` in `R`, after `init` | Exit 0. Version control: Git on branch `main`, evidence `.git`. CI: GitHub Actions with `ci.yml` and `release.yaml` but not `notes.txt`, and GitLab CI. Code quality: EditorConfig and ESLint. Agent instructions: AGENTS.md with both files, Claude Code, Cursor. Documents: Architecture decisions, Code owners, License with both files, README. `Not found: test configuration`. The JSON has the same findings, every key in order, and `head` with `state` `branch` and `branch` `main`. The layout is `single`, from `Cargo.toml`. | 003-DIS-01, 003-DIS-03, 003-DIS-05, 003-VCS-01, 003-VCS-02, 003-REP-01, 003-REP-02 |
| AC-002 | `.git/HEAD` holding, in turn: a branch with `/` in its name; 40 hexadecimal digits; 64; `ref: refs/heads/` alone; `ref: refs/remotes/origin/main`; a branch line ending with `\r\n`; and arbitrary text. Then `HEAD` as a directory, as a symbolic link to a valid file, larger than 1 MiB, unreadable, and missing. Then `.git` as a regular file. | Branch with its full name; detached twice; unknown for every other content and every other case; `linked` for the `.git` file, whose content is never read. Detection stays complete in every case. | 003-VCS-01, 003-VCS-02 |
| AC-003 | Markers in the wrong place or of the wrong type: `Jenkinsfile`, `README.md`, and `.gitlab-ci.yml` only in a subdirectory; `ci.yml` directly in `.github`; `workflows/ci.yml` at the root; `sub/.github/workflows/ci.yml`; `docs/adr` as a file; `.husky` as a file; `LICENSE` as a directory; `.github/workflows/.yml` | No finding from any of them | 003-DIS-03 |
| AC-004 | Symbolic links: `.github` linked to a directory holding `workflows/ci.yml`; `.git` linked to a Git directory; `README.md`, `AGENTS.md`, and `docs/adr` as links | No finding from any of them, and nothing behind the links is read | 003-DIS-03, 003-FS-01 |
| AC-005 | Names inside hidden directories that are not listed, or not at a listed path: `.config/jest.config.js`, `.github/ISSUE_TEMPLATE/AGENTS.md`, `.git/AGENTS.md`, `.git/hooks/pre-commit`, `.vscode/settings.json` | No finding; `.github/ISSUE_TEMPLATE` and `.git/hooks` are not listed | 003-DIS-05, 003-FS-01 |
| AC-006 | `R` with `.github`, `crates/web`, and `docs` excluded in turn | Excluding `.github` removes GitHub Actions and Code owners; `crates/web` removes ESLint and that `AGENTS.md`; `docs` removes Architecture decisions | 003-DIS-05 |
| AC-007 | `R` with `.github/workflows` unreadable; then `R` with `crates/web` unreadable | First: detection incomplete with the gap `.github/workflows`, the layout still `single`, and `init` succeeds in a copy without a manifest. Second: the layout is undecided because detection is incomplete, as before. | 003-DET-01 |
| AC-008 | Paired trees at the entry budget whose entries include those of `.git` and `.github/workflows`: one at the budget, one with an entry more | The first is complete, the second reaches the limit | 003-DIS-05 |
| AC-009 | Property test: trees with project, technology, and discovery markers, created on disk in arbitrary orders and read by the real walk | The same findings and the same report for the same tree | 003-DIS-06 |
| AC-010 | An empty directory, after `init` | `Repository: nothing found` in text; every `repository` array empty in JSON | 003-REP-01, 003-REP-02 |
| AC-011 | Five workflow files; `readme.md` and `README.rst` together; `License.txt` | Text shows three workflows and `(+2 more)`, JSON all five; one README finding with both files; `License.txt` is a license | 003-REP-01, 003-DIS-04 |
| AC-012 | A branch name with an escape character and a byte that is not valid UTF-8; a workflow file whose name has a tab | Escaped in text, JSON-escaped in JSON, U+FFFD for the invalid byte, no raw control character in either | 003-REP-03 |
| AC-013 | A tree with an executable `.git/hooks/post-checkout`, `.husky/pre-commit`, and a `package.json` whose scripts would create a file, each written to create a marker file if run | No marker file is created by `init` or `project` | 003-DIS-02, 003-FS-01 |
| AC-014 | The documentation's marker tables, compared with the code's | They match exactly | 003-DOC-01 |
| AC-015 | Dogfooding: `vegapunk project` in this repository | Git, GitHub Actions, Clippy and cargo-deny, AGENTS.md and Claude Code, and the README, license, contributing guide, security policy, and architecture decisions | 003-DIS-01 |
| AC-016 | Quality gates, traceability, and evaluations | `scripts/check` and CI pass; every requirement has a test named after it; mutation testing and coverage are recorded in `review.md`; an independent review is recorded | All |

## 7. Edge cases

- The project directory is inside a repository whose root is above it: no version control is reported, because Vegapunk never looks outside the project directory (003-VCS-01).
- A `.git` file: Git is reported as a linked worktree or submodule, and the path it holds is never read or followed.
- `.git` is a symbolic link: not followed; no version control is reported from it.
- Jujutsu colocated with Git: both are reported.
- `README` without an extension, `README.md`, and `readme.rst` are all the README; `README-dev.md` is not (the tables give the exact patterns).
- Several files prove the same finding, such as two licenses or nested `AGENTS.md` files: one finding with all of them as evidence.
- Excluding a listed hidden directory, such as `.github`, stops discovery from entering it. Excluding another hidden directory still has no effect (002-DET-02).
- A marker name inside an excluded or skipped directory, such as `node_modules/jest.config.js`, is not found.
- An agent instructions file contains instructions for agents: Vegapunk reports that it exists and never reads it.
- A huge `.git` directory: its top-level entries count against the entry limit like any others; nothing below them is listed.

## 8. Definition of done

- Every acceptance criterion passes, with evidence in `review.md`.
- An independent review is recorded, and every finding is fixed or explicitly accepted.
- `scripts/check` passes locally and in CI on both tier-1 platforms.
