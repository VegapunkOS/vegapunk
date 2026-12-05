# Spec 002 — Project Configuration

| Field | Value |
|---|---|
| Status | Approved under the maintainer's delegation (2026-12-04), revised after the Codex review ([review.md](review.md), section 1) |
| Phase | 01 — Project Inception |
| Goal | Goal 003 — Project Configuration |
| Target release | Part of v0.1 (Project Foundation; see the [roadmap](../../docs/roadmap.md#3-releases)) |
| Depends on | [Spec 001](../001-project-manifest/spec.md); [ADR-004](../../docs/adr/004-project-manifest.md) |
| Decisions | [ADR-005](../../docs/adr/005-manifest-updates.md) (introduced by this spec; accepted 2026-12-05) |
| Plan | [plan.md](plan.md) |
| Tasks | [tasks.md](tasks.md) |

## 1. Goal

Let a project record the decisions that detection cannot make, and let people and agents change those decisions through Vegapunk, safely, instead of editing the manifest by hand.

## 2. Context

- **Scope set under delegation.** On 2026-12-04 the maintainer asked Claude to decide what it can. The roadmap names this increment but not its content, and research R10 fixes only the format (TOML) and the location (`.vegapunk/`). Claude chose the smallest scope that existing behavior already needs:
  - Spec 001 documents a known gap: test fixtures and examples count as components and can make the layout ambiguous. A project needs to say which directories are not part of it.
  - After `init`, the only way to record a decision is to edit `.vegapunk/project.toml` by hand. Agents drive Vegapunk through its command line (ADR-001, rule 5), and the adaptive interview of goal 005 will record its answers the same way, so decisions need a command that validates them.
- **The first change to an existing file.** Until now Vegapunk only created files. ADR-004 rule 7 says it never rewrites a manifest as a side effect; this spec adds an explicit command, under the rules of ADR-005.
- **Schema 0 is not released yet.** No Vegapunk release has shipped schema 0: Spec 001 and this spec are both part of v0.1. ADR-005 clarifies that ADR-004 rule 6 ("a new key always means a new schema") applies to released schemas, so the `[detection]` table joins schema 0 before its first release.
- **Concurrent changes stay outside the threat model** (Spec 001, section 2). This includes two Vegapunk commands running at once in the same project: if two `config` commands overlap, one change can undo the other. Nothing detects it.

## 3. Scope

### In scope

- An optional `[detection]` table in the manifest, with an `exclude` list of directories that detection does not enter.
- `vegapunk init --exclude <PATH>`, repeatable.
- `vegapunk config`, which sets or clears the layout and adds or removes excluded directories.
- The excluded directories in both reports, and `vegapunk config` in the report's advice on an undecided layout.
- A clearer message when `.vegapunk` exists without a manifest, as an interrupted `init` can leave it.

### Out of scope

| Excluded | Where it belongs |
|---|---|
| Declaring components or technologies by hand | Later, if detection proves insufficient (goal 004 deepens detection) |
| Editing a manifest while keeping comments and custom formatting | Revisit under ADR-005 if people need both comments and the command |
| Configuration outside the repository, such as per-user settings | Later; Vegapunk reads no environment variables (Spec 000) |
| Profiles, policies, and checks configuration | Goals 007 and 008 |
| A command that prints only the decisions | `vegapunk project` already shows them |
| Locking against concurrent commands | Outside the threat model (section 2) |
| Preserving access control lists, extended attributes, and file flags of the manifest | Documented as not preserved (ADR-005) |

## 4. Definitions

| Term | Meaning |
|---|---|
| Excluded directory | A directory, named by a path relative to the project directory, that detection does not enter. |
| Canonical manifest | The exact bytes Vegapunk writes for a set of decisions (001-MAN-06). A manifest stays canonical only while it has those exact bytes; comments or other formatting make it non-canonical. |
| Change | One of the four `config` actions: set the layout, clear it, add an excluded directory, remove one. A change is in effect when the manifest's decisions already match it. |

Terms defined in Spec 001 keep their meaning.

## 5. Requirements

Test names follow Spec 001's rule. Where an earlier spec uses the same prefix (CLI, DOC, DET, INI, PRJ, FS), the name starts with `s002_`, for example `s002_det_01_...`.

### 5.1 Configuration format

| ID | Requirement |
|---|---|
| 002-CFG-01 | The manifest may have a `detection` table with an `exclude` key: an array of strings, each an excluded directory. `detection` must be a table and `exclude` an array of strings; no other key is allowed in `detection` (001-MAN-04 still applies). The schema stays 0. |
| 002-CFG-02 | An excluded directory is a relative path of 1 to 255 characters, with components separated by `/`. It has no empty component, no `.` or `..` component, no leading or trailing `/`, and no control character. A manifest that breaks this, or lists a path twice, is invalid (001-PRJ-05), with the position of the offending value. Spec 003 narrows this rule: a path has no Unicode bidirectional formatting character either (003-REP-03). |
| 002-CFG-03 | Vegapunk writes `exclude` sorted by bytes, each path once, and leaves the `detection` table out when nothing is excluded. The same decisions always produce the same bytes (001-MAN-06). |
| 002-CFG-04 | Vegapunk never writes a manifest larger than 64 KiB, the limit it reads (001-MAN-01). A request whose manifest would be larger is a usage error (2) and writes nothing. |

### 5.2 Detection

| ID | Requirement |
|---|---|
| 002-DET-01 | Detection never enters an excluded directory. Its entry still counts once against the entry budget, as a skipped directory does (001-DET-05), and nothing below it counts or can be a gap. Paths are compared exactly, byte for byte (001-DET-06). |
| 002-DET-02 | Excluding a path that does not exist, that is not a directory, or that detection skips already has no effect on detection and is not an error. Exclusion applies to directories only: a root file such as `Cargo.toml` is read as before, even if its name is excluded. |

### 5.3 `vegapunk init`

| ID | Requirement |
|---|---|
| 002-INI-01 | `vegapunk init --exclude <PATH>` may be given several times; a path given twice is recorded once. Each path follows 002-CFG-02; an invalid one is a usage error (2). The paths are recorded in the manifest and applied to the detection that settles the layout. |
| 002-INI-02 | When `init` cannot decide the layout, its message also says that directories that are not part of the project, such as test fixtures, can be excluded with `--exclude <directory>`. It does not guess which. Every suggested command repeats the `--name` given and every excluded directory given, sorted and each once, as `--exclude=` options, quoted for a POSIX shell. |
| 002-INI-03 | When several problems apply, `init` reports only the first, in this order: invalid arguments (000-CLI-04); the current directory cannot be read; an invalid project name; an invalid excluded directory, in the order given; a manifest larger than 64 KiB (002-CFG-04); an existing `.vegapunk`; a project directory that cannot be listed; an undecided layout. This extends 001-INI-08. |

### 5.4 `vegapunk config`

| ID | Requirement |
|---|---|
| 002-CMD-01 | `vegapunk config set layout <single\|monorepo>`, `vegapunk config unset layout`, `vegapunk config add exclude <PATH>`, and `vegapunk config remove exclude <PATH>` each make one change to the manifest of the current directory. An unknown action, key, or layout value, or a missing argument, is a usage error (2). |
| 002-CMD-02 | The command reads and validates the manifest as `vegapunk project` does, with the same errors and exit codes (001-PRJ-04, 001-PRJ-05, 001-FS-01). A path that breaks 002-CFG-02 is a usage error (2). |
| 002-CMD-03 | A change already in effect (setting the current layout, clearing an unset layout, adding a path already excluded, removing one that is not) writes nothing, opens nothing for writing, says so, and exits with the success code (0). This holds whatever the form of the manifest. |
| 002-CMD-04 | Any other change rewrites the manifest only if it is canonical. Otherwise it changes nothing and exits with the runtime-error code (3). Its message says that the file differs from the form Vegapunk writes, that rewriting it would lose that difference, and the change to make by hand, worded so that it applies to any valid TOML form of the manifest. |
| 002-CMD-05 | The rewrite goes through a new temporary file inside `.vegapunk` and a rename, and is flushed to disk before success, so the manifest is never partially written. The new manifest keeps the old one's read, write, and execute permission bits; the temporary file has them before any byte is written. Setuid, setgid, and sticky bits are not kept. Vegapunk never publishes a manifest it cannot open for reading. If anything already exists at the temporary file's path, the command changes nothing, removes nothing, says how to recover, and exits with code 3. |
| 002-CMD-06 | The command refuses to replace a manifest that has other hard links, or whose owner or group differs from that of a file the command creates, because replacing it would change them. It changes nothing, shows the change to make by hand, and exits with code 3. |
| 002-CMD-07 | On success, it prints one line that names the file and the change, for example `Updated .vegapunk/project.toml: layout = "monorepo"`, and exits with code 0. |
| 002-CMD-08 | A failure says that the change was made when it was; a failure that does not say so changed nothing. A failure before the rename leaves the manifest unchanged and the temporary file removed; if it cannot be removed, the message names it, and every later `config` that would write reports it until it is removed. A failure after the rename (flushing `.vegapunk` to disk, or writing the success line) exits with code 3 and says that the change was made, and, if it was not flushed, that it may not survive a crash; running the same command again then reports the change in effect. Running the same command again is always safe: it makes at most the one change asked for, and a refusal repeats until its cause is removed. If `config` is killed, for example by a signal or a file-size limit, the manifest is the old one or the new one, never partial, and a temporary file may remain. |
| 002-CMD-09 | When several problems apply, `config` reports only the first, in this order: invalid arguments; an invalid path; the current directory cannot be read; a missing or invalid manifest; a change already in effect (reported as success, 002-CMD-03); a manifest larger than 64 KiB (002-CFG-04); a manifest that is not canonical; other hard links; an existing temporary file; a different owner or group, known only once the temporary file exists (002-CMD-06). |

### 5.5 Reports

| ID | Requirement |
|---|---|
| 002-PRJ-01 | When directories are excluded, the text report lists them on an `Excluded:` line after the `Layout:` lines, each path in double quotes with `"` and `\` escaped, separated by `, `. The JSON report always has `detection.excluded`, the sorted list of excluded paths, before `detection.complete`. The JSON format version stays 0. |
| 002-PRJ-02 | When the layout is undecided, the text report's advice names `vegapunk config set layout single`, `vegapunk config set layout monorepo`, and `vegapunk config add exclude <directory>`, instead of an edit by hand. |
| 002-PRJ-03 | When `.vegapunk` is a directory without `project.toml`, `project` and `config` say so, and that if an earlier `vegapunk init` was interrupted, `.vegapunk` can be removed and `init` run again. The exit code stays 3 (001-PRJ-04). |

### 5.6 Filesystem safety

| ID | Requirement |
|---|---|
| 002-FS-01 | `vegapunk config` replaces no file other than `.vegapunk/project.toml`, and only after reading it as a regular file through a `.vegapunk` that is a directory (001-FS-01) and confirming that it is canonical. It creates no file other than its temporary file, which it removes when it fails before the rename. It never removes or changes anything it did not create. 001-FS-04 holds for every other file. |

### 5.7 Command line and documentation

| ID | Requirement |
|---|---|
| 002-CLI-01 | `vegapunk --help` lists `config`. `vegapunk config --help` lists its four actions, and each action has its own help. `vegapunk config` alone prints its help on standard error and exits with code 2, as `vegapunk` alone does. A path that starts with `-` can be given as `--exclude=-x` or after `--`, as in `vegapunk config add exclude -- -x`. Spec 001's command-line requirements still hold. |
| 002-DOC-01 | `docs/project.md` documents the `detection` table, the exclusion rules, and the canonical-manifest rule; `docs/cli.md` documents `config`, `init --exclude`, the order of checks, and the outcome of each failure; ADR-005 records the update rule and amends ADR-004 rule 6; `AGENTS.md`, `docs/architecture.md`, `docs/security.md`, the roadmap, and the README's help transcript describe the new behavior. |

## 6. Acceptance criteria

`T` is a tree with `Cargo.toml` (containing `[package]`) at the root and `tests/fixtures/app/package.json` below it: two directories with projects and no workspace file, so its layout is ambiguous.

| ID | Scenario | Expected result | Verifies |
|---|---|---|---|
| AC-001 | `vegapunk init --exclude tests/fixtures` in a directory `acme` holding `T` | Exit 0; the manifest's bytes are exactly the header, `schema = 0`, `[project]` with `name = "acme"`, and `[detection]` with `exclude = ["tests/fixtures"]`; the report's layout is `single`, detected from `Cargo.toml`, and it lists `Excluded:  "tests/fixtures"`; `tests/fixtures/app` is not a component | 002-CFG-01, 002-CFG-03, 002-DET-01, 002-INI-01, 002-PRJ-01 |
| AC-002 | `vegapunk init --name 'my app' --exclude docs` in `T` | Exit 2, nothing written; the message suggests `--exclude <directory>`, and both `--layout` commands repeat `--name='my app' --exclude='docs'` | 002-INI-02 |
| AC-003 | `vegapunk init --exclude X` for each of `../x`, `/abs`, `a//b`, `a/`, `./a`, `a/./b`, an empty path, a 256-character path, a path with a tab, and a non-UTF-8 path; and the same through `config add exclude` | Exit 2 for each, with the reason, and nothing written or changed. A 255-character path is accepted. | 002-CFG-02, 002-INI-01, 002-CMD-02 |
| AC-004 | After `init` (no layout, no exclusion), run in turn `config set layout monorepo`, `config add exclude examples`, `config add exclude docs`, `config remove exclude examples`, `config remove exclude docs`, `config unset layout`, running `vegapunk project --json` after each | Each exits 0 and prints its line; each intermediate manifest has exactly the canonical bytes of its decisions; each report shows them; the final bytes equal the first | 002-CMD-01, 002-CMD-07, 002-CFG-03, 002-PRJ-01 |
| AC-005 | Each of the four changes when already in effect, on a canonical manifest, on one with a comment, and with a file at the temporary path | Exit 0 and the `No change:` line for each; the manifest's bytes and modification time unchanged; the temporary path untouched | 002-CMD-03, 002-CMD-09 |
| AC-006 | A comment added to the manifest, then `config set layout single`; the same with `project = { name = "acme" }` as an inline table | Exit 3; the manifest unchanged; the message says the file differs from the form Vegapunk writes and gives `in the project table, set layout = "single"` | 002-CMD-04 |
| AC-007 | `config set layout single` with no `.vegapunk`, with `.vegapunk` but no manifest, an invalid manifest, a symbolic-link manifest, a `.vegapunk` that is a file, and an existing file, directory, or dangling symbolic link at `.vegapunk/project.toml.tmp` | Exit 3 each; nothing changed or removed; the `.vegapunk`-without-manifest message suggests removing `.vegapunk` after an interrupted `init`; the temporary-path message says to remove it | 002-CMD-02, 002-CMD-05, 002-PRJ-03, 002-FS-01 |
| AC-008 | `config`, `config set`, `config set layout`, `config set layout both`, `config set colour x`, `config add exclude`, `config add exclude ../x` with no manifest | Exit 2 each, the last one for the path, not the missing manifest | 002-CLI-01, 002-CMD-01, 002-CMD-09 |
| AC-009 | A manifest excluding a path that does not exist, a file, `node_modules`, and `Cargo.toml` | `vegapunk project` exits 0 and its detection equals that without the exclusions | 002-DET-02 |
| AC-010 | Paired trees at the entry budget: one with exactly the budget, including an excluded directory holding many entries; one with one entry more. An excluded directory that cannot be listed. | The first is complete, the second incomplete; the excluded unreadable directory produces no gap | 002-DET-01 |
| AC-011 | `vegapunk project --json` and `vegapunk init --json` with no exclusion and with `["b", "a"]` given out of order | `detection.excluded` is `[]` or `["a", "b"]`, and comes before `detection.complete` in the raw output | 002-PRJ-01 |
| AC-012 | `init` with exclusions whose manifest is exactly 64 KiB, and with one byte more; `config add exclude` that would cross the limit | 64 KiB is written and reads back; one more is exit 2 with nothing written; `config` leaves the manifest unchanged with exit 2 | 002-CFG-04, 002-INI-03 |
| AC-013 | A manifest with mode `0600` (and one with `0640`) changed by `config` under umask `022` | The new manifest has the same mode | 002-CMD-05 |
| AC-014 | A manifest with a second hard link; a manifest whose group was changed to another group of the user | Exit 3, nothing changed, the change to make by hand shown | 002-CMD-06 |
| AC-015 | `config` where flushing `.vegapunk` fails after the rename, and where writing the success line fails | Exit 3; the message says the change was made (and may not survive a crash, in the first case); the manifest holds the change; running the command again exits 0 with `No change:` | 002-CMD-08 |
| AC-016 | A failure before the rename | Exit 3, the manifest unchanged, no temporary file left | 002-CMD-08, 002-FS-01 |
| AC-017 | `vegapunk project` on an ambiguous tree with a manifest that has no layout | The advice names the three `config` commands | 002-PRJ-02 |
| AC-018 | Quality gates, traceability, and evaluations | `scripts/check` and CI pass; every requirement has a test named after it; mutation testing and coverage are recorded in `review.md`; an independent review is recorded | All |

## 7. Edge cases

- `exclude` names a symbolic link: detection never follows links anyway; excluding it changes nothing.
- `exclude` names a directory that detection skips already, such as `node_modules` or any hidden directory: valid, no effect.
- `exclude` names a parent of another excluded path: both are kept as written; the parent wins in detection.
- Case: `Tests/fixtures` does not exclude `tests/fixtures`, even on a case-insensitive filesystem, because paths are compared as bytes (001-DET-06). Likewise, a directory spelled `.Vegapunk` is not the root `.vegapunk` for the entry budget, so it costs one entry; being hidden, it is never entered.
- The workspace file at the root still counts when its members are excluded. Excluding every member but one can leave the layout undecided; `vegapunk config set layout` then decides it.
- The manifest has `exclude = []` or an empty `[detection]`, written by hand: valid, but not canonical, so `vegapunk config` refuses any change that writes, until the empty table is removed.
- `config remove exclude` for a path that is not excluded: exit 0, `No change:` (002-CMD-03).
- A path given twice to `init --exclude`: recorded once (002-INI-01).
- A path that starts with `-`: accepted, given as `--exclude=-x` or after `--` (002-CLI-01).
- Two `config` commands at once: outside the threat model (section 2).

## 8. Definition of done

- Every acceptance criterion passes, with evidence in `review.md`.
- An independent review is recorded, and every finding is fixed or explicitly accepted.
- ADR-005 is accepted, or rejected and this spec updated.
