# Spec 001 — Technical Plan

This plan describes how to meet [spec.md](spec.md). Decisions that are hard to reverse live in [ADR-004](../../docs/adr/004-project-manifest.md). Spec 000's decisions still apply unless a section below changes them.

## 1. Prerequisites

Spec 000's prerequisites are unchanged. ADR-003 was accepted on 2026-12-04 (spec Q1).

## 2. Modules

R10 recommends a pragmatic ports-and-adapters split: types and rules that know nothing about the filesystem or the CLI, application code that coordinates them, infrastructure that touches the filesystem, and an interface layer. Here that split is logical, one module per responsibility in the single package, not separate crates.

| File | Layer | Responsibility | Requirements |
|---|---|---|---|
| `src/main.rs` | Boundary | Passes the arguments, the current directory, and the standard streams to `cli::run`. Still no logic. | 000-ENG-01 |
| `src/cli.rs` | Interface | The command-line definition, dispatch, and writing of output. | 001-CLI-01 to 001-CLI-05 |
| `src/error.rs` | Interface | `Error`, with new variants, and `Status`, unchanged. | 001-CLI-02 |
| `src/project.rs` | Application | `init` and `show`: read or create the manifest, run detection, and build the report. | 001-INI-*, 001-PRJ-01 |
| `src/manifest.rs` | Domain | The manifest type, parsing and validation from bytes, and rendering to bytes. No I/O. | 001-MAN-* |
| `src/detect.rs` | Domain | The marker table, the classification of a listing into components, and the layout rule. No I/O. | 001-DET-02 to 001-DET-04, 001-DET-06 |
| `src/report.rs` | Interface | The report, rendered as text or as JSON. | 001-PRJ-02, 001-PRJ-03, 001-FS-02 |
| `src/files.rs` | Infrastructure | The only module that touches the filesystem: the bounded directory walk, reading the manifest, and creating it safely. | 001-DET-01, 001-DET-05, 001-DET-07, 001-INI-04 to 001-INI-06, 001-FS-01 |

Keeping all filesystem access in `src/files.rs` lets the domain modules be tested exhaustively in memory, and lets a lint enforce the boundary (D-10).

`main.rs` gains one statement: it reads the current directory with `std::env::current_dir()` and passes the `io::Result` to `cli::run`. Failing to read the current directory becomes a runtime error only when a command needs it, so `--help` and `--version` keep working in a deleted directory.

## 3. Technical decisions

### D-01 · Dependencies

| Crate | Kind | Justification |
|---|---|---|
| `serde` 1.0 with `derive` | runtime | Typed reading of the manifest with unknown keys rejected (`deny_unknown_fields`), and typed JSON output. |
| `toml` 1.2, with only the features needed to parse and write | runtime | Parses and writes the manifest (ADR-004). Its errors carry a byte span, from which Vegapunk computes the line and column. |
| `serde_json` 1.0 | runtime | Writes the JSON report, and reads the `workspaces` field of a root `package.json`. |

All three are MIT OR Apache-2.0 and already allowed by `deny.toml`. Their dependencies (`serde_spanned`, `toml_datetime`, `toml_parser`, `toml_writer`, `winnow`, `itoa`, `memchr`, `ryu`) are checked by the same gate. `serde_derive` brings `syn`, `quote`, and `proc-macro2` into the build. They run at compile time only and are not part of the binary.

Rejected:

- **`toml_edit`:** it preserves formatting and comments when editing a file. Vegapunk never edits a manifest (ADR-004, rule 7).
- **A hand-written TOML writer:** escaping is easy to get wrong, and the `toml` crate is needed for reading anyway.
- **`tempfile` at runtime:** see D-04. It stays a dev dependency.
- **`walkdir`:** the walk needs its own sorting, limits, and skip rules, which leave little for `walkdir` to do. About forty lines of standard library code.
- **`ignore`:** it applies `.gitignore` rules, which this spec leaves out (Goal 004).
- **A YAML parser:** the presence of `pnpm-workspace.yaml` is enough evidence; its contents are not needed.
- **`uuid` or any other source of project identifiers:** no requirement needs a project ID yet (P10). Who changed a decision is recorded by Git (ADR-004, rule 3).

### D-02 · Manifest format

The file `vegapunk init` writes, byte for byte, for the name `acme` and no layout decision:

