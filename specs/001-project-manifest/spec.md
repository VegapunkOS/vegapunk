# Spec 001 — Project Manifest

| Field | Value |
|---|---|
| Status | Approved by the maintainer (2026-12-04) |
| Phase | 01 — Project Inception |
| Goal | Goal 002 — Project Manifest |
| Target release | Part of v0.1 (Project Foundation; see the [roadmap](../../docs/roadmap.md#3-releases)) |
| Depends on | [Spec 000](../000-foundation/spec.md); [ADR-003](../../docs/adr/003-exit-code-contract.md) (accepted 2026-12-04) |
| Decisions | [ADR-004](../../docs/adr/004-project-manifest.md) (introduced by this spec; accepted 2026-12-04) |
| Research | R10 (Technical Blueprint & Rust Architecture), decisions R10-04 and R10-05 |
| Plan | [plan.md](plan.md) |
| Tasks | `tasks.md`, written after this spec is approved |

## 1. Goal

Let Vegapunk mark a directory as a Vegapunk project, and tell from the files already in it which technologies it uses and whether it is a monorepo. When the files do not settle a question, Vegapunk stops and says exactly how to answer it. It never guesses.

Every later Phase 01 increment (configuration, discovery, inception, doctor) reads the manifest this spec introduces.

## 2. Context

- **Scope change (maintainer, 2026-12-04).** The roadmap's Goal 002 was the manifest alone. It now also detects the technologies and the layout of an existing repository. This is the first slice of Repository Discovery. Goal 004 keeps the deeper discovery: CI, tests, conventions, and architecture.
- **Deterministic questions (maintainer, 2026-12-04).** When detection cannot decide, Vegapunk does not prompt. It writes nothing, explains what it found, and prints the exact command that answers the question. People and agents answer the same way. The conversational interview is Goal 005.
- **R10 settles the format:** TOML for files people edit, JSON for output to tools, `.vegapunk/project.toml` as the location, and declarative state in the repository with operational state and evidence outside it (R10-04, R10-05). [ADR-004](../../docs/adr/004-project-manifest.md) records these decisions. The research record stays outside the repository ([Spec 000 plan](../000-foundation/plan.md#2-repository-layout-after-spec-000)).
- **Moved here by Spec 000:** the compatibility policy and the release pipeline. This spec defines the compatibility policy (ADR-004). The release pipeline moves again, to the increment before the v0.1 release, as R10-10 suggests. It creates external resources that need their own authorization, and nothing in this spec needs a release.
- **A trust boundary is crossed for the first time.** Vegapunk reads files from the managed repository and creates one ([security.md §4](../../docs/security.md#4-trust-boundaries)). Each filesystem rule of [security.md §5](../../docs/security.md#filesystem-safety) has a requirement in section 6.5.
- **Concurrent changes are outside the threat model.** Vegapunk runs with the user's permissions in the user's repository. Its filesystem guarantees assume that no other process changes the project directory while a command runs: a process that can do that can already change the repository directly. 001-FS-04 states what Vegapunk still guarantees, and `docs/security.md` records the assumption.

## 3. Users

| User | Need |
|---|---|
| A developer adopting Vegapunk in an existing repository | One command that records the project and shows what Vegapunk understood, with the files that prove it |
| A developer starting a new project | The same command works in an empty directory |
| Coding agents driving Vegapunk ([ADR-001](../../docs/adr/001-deterministic-core.md) rule 5) | Non-interactive commands, JSON output, the same result every time, and a clear signal when a person must decide |
| Later Vegapunk increments | A validated manifest to build on |

## 4. Scope

### In scope

- The manifest: `.vegapunk/project.toml`, schema 0, and its compatibility policy.
- `vegapunk init`, which creates the manifest in the current directory.
- `vegapunk project`, which reads the manifest and shows the project.
- Detection of technologies and layout from file names, plus the workspace declarations of Cargo and npm-compatible package managers.
- `--json` output for both commands.
- Documentation of the manifest, detection rules, commands, and the new trust boundary.

### Out of scope

| Excluded | Where it belongs |
|---|---|
| Looking for the manifest in parent directories | The first command that needs it |
| Interactive prompts | Goal 005 (Adaptive Project Inception) |
| A command that changes an existing manifest | Later. People edit the file by hand. |
| Configuration beyond the name and the layout | Goal 003 (Project Configuration) |
| Detecting CI, tests, conventions, architecture, or documentation | Goal 004 (Repository Discovery) |
| Reading `.gitignore` or Git metadata | Goal 004 |
| Running `git` or any other program | Waits for R07 ([security.md §5](../../docs/security.md#executing-code)) |
| Storing detected technologies in the manifest | Never: observations are recomputed ([ADR-004](../../docs/adr/004-project-manifest.md)) |
| Warning that a decision disagrees with what is detected | Goal 006 (Project Doctor) |
| Operational state, evidence, databases | Later increments (R10-05, R10-06) |
| The release pipeline | The increment before the v0.1 release (R10-10) |
| Windows | Unsupported ([Spec 000](../000-foundation/spec.md#8-open-questions), Q4) |

## 5. Definitions

| Term | Meaning |
|---|---|
| Project directory | The directory the command runs in: the current working directory. |
| Manifest | The file `.vegapunk/project.toml` in the project directory. |
| Decision | A fact that a person, or an agent acting for one, chose. Decisions are stored in the manifest. |
| Observation | A fact Vegapunk detects from the files. Observations are recomputed every time and never stored. |
| Marker | A file whose name reveals a technology, such as `Cargo.toml` or `tsconfig.json`. The table lives in [docs/project.md](../../docs/project.md). |
| Project marker | A marker that defines a buildable unit, such as `Cargo.toml`, `package.json`, or `go.mod`. |
| Component | A directory that contains at least one marker. |
| Entry | A name listed in a directory: a file, a directory, a symbolic link, or anything else. |
| Regular file | A file that is not a directory, a symbolic link, a FIFO, a socket, or a device. |
| Workspace declaration | A file at the project directory's root that declares member projects under the rules in `docs/project.md`, such as `pnpm-workspace.yaml`, or a `Cargo.toml` whose `[workspace]` lists members. |
| Layout | `single` (one project) or `monorepo` (several projects in one repository). |

## 6. Requirements

Every requirement ID (`001-XXX-NN`) appears in the name of a test that verifies it, or in the review evidence. Test names use the lowercase prefix, for example `man_02_...` for 001-MAN-02. Where Spec 000 uses the same prefix (CLI and DOC), the name starts with `s001_`, for example `s001_cli_05_...`, so that it cannot be confused with a test of 000-CLI-05.

### 6.1 Manifest

| ID | Requirement |
|---|---|
| 001-MAN-01 | The manifest is the file `.vegapunk/project.toml` in the project directory. It is UTF-8 TOML of at most 64 KiB. |
| 001-MAN-02 | The manifest has a top-level integer key `schema`. This spec defines schema 0. Vegapunk reads only schema 0. A manifest with any other value, a missing `schema`, or a `schema` that is not an integer is rejected with a message that names the value found and the schema this version reads. |
| 001-MAN-03 | The `[project]` table has a required `name` and an optional `layout`. `name` is a string of 1 to 100 characters, with no control characters and no leading or trailing whitespace. `layout` is `"single"` or `"monorepo"`, and it is present only when someone decided it. Spec 003 narrows this rule: a name has no Unicode bidirectional formatting character either (003-REP-03). |
| 001-MAN-04 | Any other key or table, at any level, makes the manifest invalid. The message names the key. |
| 001-MAN-05 | The manifest stores decisions only. Detected technologies, components, and a detected layout are never written to it. |
| 001-MAN-06 | The manifest `vegapunk init` writes depends only on the decisions it records: the same name and layout always produce the same bytes. |

### 6.2 `vegapunk init`

| ID | Requirement |
|---|---|
| 001-INI-01 | `vegapunk init` creates `.vegapunk/project.toml` in the current directory and exits with the success code. It works in an empty directory and in a directory that already has files. |
| 001-INI-02 | The project name is the value of `--name <NAME>` when given, and otherwise the name of the current directory. If that name breaks 001-MAN-03, for example because the directory name is not valid UTF-8, `init` writes nothing, explains why, suggests `--name`, and exits with the usage-error code (2). |
| 001-INI-03 | The layout is settled in this order: (1) `--layout single` or `--layout monorepo`, when given, is a decision and is stored in the manifest; (2) otherwise, a layout decided by detection (001-DET-04) is an observation: it is shown but not stored; (3) otherwise, when detection finds nothing to decide (001-DET-04), `init` succeeds and the manifest has no `layout`; (4) otherwise `init` writes nothing, prints to standard error the components it found and why it cannot decide, shows the exact commands that answer the question, and exits with the usage-error code (2), as for a missing required argument. The suggested commands repeat `--name` and `--json` when they were given. |
| 001-INI-04 | If anything named `.vegapunk` already exists in the current directory (a directory, a file, or a symbolic link), `init` changes nothing, says so, and exits with the runtime-error code (3). |
| 001-INI-05 | `init` creates only the directory `.vegapunk` and the file `.vegapunk/project.toml`. It writes the manifest to a temporary file inside `.vegapunk` and then renames it, so `project.toml` is never partially written. Before it reports success, it flushes the manifest, `.vegapunk`, and the project directory to disk, so a crash after a successful `init` does not lose the manifest. |
| 001-INI-06 | `init` is all or nothing for every failure it detects. If it fails after creating `.vegapunk`, including when writing the report fails, it removes the files it created and then the directory, reports the cause, and exits with the runtime-error code (3). If the removal also fails, the message names what was left. Standard output may then hold part of the report, so callers check the exit code before using it. If `init` is killed, `.vegapunk` may remain, with no manifest or a complete one, never a partial one. A reader that closes standard output early is not a failure (000-ROB-02), and neither is a standard output that is not open for writing (the known limitation of 000-CLI-07): the manifest stays, and `init` exits with the success code. |
| 001-INI-07 | On success, `init` prints a line naming the created file, followed by the report of 001-PRJ-02. With `--json`, it prints only the JSON report of 001-PRJ-03. |
| 001-INI-08 | When several problems apply, `init` reports only the first, in this order: invalid arguments (000-CLI-04); an invalid project name (001-INI-02); an existing `.vegapunk` (001-INI-04); a project directory that cannot be listed (001-DET-05); an undecided layout (001-INI-03). |

### 6.3 `vegapunk project`

| ID | Requirement |
|---|---|
| 001-PRJ-01 | `vegapunk project` reads and validates the manifest in the current directory, runs detection, prints the report, and exits with the success code. It creates, changes, and deletes nothing. |
| 001-PRJ-02 | The text report shows the project name; the manifest path and schema; the layout and where it came from (the manifest, or detection with its evidence), or that it is undecided, why, and how to decide it; every component with its path, technologies, and evidence; and every limitation of the detection (001-DET-05). |
| 001-PRJ-03 | With `--json`, the report is a single JSON object written to standard output, in the format documented in `docs/cli.md`. It carries its own format version. Keys are always present and in a fixed order, and lists are sorted. |
| 001-PRJ-04 | If there is no manifest in the current directory, the command says so, suggests `vegapunk init`, and exits with the runtime-error code (3). |
| 001-PRJ-05 | If the manifest is invalid (001-MAN-01 to 001-MAN-04), the message names the file and the problem, with the line and column when the parser reports them, and the command exits with the runtime-error code (3). The message never reproduces lines of the manifest. A key or value quoted from it is escaped (001-FS-02) and shortened to at most 100 characters. |

### 6.4 Detection

| ID | Requirement |
|---|---|
| 001-DET-01 | Detection walks the directory tree below the project directory. It does not follow symbolic links. It skips hidden directories (names that start with `.`) and the directories listed in `docs/project.md`, such as `node_modules` and `target`. |
| 001-DET-02 | Technologies are recognized by file name, using the marker table in `docs/project.md`. Only regular files are markers. A file that is not in the table reveals nothing. File contents are read only to check the workspace declarations of 001-DET-04. |
| 001-DET-03 | A component lists its path, its technologies, and for each technology the marker files that prove it. |
| 001-DET-04 | Detection decides the layout only when the evidence settles it: (a) `monorepo` when the project directory's root has a workspace declaration and project markers appear in at least two directories, with the declarations as evidence; (b) `single` when there is no workspace declaration, detection is complete, and project markers appear in exactly one directory. Detection finds nothing to decide when there is no workspace declaration, detection is complete, and no directory has a project marker. Every other case is ambiguous: project markers in several directories without a declaration, a declaration with project markers in fewer than two directories, or an incomplete detection that (a) does not settle. |
| 001-DET-05 | Detection lists at most a fixed number of directory entries, counting every entry it lists, hidden and skipped ones included, except the project's own `.vegapunk`, and reads at most a fixed number of bytes from a file. Both limits are documented in `docs/project.md`. A limit never fails the command. Instead, detection is incomplete, and the report names each gap, whenever something could hide a project marker or a workspace declaration: the entry limit was reached; a directory below the project directory could not be listed completely; or a root `Cargo.toml` or `package.json` could not be read, was over the size limit, or could not be parsed. A directory that reaches the limit or cannot be listed completely contributes no entries, so the result does not depend on the order in which entries are listed. Failing to list the project directory itself is a runtime error (3), not a gap. |
| 001-DET-06 | For the same directory tree, detection gives the same result whatever order the operating system lists entries in. Names are compared and sorted as the bytes the filesystem returns, without case folding or Unicode normalization, and a marker matches only its exact name. Output contains no timestamps, random values, absolute paths, or values from environment variables. Paths are relative to the project directory and use `/` as the separator. |
| 001-DET-07 | Detection only reads. It never executes, writes, or changes anything, and never passes file contents or names to another program. |

### 6.5 Filesystem safety

| ID | Requirement |
|---|---|
| 001-FS-01 | Vegapunk reads and writes only inside the project directory, and it opens only regular files. It refuses a `.vegapunk` that is not a directory and a `.vegapunk/project.toml` that is not a regular file, symbolic links included, and reports them with the runtime-error code (3). |
| 001-FS-02 | File names and contents are untrusted. In text output, control characters in file names are escaped as in 000-CLI-06. In JSON output, strings are escaped as JSON requires. A name that is not valid UTF-8 is shown with the replacement character (U+FFFD). Paths are sorted by their bytes before they are shown, so names that look alike keep a fixed order. |
| 001-FS-03 | No manifest content and no directory tree causes a panic or makes a command wait forever. |
| 001-FS-04 | Vegapunk never removes or replaces a file it did not create, and never removes a directory recursively. This guarantee and 001-FS-01 assume that no other process changes the project directory while a command runs (section 2). |

### 6.6 Command line

| ID | Requirement |
|---|---|
| 001-CLI-01 | `vegapunk --help` lists the commands `init` and `project`, and `vegapunk <command> --help` describes the command's options. There is no `help` command, and `--version` is accepted only before a command. Spec 000's command-line requirements still hold, including the behavior with no arguments and the left-to-right reading of 000-CLI-04. The project name is checked when `init` runs, so `--help` after an invalid name still prints help. |
| 001-CLI-02 | Every failure maps to the exit-code contract: usage error (2) for an invalid option or option value, an invalid project name given by `--name` or taken from the directory, and an undecided layout during `init`; runtime error (3) for an existing `.vegapunk`, a missing or invalid manifest (an invalid name inside it included), a `.vegapunk` or manifest refused by 001-FS-01, a project directory that cannot be listed, and input or output failures. This spec never uses the negative-outcome code (1). |
| 001-CLI-03 | Requested output goes to standard output and diagnostics to standard error. `--json` changes standard output only. Diagnostics stay plain text. |
| 001-CLI-04 | Neither command reads environment variables, uses the network, or starts processes. 000-ROB-04 still holds. |
| 001-CLI-05 | In diagnostics, every control character that comes from user input is escaped, including newline and tab. Parsing the arguments as given decides the outcome and the exit code; escaping changes only the text shown. This closes the known limitation Spec 000 deferred until the first option that takes a value (`docs/cli.md`). |

### 6.7 Documentation

| ID | Requirement |
|---|---|
| 001-DOC-01 | `docs/project.md` documents the manifest format, schema 0, the compatibility policy, and the detection rules: markers, workspace declarations, skipped directories, and limits. |
| 001-DOC-02 | `docs/cli.md` documents `init` and `project`: options, text and JSON output, and exit codes. The help transcript in `README.md` matches the binary. |
| 001-DOC-03 | `docs/security.md` describes the managed-repository boundary as crossed, with its controls. `docs/architecture.md` describes the new code as the current implementation and moves the decisions settled by ADR-004 out of its open list. `docs/roadmap.md` records the new scope of Goals 002 and 004 and the new place of the release pipeline. |
| 001-DOC-04 | ADR-004 records the manifest decisions, and the ADR index lists it. |
| 001-DOC-05 | `AGENTS.md` lists the new modules and documents in its repository map. |

## 7. Acceptance criteria

| ID | Scenario | Expected result | Verifies |
|---|---|---|---|
| AC-001 | Run `vegapunk init` in an empty directory, and in a directory that has only a `Dockerfile` | Manifest with `schema = 0` and the directory's name, no `layout`. Exit code 0. The report says there is nothing to decide yet, and lists no component for the empty directory and only Containers for the other. | 001-INI-01 to 001-INI-03, 001-MAN-01 to 001-MAN-03, 001-DET-04 |
| AC-002 | Run `vegapunk init` in a single Rust project | No `layout` in the manifest. The report shows layout `single` (detected) and the component `.` with Rust, evidence `Cargo.toml`. | 001-INI-03, 001-DET-02 to 001-DET-04 |
| AC-003 | Run `vegapunk init` where the root has `package.json` and `pnpm-workspace.yaml`, and `packages/a` and `packages/b` each have a `package.json`; then remove both packages and run it again in a new copy | First run: layout `monorepo` (detected, evidence `pnpm-workspace.yaml`), components `.`, `packages/a`, and `packages/b`, each with Node.js, exit code 0. Second run: nothing written, exit code 2, because a declaration alone does not prove several projects. | 001-DET-04, 001-INI-03 |
| AC-004 | Run `vegapunk init` where `pyproject.toml` is at the root and `frontend/package.json` below it, with no workspace declaration; then run `vegapunk init --layout monorepo` | First run: nothing written, exit code 2, standard error names both components and both answering commands. Second run: `layout = "monorepo"` in the manifest, exit code 0. | 001-INI-03, 001-MAN-03 |
| AC-005 | Run `vegapunk init` twice | The second run changes nothing (the manifest's bytes are identical) and exits with code 3 | 001-INI-04 |
| AC-006 | Run `vegapunk project` after `init`, with and without `--json` | The same information as `init`'s report. Valid JSON with the documented keys. Exit code 0. The directory tree is unchanged. | 001-PRJ-01 to 001-PRJ-03 |
| AC-007 | Run `vegapunk project` with no manifest, invalid TOML, an unknown key, `schema = 1`, a manifest over 64 KiB, a symbolic-link manifest, a directory or a FIFO at the manifest path, and a file named `.vegapunk` | A message that names the problem and reproduces no line of the manifest, exit code 3, no panic, and no wait on the FIFO | 001-PRJ-04, 001-PRJ-05, 001-MAN-02, 001-MAN-04, 001-FS-01, 001-FS-03 |
| AC-008 | Build the same tree twice, creating entries in different orders, and run `vegapunk init --name acme` and `vegapunk project` on each | Identical text output, JSON output, and manifest bytes | 001-DET-06, 001-MAN-06 |
| AC-009 | Trees with a symbolic link to a directory outside, a symbolic-link loop, a directory made unreadable (the test checks that it really is unreadable, and is skipped otherwise), and a component directory whose name contains ESC | No link followed (markers outside are not reported), the unreadable directory named as a gap, the ESC shown as `\u{1b}` in text and as `\u001b` in JSON, no panic | 001-DET-01, 001-DET-05, 001-FS-01, 001-FS-02 |
| AC-010 | A tree without a workspace declaration that exceeds the entry limit | `vegapunk init` writes nothing, names the gap, and exits with code 2. `vegapunk init --layout single` exits with code 0, and its report, like that of `vegapunk project`, says detection is incomplete and names the gap. | 001-DET-04, 001-DET-05, 001-INI-03 |
| AC-011 | Property tests: arbitrary bytes as the manifest; small trees created on disk in arbitrary orders and read by the real walk | Never a panic. Exit code 0 or 3 for the manifest. The same report for the same tree. | 001-FS-03, 001-DET-06 |
| AC-012 | Run `vegapunk init` in the Vegapunk repository itself | Layout `single`, component `.` with Rust. The manifest is committed (dogfooding, P11). | 001-INI-01, 001-DET-04 |
| AC-013 | Run the quality gates | Every gate passes locally and in CI. Every new dependency is justified in the plan. | Spec 000 gates, 001-CLI-04 |
| AC-014 | Audit the documentation | 001-DOC-01 to 001-DOC-05 hold, and no document describes unimplemented behavior as current | 001-DOC-01 to 001-DOC-05 |
| AC-015 | Run `vegapunk "$(printf -- '--help=\nerror: forged')"` and `vegapunk init --layout "$(printf 'x\ny')"` | Exit code 2. No line of standard error starts with `error: forged` or with `y`; the newline is shown as `\n`. | 001-CLI-05 |
| AC-016 | Run `vegapunk init --name ' x'` in a directory that has `.vegapunk`; then `vegapunk init` in an ambiguous tree that has `.vegapunk` | First: exit code 2 for the name. Second: exit code 3 for `.vegapunk`. | 001-INI-08 |
| AC-017 | Make writing `init`'s report fail after part of it was written, and make the final flush fail | Exit code 3, the cause on standard error, and no `.vegapunk` left | 001-INI-06, 001-FS-04 |
| AC-018 | Close-out review | `review.md` records each acceptance criterion with its evidence. An independent review is recorded. ADR-004 is accepted, or rejected and this spec updated. | All |

## 8. Edge cases

- The directory name has spaces or non-ASCII letters: it is a valid name. A directory name that is not valid UTF-8, or the filesystem root, which has no name, requires `--name`.
- `--name` contains quotes, backslashes, or `#`: the manifest escapes them as TOML requires and reads back the same name.
- `.vegapunk` exists as an empty directory, a file, or a dangling symbolic link: `init` refuses (001-INI-04).
- The project directory cannot be listed, for example because it has execute but not read permission: exit code 3. Vegapunk does not ask for the layout when it could not look.
- The root `package.json` has the key `workspaces` twice: the last one counts, as in npm, which reads it with JavaScript's `JSON.parse`.
- On a case-insensitive filesystem, such as the macOS default, a file listed as `cargo.toml` is not a marker, because names must match exactly. A `.Vegapunk` directory is the same directory as `.vegapunk` there, so `init` refuses, while on Linux it is a different name.
- The current directory is read-only: `init` fails with exit code 3 and leaves nothing behind.
- The current directory was deleted while Vegapunk runs: exit code 3, no panic.
- `--layout` disagrees with a conclusive detection: the decision wins and is stored. Pointing out the disagreement is Goal 006.
- A workspace declaration exists, but project markers appear in fewer than two directories: the layout is ambiguous. A declaration alone does not prove several projects; for example, pnpm also reads `pnpm-workspace.yaml` for settings in single-package projects.
- The manifest has no `layout`, and detection has become ambiguous since `init`: `vegapunk project` succeeds, shows the layout as undecided, and says how to add `layout` to the manifest.
- The root `package.json` or `Cargo.toml` is not valid JSON or TOML, or is larger than the read limit: it still counts as a project marker, but it could hide a workspace declaration, so detection is incomplete and `init` asks for the layout unless `--layout` is given.
- A marker deep in the tree, such as `a/b/c/d/e/f/Cargo.toml`, is found: there is no depth limit, only the entry limit.
- Test fixtures inside a repository, such as `tests/fixtures/app/package.json`, count as components and can make the layout ambiguous. One `--layout` answers it once.
- Maven, Gradle, and Deno multi-module builds have no workspace declaration in the table. When their modules have their own build files, as usual, the layout is ambiguous unless `--layout` is given. A Gradle build whose subprojects have no build file of their own is reported as `single`. Both are documented as known gaps.
- A Vegapunk project inside another one: `init` does not look at parent directories, so it creates the inner manifest.

## 9. Open questions

| ID | Question | Recommendation | Blocks |
|---|---|---|---|
| Q1 | Is ADR-003 (exit codes) accepted? This spec relies on it, and the [ADR lifecycle](../../docs/adr/README.md#lifecycle) lets only the spec that introduces a proposed ADR depend on it. | Answered 2026-12-04: ADR-003 is accepted. ADR-001 and ADR-002 remain proposed. | Nothing |
| Q2 | Should proposed principle P13 (the repository is the source of truth) be approved? ADR-004 is its first application. | Answered 2026-12-04: approved, with P12 and P14 (see the constitution). | Nothing |
| Q3 | Is `vegapunk project` the right name for the read command? Alternatives: `status` (suggests execution state, which comes later), `show`, `info`. | Answered 2026-12-04: keep `project`, approved with this spec. | Nothing |

## 10. Definition of done

- Every acceptance criterion passes, with evidence recorded in `review.md`.
- An independent review is recorded, and every finding is fixed or explicitly accepted.
- ADR-004 is accepted, or rejected and this spec updated.
