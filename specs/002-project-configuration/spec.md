# Spec 002 — Project Configuration

| Field | Value |
|---|---|
| Status | Approved under the maintainer's delegation (2026-12-04) |
| Phase | 01 — Project Inception |
| Goal | Goal 003 — Project Configuration |
| Target release | Part of v0.1 (Project Foundation; see the [roadmap](../../docs/roadmap.md#3-releases)) |
| Depends on | [Spec 001](../001-project-manifest/spec.md); [ADR-004](../../docs/adr/004-project-manifest.md) |
| Decisions | [ADR-005](../../docs/adr/005-manifest-updates.md) (proposed, introduced by this spec) |
| Plan | [plan.md](plan.md) |
| Tasks | [tasks.md](tasks.md) |

## 1. Goal

Let a project record the decisions that detection cannot make, and let people and agents change those decisions through Vegapunk, safely, instead of editing the manifest by hand.

## 2. Context

- **Scope set under delegation.** On 2026-12-04 the maintainer asked Claude to decide what it can. The roadmap names this increment but not its content, and research R10 fixes only the format (TOML) and the location (`.vegapunk/`). Claude chose the smallest scope that existing behavior already needs:
  - Spec 001 documents a known gap: test fixtures and examples count as components and can make the layout ambiguous. A project needs to say which directories are not part of it.
  - After `init`, the only way to record a decision is to edit `.vegapunk/project.toml` by hand. Agents drive Vegapunk through its command line (ADR-001, rule 5), and the adaptive interview of goal 005 will record its answers the same way, so decisions need a command that validates them.
- **The first change to an existing file.** Until now Vegapunk only created files. ADR-004 rule 7 says it never rewrites a manifest as a side effect; this spec adds an explicit command, under the rules of ADR-005.
- **Schema 0 stays unstable** (ADR-004). Adding the `[detection]` table does not change the schema number; release notes explain it.

## 3. Scope

### In scope

- An optional `[detection]` table in the manifest, with an `exclude` list of directories that detection does not enter.
- `vegapunk init --exclude <PATH>`, repeatable.
- `vegapunk config`, which sets or clears the layout and adds or removes excluded directories.
- The excluded directories in both reports.

### Out of scope

| Excluded | Where it belongs |
|---|---|
| Declaring components or technologies by hand | Later, if detection proves insufficient (goal 004 deepens detection) |
| Editing a manifest while keeping comments and custom formatting | Revisit under ADR-005 if people need both comments and the command |
| Configuration outside the repository, such as per-user settings | Later; Vegapunk reads no environment variables (Spec 000) |
| Profiles, policies, and checks configuration | Goals 007 and 008 |
| A command that prints only the decisions | `vegapunk project` already shows them |

## 4. Definitions

| Term | Meaning |
|---|---|
| Excluded directory | A directory, named by a path relative to the project directory, that detection does not enter. |
| Canonical manifest | The exact bytes Vegapunk writes for a set of decisions (001-MAN-06). A manifest edited by hand stays canonical only if it still has those exact bytes. |

Terms defined in Spec 001 keep their meaning.

## 5. Requirements

Test names follow Spec 001's rule. Where an earlier spec uses the same prefix (CLI, DOC, DET, INI, PRJ, FS), the name starts with `s002_`, for example `s002_det_01_...`.

### 5.1 Configuration format

| ID | Requirement |
|---|---|
| 002-CFG-01 | The manifest may have a `[detection]` table with an `exclude` key: an array of strings, each an excluded directory. No other key is allowed in `[detection]` (001-MAN-04 still applies). The schema stays 0. |
| 002-CFG-02 | An excluded directory is a relative path of 1 to 255 characters, with components separated by `/`. It has no empty component, no `.` or `..` component, no leading or trailing `/`, no control character, and is not `.vegapunk`. A manifest that breaks this, or lists a path twice, is invalid (001-PRJ-05). |
| 002-CFG-03 | Vegapunk writes `exclude` sorted by bytes, each path once, and leaves `[detection]` out when nothing is excluded. The same decisions always produce the same bytes (001-MAN-06). |

### 5.2 Detection

| ID | Requirement |
|---|---|
| 002-DET-01 | Detection never enters an excluded directory. Its entry still counts once against the entry budget of its parent, as a skipped directory does (001-DET-05). Paths are compared exactly, byte for byte (001-DET-06). |
| 002-DET-02 | Excluding a path that does not exist, or that is not a directory, has no effect on detection and is not an error. |

### 5.3 `vegapunk init`

| ID | Requirement |
|---|---|
| 002-INI-01 | `vegapunk init --exclude <PATH>` may be given several times. Each path follows 002-CFG-02; an invalid one is a usage error (2), checked with the name (001-INI-08). The paths are recorded in the manifest and applied to the detection that settles the layout. |
| 002-INI-02 | When `init` cannot decide the layout, its message also says that directories that are not part of the project, such as test fixtures, can be excluded with `--exclude <directory>`. It does not guess which. |

### 5.4 `vegapunk config`

| ID | Requirement |
|---|---|
| 002-CMD-01 | `vegapunk config set layout <single\|monorepo>`, `vegapunk config unset layout`, `vegapunk config add exclude <PATH>`, and `vegapunk config remove exclude <PATH>` change one decision in the manifest of the current directory. |
| 002-CMD-02 | The command reads and validates the manifest as `vegapunk project` does, with the same errors and exit codes (001-PRJ-04, 001-PRJ-05, 001-FS-01). An invalid key or value is a usage error (2). |
| 002-CMD-03 | It rewrites the manifest only if the manifest is canonical. Otherwise it changes nothing, says that the manifest was edited by hand, shows the exact change to make by hand, and exits with the runtime-error code (3). |
| 002-CMD-04 | The rewrite goes through a temporary file inside `.vegapunk` and a rename, and is flushed to disk before success, so the manifest is never partially written. If the temporary file already exists, for example after an interrupted command, it changes nothing and says to remove it, with exit code 3. |
| 002-CMD-05 | A change that would not change the decisions (setting the current layout, adding a path already excluded, removing one that is not) writes nothing, says so, and exits with the success code. |
| 002-CMD-06 | On success, it prints one line that names the file and the change, for example `Updated .vegapunk/project.toml: layout = "monorepo"`. |

### 5.5 Reports

| ID | Requirement |
|---|---|
| 002-PRJ-01 | When directories are excluded, the text report lists them on an `Excluded:` line after the `Layout:` line. The JSON report always has `detection.excluded`, the sorted list of excluded paths, before `detection.complete`. The JSON format version stays 0. |

### 5.6 Filesystem safety

| ID | Requirement |
|---|---|
| 002-FS-01 | `vegapunk config` replaces no file other than `.vegapunk/project.toml`, and only after reading it as a regular file and confirming it is canonical. It creates no other file except its temporary file, which it removes on failure. 001-FS-04 holds for every other file. |

### 5.7 Command line and documentation

| ID | Requirement |
|---|---|
| 002-CLI-01 | `vegapunk --help` lists `config`, and `vegapunk config --help` lists its four actions. Spec 001's command-line requirements still hold. |
| 002-DOC-01 | `docs/project.md` documents `[detection]`, the exclusion rules, and the canonical-manifest rule; `docs/cli.md` documents `config` and `init --exclude`; ADR-005 records the update rule; `AGENTS.md`, `docs/architecture.md`, `docs/security.md`, and the roadmap describe the new behavior. |

## 6. Acceptance criteria

| ID | Scenario | Expected result | Verifies |
|---|---|---|---|
| AC-001 | `vegapunk init --exclude tests/fixtures` where `Cargo.toml` is at the root and `tests/fixtures/app/package.json` below it | Exit 0; layout `single`; the manifest has `[detection]` with `exclude = ["tests/fixtures"]`; the report lists `Excluded:  tests/fixtures` | 002-CFG-01, 002-CFG-03, 002-DET-01, 002-INI-01, 002-PRJ-01 |
| AC-002 | `vegapunk init` in the same tree without `--exclude` | Exit 2, nothing written; the message suggests `--exclude <directory>` as well as `--layout` | 002-INI-02 |
| AC-003 | `vegapunk init --exclude ../x`, `--exclude /abs`, `--exclude a//b`, `--exclude .vegapunk` | Exit 2 for each, nothing written | 002-CFG-02, 002-INI-01 |
| AC-004 | After `init`, run `config set layout monorepo`, `config add exclude examples`, `config remove exclude examples`, `config unset layout` | Each exits 0 and prints the change; afterwards the manifest's bytes equal those of a fresh `init` | 002-CMD-01, 002-CMD-06, 002-CFG-03 |
| AC-005 | Repeat a change that is already in effect | Exit 0, "already" message, the file's bytes and modification are unchanged | 002-CMD-05 |
| AC-006 | Add a comment to the manifest by hand, then run `config set layout single` | Exit 3, the manifest unchanged, the message shows the line to add | 002-CMD-03 |
| AC-007 | `config` with no manifest, an invalid manifest, a symbolic-link manifest, and a stale `.vegapunk/project.toml.tmp` | Exit 3 each, nothing changed | 002-CMD-02, 002-CMD-04, 002-FS-01 |
| AC-008 | `config set layout both`, `config set colour x`, `config add exclude ../x` | Exit 2 each | 002-CMD-02, 002-CFG-02 |
| AC-009 | A manifest with an excluded path that does not exist, and one that names a file | `vegapunk project` exits 0; detection unchanged | 002-DET-02 |
| AC-010 | A tree whose root has the entry budget's last entry as an excluded directory with many files inside | Detection is complete: the excluded directory counts once | 002-DET-01 |
| AC-011 | `vegapunk project --json` with and without excluded directories | `detection.excluded` is present, sorted, before `detection.complete` | 002-PRJ-01 |
| AC-012 | Quality gates, traceability, and evaluations | `scripts/check` and CI pass; every requirement has a test named after it; mutation testing and coverage are recorded; an independent review is recorded | All |

## 7. Edge cases

- `exclude` names a symbolic link: detection never follows links anyway; excluding it changes nothing.
- `exclude` names a directory that detection skips already, such as `node_modules`: valid, no effect.
- `exclude` names a parent of another excluded path: both are kept as written; the parent wins in detection.
- Case: `Tests/fixtures` does not exclude `tests/fixtures`, even on a case-insensitive filesystem, because paths are compared as bytes (001-DET-06).
- The manifest has `exclude = []` or an empty `[detection]`, written by hand: valid, but not canonical, so `vegapunk config` refuses to rewrite it until the empty table is removed.
- `config remove exclude` for a path that is not excluded: exit 0, "not excluded" message (002-CMD-05).
- A name that is not valid UTF-8 in `--exclude` or `config ... exclude`: usage error (2).

## 8. Definition of done

- Every acceptance criterion passes, with evidence in `review.md`.
- An independent review is recorded, and every finding is fixed or explicitly accepted.
- ADR-005 is accepted, or rejected and this spec updated.