```toml
# Vegapunk project manifest. Format: docs/project.md in the Vegapunk repository.
schema = 0

[project]
name = "acme"
```

With a decision, `layout = "monorepo"` follows `name`. Rendering uses `toml` serialization of a struct, so key order and escaping are fixed (001-MAN-06). The header comment is a constant.

Reading happens in five steps, so each failure gets the most useful message:

1. Check with `symlink_metadata` that `.vegapunk` is a directory and `.vegapunk/project.toml` is a regular file. Anything else, a symbolic link included, is refused before anything is opened, so a FIFO cannot block the read (001-FS-01, 001-FS-03). Open the file, check again on the open handle that it is a regular file, and read at most 64 KiB plus one byte. More than 64 KiB is an error (001-MAN-01).
2. Decode as UTF-8.
3. Parse as a generic TOML table.
4. Check `schema` before anything else. A missing or non-integer `schema`, or a value other than 0, gets a message about the schema, never one about unknown keys. A manifest written by a future Vegapunk is therefore reported as "schema 1 is not supported; this version reads schema 0" (001-MAN-02).
5. Parse the original text again, this time into the typed manifest with `deny_unknown_fields` at every level, so errors keep their position. Then validate the name (001-MAN-03, 001-MAN-04). A name that breaks the rules here is an invalid manifest (exit code 3), not an invalid argument.

Diagnostics come from the `toml` error's message and byte span. Vegapunk computes the line and column from the span (both counted from 1, the column in characters). It never prints the error's `Display` form, because that reproduces the offending source line (001-PRJ-05). Keys and values quoted in a message are escaped and cut to 100 characters.

Name rules (001-MAN-03): 1 to 100 Unicode scalar values, no control characters (`char::is_control`), and no leading or trailing whitespace (`char::is_whitespace`).

### D-03 · Exit codes

