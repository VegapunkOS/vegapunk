# Vegapunk projects

A Vegapunk project is a directory that contains the file `.vegapunk/project.toml`, the manifest. `vegapunk init` creates it, `vegapunk project` reads it, and `vegapunk config` changes it ([docs/cli.md](cli.md)). This document defines the manifest format and the rules Vegapunk uses to detect what a project is made of.

The decisions behind this format are recorded in [ADR-004](adr/004-project-manifest.md), and the rule for changing a manifest in [ADR-005](adr/005-manifest-updates.md).

## Manifest

### Location and format

- The manifest is the file `.vegapunk/project.toml` in the project directory.
- It is UTF-8 [TOML](https://toml.io/en/v1.1.0) of at most 64 KiB.
- Everything Vegapunk keeps under version control in a project lives under `.vegapunk/`.

`vegapunk init` writes this file for a project named `acme`:

```toml
# Vegapunk project manifest. Format: docs/project.md in the Vegapunk repository.
schema = 0

[project]
name = "acme"
```

With a recorded layout and two excluded directories, as `vegapunk init --layout single --exclude examples --exclude tests/fixtures` writes it:

```toml
# Vegapunk project manifest. Format: docs/project.md in the Vegapunk repository.
schema = 0

[project]
name = "acme"
layout = "single"

[detection]
exclude = ["examples", "tests/fixtures"]
```

### Keys

| Key | Required | Value |
|---|---|---|
| `schema` | Yes | The integer `0`. See [compatibility](#compatibility). |
| `project.name` | Yes | The project name: 1 to 100 characters, no control characters, no leading or trailing whitespace. |
| `project.layout` | No | `"single"` (one project) or `"monorepo"` (several projects in one repository). Present only when someone decided it. |
| `detection.exclude` | No | The [excluded directories](#excluded-directories): an array of strings, each listed once. |

`project` and `detection` must be tables, in either TOML form: `[project]` or `project = { ... }`. Any other key or table, at any level, makes the manifest invalid. A typo is reported instead of being ignored. A new key means a new schema once that schema has been released; schema 0 is first released with Vegapunk 0.1, `detection.exclude` included ([ADR-005](adr/005-manifest-updates.md) rule 7).

### Decisions only

The manifest records what a person, or an agent acting for one, decided: the name, the layout when it was decided, and the excluded directories. What Vegapunk can detect from the repository, such as technologies, components, and a detected layout, is recomputed whenever a command shows the project, and never written to the manifest, so it cannot go stale.

The manifest and everything under `.vegapunk/` never contain secrets, credentials, operational state, logs, or evidence.

The same decisions always produce the same bytes, the **canonical** form: keys in a fixed order, excluded directories sorted by bytes, and no `[detection]` table when nothing is excluded. So `vegapunk init` is reproducible.

### Changing decisions

Vegapunk never rewrites a manifest as a side effect. `vegapunk config` changes one decision on request ([docs/cli.md](cli.md#vegapunk-config)):

- A change already in effect writes nothing and succeeds.
- Any other change rewrites the manifest only if it is canonical. A manifest with comments or other formatting is never rewritten: `config` refuses and gives the change to make by hand.
- The new manifest replaces the old one through a temporary file and a rename, with the same read, write, and execute bits, and only if Vegapunk can read it back. A manifest with other hard links, or with another owner or group, is refused.

The manifest can still be edited by hand. It stays valid as long as it follows the keys above; it stops being canonical as soon as it differs from the form Vegapunk writes.

### Errors

An invalid manifest is reported with its path, the line and column when they are known, and the problem. Vegapunk checks `schema` before any other key, so a manifest written by a newer Vegapunk is reported as such:

```
error: invalid manifest .vegapunk/project.toml:1:10: schema 1 is not supported; this version reads schema 0
```

Messages never reproduce lines of the manifest. Keys and values quoted in a message have control characters escaped and are cut to at most 100 characters, and a whole message to at most 300.

### Compatibility

- **Schema 0 is unstable.** Any 0.x release of Vegapunk may change it, and its release notes explain how to update existing manifests. A Vegapunk version reads only the exact schema it implements and rejects any other with a message that names both.
- **From schema 1, compatibility is guaranteed.** Schema 1 is declared when the format is stable, no later than Vegapunk 1.0. From then on, a release reads every schema from 1 up to its own, rejects newer ones with a message that asks to upgrade Vegapunk, and never moves a manifest to a newer schema except through an explicit command. Dropping support for a schema requires a new ADR.
- **The JSON report** of `vegapunk project --json` follows the same policy, with its own version number.

## Detection

Every command that shows a project detects its technologies and layout from the files in the project directory. Detection only reads: it never runs a program and never writes. Its results are observations, recomputed every time and never stored in the manifest.

Detection never guesses. When the files do not settle a question, the report says so, and `vegapunk init` asks for the answer instead of writing anything.

### What is examined

- Every directory below the project directory, at any depth, except hidden directories (names that start with `.`) and these: `node_modules`, `target`, `vendor`, `dist`, `build`, `__pycache__`, `venv`, `bin`, `obj`.
- Symbolic links are never followed, and nothing behind them is reported.
- Only regular files are markers. A directory, FIFO, socket, or device with a marker's name is not.
- File contents are read only for the root `Cargo.toml` and `package.json`, to check whether they declare a workspace.

A **component** is a directory that contains at least one marker. Each component lists its technologies, and each technology lists the marker files that prove it.

### Project markers

A project marker defines a buildable unit. It counts for the layout.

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

### Technology markers

A technology marker adds a technology to its directory but does not count for the layout.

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

A name such as `*.tf` matches any file whose name ends with that extension and has something before it. Every other marker matches its exact name, including case.

### Workspace declarations

A workspace declaration is a file at the root of the project directory that declares member projects. A file that does not meet its rule declares nothing.

| File | Declares a workspace when |
|---|---|
| `pnpm-workspace.yaml`, `go.work`, `lerna.json`, `rush.json` | It exists as a regular file. Its contents are not read. |
| `Cargo.toml` | Its `[workspace]` table has a `members` array with at least one string. A bare `[workspace]` declares nothing. |
| `package.json` | Its `workspaces` is an array with at least one string, or an object whose `packages` is such an array. If the key appears twice, the last one counts, as in npm. |

Nx, Turborepo, and Bazel are not declarations, because each also supports single-project repositories.

### Layout

The first matching row decides:

| Workspace declaration | Detection complete | Directories with project markers | Layout |
|---|---|---|---|
| Yes | Either | 2 or more | `monorepo`, with the declarations as evidence |
| Either | No | Any | Undecided: detection is incomplete |
| Yes | Yes | 0 or 1 | Undecided: a declaration alone does not prove several projects |
| No | Yes | 0 | Nothing to decide yet |
| No | Yes | 1 | `single`, with the project markers as evidence |
| No | Yes | 2 or more | Undecided: projects in several directories |

A layout recorded in the manifest always wins over detection. Detection does not warn when they disagree.

### Excluded directories

`detection.exclude` lists directories that are not part of the project, such as test fixtures and examples, so that their markers do not become components or make the layout undecided. Record them with `vegapunk init --exclude <directory>` or `vegapunk config add exclude <directory>`.

An excluded directory is a path relative to the project directory:

- 1 to 255 characters, with components separated by `/`;
- no leading or trailing `/`, no empty component (`a//b`), and no `.` or `..` component;
- no control characters.

A manifest that breaks these rules, or lists a path twice, is invalid, and the message gives the position of the path.

Detection never enters an excluded directory. Its entry still counts once against the entry limit in its parent, as a skipped directory's does, and nothing below it counts or can be a gap. Paths are compared byte for byte, as [names](#names) are: `Tests/fixtures` does not exclude `tests/fixtures`, even on a case-insensitive filesystem.

Excluding a path that does not exist, that is a file, or that detection already skips, such as `node_modules` or a hidden directory, has no effect and is not an error. Exclusion applies to directories only, so a root file such as `Cargo.toml` is read as before even if its name is excluded. A workspace declaration in a root file also still counts: excluding its members can leave the layout undecided, and `vegapunk config set layout` then decides it.

### Limits and gaps

- Detection examines at most **100,000** directory entries. Every listed entry counts, hidden and skipped ones included, and so do the entries of a directory that fails partway. It reads one entry more to learn that a directory goes past the limit. The project's own `.vegapunk` does not count, so `vegapunk project` sees the same budget as the `vegapunk init` that created it. Only that exact name is exempt: on a case-insensitive filesystem, a directory listed as `.Vegapunk` counts as one entry.
- It reads at most **1 MiB** from a file whose contents it checks, plus one byte to tell a larger file.

A limit never fails a command. Detection is **incomplete**, and the report names each gap, when something could hide a project marker or a workspace declaration:

- the entry limit was reached while listing a directory;
- a directory below the project directory could not be listed completely;
- the root `Cargo.toml` or `package.json` could not be read, is larger than 1 MiB, or could not be parsed. It still counts as a project marker.

A directory that reaches the limit or cannot be listed completely contributes nothing, and the walk stops at the limit, so the result does not depend on the order in which the operating system lists entries. If the project directory itself cannot be listed, the command fails instead.

### Names

- Names are compared and sorted as the bytes the filesystem returns, without case folding or Unicode normalization. Paths in reports are relative to the project directory and use `/`.
- On a case-insensitive filesystem, such as the macOS default, a file listed as `cargo.toml` is not a marker. `.Vegapunk` and `.vegapunk` are the same directory there, while on Linux they are different.
- In reports, control characters in names are escaped, and bytes that are not valid UTF-8 are shown as U+FFFD.

### Known gaps

- Maven modules, Gradle multi-project builds, and Deno workspaces are not workspace declarations, because recognizing them needs their contents parsed. When their modules have their own build files, as usual, the layout is undecided until it is answered. A Gradle build whose subprojects have no build file of their own is reported as `single`.
- Test fixtures and examples count as components unless they are [excluded](#excluded-directories), so they can make the layout undecided. Excluding them, or deciding the layout with `vegapunk init --layout` or `vegapunk config set layout`, settles it.