Following [ADR-003](../../docs/adr/003-exit-code-contract.md) and the classification in [Spec 000 plan D-03](../000-foundation/plan.md#d-03--error-model-and-exit-codes):

- **Usage error (2):** the invocation has to change. That covers invalid options, an invalid name, and an undecided layout, which is a required answer that is missing.
- **Runtime error (3):** something outside the invocation prevents the operation, namely the state of the directory or an I/O failure. That covers an existing `.vegapunk`, a missing or invalid manifest, a `.vegapunk` or manifest of the wrong file type, a project directory that cannot be listed, and failed reads or writes.

A name is classified by where it comes from: from `--name` or the directory, it is part of the invocation (2); from an existing manifest, it is part of an invalid manifest (3).

`init` checks in the order of 001-INI-08, cheapest and most fundamental first: the arguments, the name, an existing `.vegapunk`, listing the project directory, then the layout. Answering the layout question would not help while `.vegapunk` exists, so that is reported first. `project` checks the manifest before it runs detection.

`docs/cli.md` gets these examples in the description of each code. ADR-003 itself does not change.

### D-04 · Creating the manifest safely

Using only the standard library. Before anything is created, `init` validates the name, checks with `symlink_metadata` that nothing named `.vegapunk` exists (a dangling link counts, 001-INI-04), runs detection, settles the layout, and builds the report. Then:

1. `create_dir(".vegapunk")`. It fails if something appeared in the meantime, which is reported as in 001-INI-04.
2. Create `.vegapunk/project.toml.tmp` with `create_new`, write the manifest, and call `sync_all`.
3. Rename the temporary file to `.vegapunk/project.toml`.
4. Sync `.vegapunk`, then the project directory, so both new directory entries survive a crash (001-INI-05). Opening a directory and calling `sync_all` works on APFS (checked on 2026-12-04) and on Linux filesystems.
5. Write the report to standard output and flush it.
6. On any failure after step 1, including a failure to write or flush the report, remove the temporary file or the manifest by its exact name, then the directory with `remove_dir`, and report the cause with exit code 3 (001-INI-06). `remove_dir` removes only an empty directory, so clean-up can never delete something it did not create (001-FS-04). If it fails, the message names what is left.

Outcomes:

| Situation | Result |
|---|---|
| Success | Manifest written and synced, report written, exit code 0 |
| A failure Vegapunk detects | Nothing left, or the message names what is left; exit code 3. Standard output may hold part of the report. |
| A reader closes standard output early, or standard output is not open for writing | Not a failure (000-ROB-02, 000-CLI-07): the manifest stays, exit code 0 |
| `init` is killed | `.vegapunk` may remain without a manifest, with the temporary file, or with a complete manifest; never a partial `project.toml`. The next `init` refuses and says to remove `.vegapunk`. |
| Power loss after exit code 0 | The manifest survives (step 4) |

The directory is new and belongs to this invocation, so a fixed temporary name cannot collide with anything, and the rename cannot replace a file someone else wrote, under the assumption that no other process changes the project directory while `init` runs (spec section 2).

Rejected: `tempfile` at runtime. Random names add nothing in a fresh directory, and it would add about four crates to the binary. Rejected: writing `project.toml` directly, which can leave a partial file (security.md §5). Rejected: publishing with `hard_link` instead of `rename`, which would refuse to replace a file that another process created in those microseconds. It fails on filesystems without hard links, such as exFAT, to defend against a case the threat model excludes.

### D-05 · The walk

`files::walk(root, limits) -> io::Result<Listing>`:

- Iterative depth-first walk with an explicit stack, so a deep tree cannot overflow the call stack.
- Each directory is listed completely before any of its entries is used. Its entries are then sorted by the bytes of their names, and subdirectories are visited in that order, so the result does not depend on the order the operating system returns (001-DET-06).
- Types come from `DirEntry::file_type()`, which does not follow symbolic links. Symbolic links are neither visited nor reported (001-DET-01). Only regular files can be markers (001-DET-02).
- Skipped directories: every name that starts with `.`, and `node_modules`, `target`, `vendor`, `dist`, `build`, `__pycache__`, `venv`, `bin`, `obj`.
- Limits, passed in as a value so tests can use small ones, with the real values in one constant documented in `docs/project.md`:
  - **Entries:** at most 100,000. Every entry returned by listing a directory counts, hidden and skipped ones included, so the budget bounds the work actually done, not only the entries used. So do the entries of a directory that fails partway. An entry whose type cannot be read fails its directory, but the listing goes on, so the budget that directory uses does not depend on where the entry came (code review, round 2). The project's own `.vegapunk` does not count: `init` reports a detection made before creating it, and `project` must find the same (code review, finding 3). Learning that a directory passes the budget takes reading one entry more. The entries inside a skipped directory are never listed and do not count. If listing a directory would pass the budget, the walk stops there: that directory contributes no entries, no further directory is listed, and the gap names it. Whether a directory fits depends only on its entry count and on the directories visited before it in sorted order, so the result is the same whatever order entries are listed in. At most one directory's entries are held at a time beyond the budget's count. The budget also bounds the depth of the walk, so there is no separate depth limit: a depth limit that stopped silently would be a guess.
  - **File size:** at most 1 MiB is read from a file whose contents are checked, plus one byte to tell a larger file.
- The project directory itself must be listed: if that fails, the command fails with exit code 3 (001-DET-05). It is not a gap, because detection would have nothing to report.
- Gaps make detection incomplete, because each could hide a project marker or a workspace declaration (001-DET-05):
  - the entry limit was reached (the directory where it was reached);
  - a directory below the project directory could not be listed, or an error occurred while listing it or reading an entry's type. That directory contributes no entries, so a partial listing never depends on order;
  - a root `Cargo.toml` or `package.json` could not be opened or read, was not a regular file when opened, was over 1 MiB, or could not be parsed. It still counts as a project marker.
- Files are opened by the exact name the listing returned, so on a case-insensitive filesystem a file listed as `cargo.toml` is never read as `Cargo.toml`.
- The listing keeps the relative paths, as raw bytes, of regular files whose names match the marker table, plus the contents of a root `Cargo.toml` and `package.json` when they are within the size limit.

### D-06 · Markers

The table lives in `src/detect.rs` and is mirrored in `docs/project.md`. A unit test parses the marker tables of `docs/project.md` and checks that they list exactly the same markers and technologies as the code. A pattern such as `*.tf` matches the file-name extension. Matching is exact and case-sensitive.

**Project markers.** These define a component for the layout rule:

| Markers | Technology |
|---|---|
| `Cargo.toml` | Rust |
| `package.json` | Node.js |
| `deno.json`, `deno.jsonc` | Deno |
| `pyproject.toml`, `setup.py`, `setup.cfg`, `Pipfile`, `requirements.txt` | Python |
| `go.mod` | Go |
| `pom.xml` | Maven |
| `build.gradle`, `build.gradle.kts` | Gradle |
| `*.csproj`, `*.fsproj`, `*.vbproj`, `*.sln` | .NET |
| `Gemfile` | Ruby |
| `composer.json` | PHP |
| `mix.exs` | Elixir |
| `pubspec.yaml` | Dart |
| `Package.swift` | Swift |
| `CMakeLists.txt` | CMake |
| `build.zig` | Zig |

**Technology markers.** These add a technology to their directory but do not count for the layout:

| Markers | Technology |
|---|---|
| `tsconfig.json` | TypeScript |
| `package-lock.json` | npm |
| `yarn.lock` | Yarn |
| `pnpm-lock.yaml`, `pnpm-workspace.yaml` | pnpm |
| `bun.lock`, `bun.lockb` | Bun |
| `poetry.lock` | Poetry |
| `uv.lock` | uv |
| `Dockerfile`, `Containerfile`, `compose.yaml`, `compose.yml`, `docker-compose.yaml`, `docker-compose.yml` | Containers |
| `*.tf` | Terraform |
| `Chart.yaml` | Helm |
| `nx.json` | Nx |
| `turbo.json` | Turborepo |
| `lerna.json` | Lerna |
| `rush.json` | Rush |
| `go.work` | Go |
| `MODULE.bazel`, `WORKSPACE`, `WORKSPACE.bazel` | Bazel |

**Workspace declarations,** checked at the project directory's root only. A file that does not meet its rule declares nothing:

- `pnpm-workspace.yaml`, `go.work`, `lerna.json`, `rush.json`: a regular file by that name. Their contents are not read. A declaration alone never decides the layout: project markers must also appear in at least two directories (D-07), which covers a `pnpm-workspace.yaml` used only for settings.
- `Cargo.toml`: a `[workspace]` table whose `members` is an array with at least one string. A bare `[workspace]`, an empty array, or an array with no string declares nothing. Cargo can still add members through path dependencies; such a repository has several directories with project markers and no declaration, so it is ambiguous, never misreported.
- `package.json`: a `workspaces` array with at least one string, or a `workspaces` object whose `packages` is such an array. A key that appears twice counts by its last value, as in npm.

Nx, Turborepo, and Bazel are reported as technologies but are not declarations: each also supports single-project repositories. Known gaps, documented in `docs/project.md`: Maven modules, Gradle multi-project builds, and Deno workspaces would need their contents parsed. When their modules have their own build files, as usual, the layout is ambiguous; a Gradle build whose subprojects have no build file of their own is reported as `single`.

Evidence: each technology in a component lists its marker files sorted by bytes. When several declarations are present, the layout's evidence lists all of them, sorted the same way. For pattern markers, text output shows the first file and the count of the others. JSON lists them all.

### D-07 · The layout rule

A pure function in `src/detect.rs`, from the listing to one of `Monorepo(declarations)`, `Single`, `NoProjects`, `Ambiguous(reason)`. The first matching row wins:

| Workspace declaration at the root | Detection complete | Directories with project markers | Result |
|---|---|---|---|
| Yes | Either | 2 or more | `Monorepo`, with the declarations as evidence |
| Either | No | Any | `Ambiguous(Incomplete)` |
| Yes | Yes | 0 or 1 | `Ambiguous(DeclaredWithoutProjects)` |
| No | Yes | 0 | `NoProjects`: nothing to decide yet, and no question is asked |
| No | Yes | 1 | `Single` |
| No | Yes | 2 or more | `Ambiguous(SeveralProjects)` |

`init` asks only for `Ambiguous`. With `NoProjects`, as in an empty directory or one that only has a `Dockerfile`, there is nothing to decide yet, and `init` succeeds without a layout (001-INI-03).

### D-08 · Command line

- clap builder, as in Spec 000 (D-02). The commands are `init` (`--name <NAME>`, `--layout <single|monorepo>`, `--json`) and `project` (`--json`).
- `disable_help_subcommand(true)`: there is no `help` command, only `--help` (001-CLI-01). `--version` stays on the top-level command only, which is clap's default for subcommands.
- `--name` is read as an `OsString`, so a name that is not valid UTF-8 reaches the name check (001-INI-02) instead of a generic parse error. The name is checked when `init` runs, so `init --name <bad> --help` prints help, as 000-CLI-04 reads arguments from left to right.
- `arg_required_else_help(true)` stays, so `vegapunk` with no arguments still prints usage to standard error with exit code 2 (000-CLI-03).
- **Revisiting Spec 000's known limitation on echoed newlines.** Spec 000 deferred escaping newlines and tabs in echoed input until the first option that takes a value. `--name` and `--layout` are those options. Recorded as 001-CLI-05:
  - The arguments as given are parsed first, and that parse alone decides the outcome: help, version, a command, or an error with its kind and exit code. Escaping changes only the text shown.
  - When that parse fails and some argument contains a control character, `cli::run` parses again with every control character replaced by its escaped form (`\n`, `\t`, `\u{1b}`), and shows the second error's text if it fails with the same error kind. A rendered clap error cannot be escaped afterwards, because its own line breaks are indistinguishable from those of the arguments.
  - Otherwise, for example because a backslash in a valid `--name` makes the second parse behave differently, it shows a short message of its own that names the error kind and lists the arguments, escaped, with the pointer to `--help` that 000-CLI-04 requires.
  - The forged-line example in `docs/cli.md` then shows `\n` instead of a new line, and the known limitation is removed.
- **The commands suggested for an undecided layout** (001-INI-03) repeat `--json` when it was given, and `--name` when it was given, written as `--name='...'`. The single quotes make the shell take the name literally (a `'` inside is written `'\''`), and the `=` form keeps a name that starts with `-` from being read as an option. A valid name has no control characters (001-MAN-03), so the suggestion cannot carry one.

### D-09 · Errors

New `Error` variants, each with one `Status`:

| Variant | Status |
|---|---|
| `InvalidName { shown, reason }`, for a name from `--name` or the directory | Usage |
| `LayoutUndecided(String)`, holding the text rendered by the report module (D-11) | Usage |
| `AlreadyExists { what }` | Runtime |
| `NoManifest` | Runtime |
| `InvalidManifest(manifest::Invalid)`, with the problem and its position, an invalid name inside the manifest included | Runtime |
| `WrongFileType { path, expected, found }`, for a `.vegapunk` that is not a directory or a manifest that is not a regular file, symbolic links included | Runtime |
| `Io { action, path, source }`, a project directory that cannot be listed included | Runtime |
| `LeftBehind { cause, left }`, when clean-up after a failure could not remove everything (001-INI-06) | Runtime |

`Display` renders the whole diagnostic, starting with `error:`, and escapes every control character in values that come from the repository or from arguments. `source()` exposes the underlying error where there is one.

### D-10 · Lints

Spec 000 left file access through `std::fs` to review. Now that Vegapunk touches files, a lint enforces the boundary:

- `clippy.toml` adds to `disallowed-types`: `std::fs::File`, `std::fs::OpenOptions`, `std::fs::DirBuilder`, `std::fs::ReadDir`, and `std::fs::DirEntry`.
- It adds to `disallowed-methods`: every free function of `std::fs`, and the `Path` methods that touch the filesystem: `read_dir`, `metadata`, `symlink_metadata`, `exists`, `try_exists`, `is_dir`, `is_file`, `is_symlink`, `canonicalize`, and `read_link`. Also `std::os::unix::fs::{symlink, chown, fchown, lchown, chroot}` and `std::env::set_current_dir`.
- `src/files.rs` alone allows them, with a module-level `#![allow]` and a comment that points to this plan.
- The lint covers the entry points listed, not every possible one, so review still checks that no other module reaches the filesystem. Inside `src/files.rs`, review checks that it never calls `remove_dir_all`, `File::create`, or `std::fs::write`, which could delete or overwrite user files. The module stays small enough to read in full.

The module-level allowance also lifts the process and network bans inside `src/files.rs`, so a test checks that the module's code names no process or network API (code review, finding 4).

Test code keeps its own allowances, as in Spec 000. `tests/cli.rs` and `tests/supply_chain.rs` already call free `std::fs` functions, so their allowances add `clippy::disallowed_methods`.

### D-11 · Output

**Text report** (001-PRJ-02). Columns are aligned by character count. Every value from the repository goes through the control-character escaping of D-09.

```
Project:   acme-platform
Manifest:  .vegapunk/project.toml (schema 0)
Layout:    monorepo, detected from pnpm-workspace.yaml

Components:
  .              Node.js      package.json
                 pnpm         pnpm-workspace.yaml
  apps/web       Node.js      apps/web/package.json
                 TypeScript   apps/web/tsconfig.json
  infra          Terraform    infra/main.tf (+3 more)
  services/api   Rust         services/api/Cargo.toml

Detection: complete
```

With several declarations, the layout line names them all: `monorepo, detected from lerna.json, pnpm-workspace.yaml`.

An incomplete detection lists its gaps under the `Detection:` line, for example `stopped at 100,000 entries in: vendor-src`, `could not read: secret`, and `could not parse: package.json`.

When the layout is undecided, the `Layout:` line says why, and how to decide: add `layout = "single"` or `layout = "monorepo"` to the `[project]` table of `.vegapunk/project.toml`. With nothing to decide yet, it says so. `init` prints `Created .vegapunk/project.toml` and an empty line before the report.

**Undecided layout during `init`** (001-INI-03), written to standard error with exit code 2:

```
error: cannot tell whether this directory is one project or a monorepo
Projects were found in more than one directory, and no workspace file declares them:
  .          Python    pyproject.toml
  frontend   Node.js   frontend/package.json
Answer with one of:
  vegapunk init --layout monorepo
  vegapunk init --layout single
```

The second line depends on the reason: projects in several directories with no declaration; a declaration with projects in fewer than two directories; or an incomplete detection, followed by its gaps. If `init` was called with `--name` or `--json`, the suggested commands repeat them (D-08).

**JSON report** (001-PRJ-03). Pretty-printed with two spaces and a final newline. Keys always present, in this order:

```json
{
  "version": 0,
  "project": { "name": "acme-platform", "manifest": ".vegapunk/project.toml", "schema": 0 },
  "layout": {
    "value": "monorepo",
    "source": "detection",
    "evidence": ["pnpm-workspace.yaml"],
    "undecided": null
  },
  "components": [
    {
      "path": "apps/web",
      "technologies": [
        { "name": "Node.js", "evidence": ["apps/web/package.json"] },
        { "name": "TypeScript", "evidence": ["apps/web/tsconfig.json"] }
      ]
    }
  ],
  "detection": { "complete": true, "gaps": [] }
}
```

- `layout.value` is `"single"`, `"monorepo"`, or `null`.
- `layout.source` is `"manifest"`, `"detection"`, or `null`.
- `layout.undecided` is `null`, `"no_projects"`, `"several_projects"`, `"declared_without_projects"`, or `"incomplete"`.
- `detection.gaps` lists what made detection incomplete, in a fixed order: `{ "kind": "entry_limit", "path": "..." }` (the directory where the limit was reached), then `{ "kind": "unreadable", "path": "..." }`, `{ "kind": "too_large", "path": "..." }`, and `{ "kind": "unparsable", "path": "..." }`, each sorted by path. `detection.complete` is true exactly when the list is empty.
- Components are sorted by the bytes of their paths, with `.` first. Technologies are sorted by name. Evidence is sorted by the bytes of its paths. Sorting happens before names that are not valid UTF-8 are shown with U+FFFD (001-FS-02).

### D-12 · Testing

| Layer | Covers |
|---|---|
| Unit tests in `src/manifest.rs` | Every MAN rule, the order of the five reading steps, positions and the absence of source lines in diagnostics, and exact bytes of the rendered manifest |
| Unit tests in `src/detect.rs` | The marker table against `docs/project.md`, components, every row of the layout table, and each declaration rule: bare `[workspace]`, `members = [42]`, empty and duplicate `workspaces` |
| Unit tests in `src/files.rs` | The walk with small limits: the budget counts skipped entries, a directory that would pass the budget contributes nothing, listing errors become gaps, and the project directory's own failure is an error |
| Unit tests in `src/project.rs` or `src/cli.rs` | `init` with an output writer that fails after part of the report and one that fails to flush: exit code 3 and no `.vegapunk` left (AC-017); the order of 001-INI-08 |
| Unit tests in `src/report.rs` | Exact text and JSON for fixed inputs, escaping of control characters in names, and ordering of names that are not valid UTF-8 |
| Property tests (`proptest`) | Arbitrary bytes as a manifest never panic. Rendering then parsing any valid name gives it back. Small trees created on disk in random orders give the same report through the real walk (AC-011), with a small number of cases to keep the suite fast. |
| Black-box tests (`tests/project.rs`) | Each acceptance criterion, in temporary directories built by helper functions; symbolic links, FIFOs, and unreadable directories on Unix; the entry limit with a directory of 100,001 empty files; a snapshot of the tree before and after each command |
| Spec 000 suites | Updated for the new help text and for 001-CLI-05 |

Fixtures are built in code inside temporary directories, never committed as files. Committed fixtures such as `tests/fixtures/app/package.json` would make Vegapunk's own layout ambiguous (AC-012).

The unreadable-directory test is skipped when it runs as root, because permissions do not stop root. The test detects this by checking whether the directory is still readable.

Evaluations at close-out, as for Spec 000: `cargo mutants`, `cargo llvm-cov`, and an independent cross-model review with Codex. One review round of this spec and plan before implementation, and up to two rounds on the code, decided now.

### D-13 · Documentation

| Document | Change |
|---|---|
| `docs/project.md` (new) | The manifest format, schema 0, the compatibility policy, and the detection rules: markers, declarations, skipped directories, and limits (001-DOC-01) |
| `docs/cli.md` | `init` and `project`, their options, text and JSON output, exit codes with examples, and the removed known limitation (001-DOC-02) |
| `docs/security.md` | The managed-repository boundary marked as crossed, with its controls, and the `std::fs` lint (001-DOC-03) |
| `docs/architecture.md` | New modules under the current implementation. The two decisions settled by ADR-004 leave the open list (001-DOC-03). |
| `docs/roadmap.md` | Goal 002 includes detection, Goal 004 keeps deeper discovery, and the release pipeline moves before v0.1 (001-DOC-03) |
| `docs/adr/README.md` | ADR-004 in the index (001-DOC-04) |
| `AGENTS.md` | The new modules, `docs/project.md`, and `tests/project.rs` in the repository map (001-DOC-05) |
| `README.md` | The `vegapunk --help` transcript, regenerated from the binary (001-DOC-02) |
| `.vegapunk/project.toml` | Vegapunk's own manifest (AC-012) |

## 4. Requirement coverage

| Requirement | Verified by |
|---|---|
| 001-MAN-01 to 001-MAN-06 | Unit tests in `src/manifest.rs`; the round-trip property test; AC-001, AC-007, AC-008 |
| 001-INI-01 to 001-INI-08 | `tests/project.rs`; unit tests of the failure clean-up with an injected failure and of the check order |
| 001-PRJ-01 to 001-PRJ-05 | `tests/project.rs`, with snapshots of the tree; unit tests in `src/report.rs` |
| 001-DET-01 to 001-DET-07 | Unit tests in `src/detect.rs`; the shuffled-listing property test; black-box tests with links, loops, and unreadable directories; review of `src/files.rs` |
| 001-FS-01 to 001-FS-04 | Black-box tests, including FIFOs and wrong file types; the escaping unit tests; property tests; review of `src/files.rs` for 001-FS-04 |
| 001-CLI-01 to 001-CLI-05 | `tests/cli.rs` and `tests/project.rs` |
| 001-DOC-01 to 001-DOC-05 | Review in `review.md`; the marker-table test against `docs/project.md` |

## 5. Risks

| Risk | Mitigation |
|---|---|
| False ambiguity, for example from test fixtures or examples | One `--layout` answers it once. The rule is documented. |
| A false `monorepo` from a declaration | Only package-manager workspace files count, only when they declare members where their contents are read, and only together with project markers in at least two directories. Nx, Turborepo, and Bazel do not count. A decision always overrides detection. |
| Detection is slow in very large repositories | Entry and size limits. An incomplete result is reported, never hidden, and `--layout` answers the layout question once. |
| The marker table misses a technology | It is reported as not detected, never guessed. The table is data, so extending it is a small change. |
| Another local process changes the project directory while a command runs, for example swapping a checked directory for a symbolic link | Outside the threat model (spec section 2, `docs/security.md`): a process that can do that already has write access to the repository. Within it, Vegapunk still checks file types on the handle it opened, opens only regular files, and never removes recursively, so the worst case is limited to the files `init` itself names. Anchored, no-follow operations would need a new dependency such as `rustix`; revisit if Vegapunk ever runs on directories that other users can write. |
| The `toml` crate changes its error messages | `Cargo.lock` is committed. Tests check the parts of messages Vegapunk writes, plus the presence of a line and column. |
| `serde_derive` slows builds | Compile time only. Measured at close-out. |
