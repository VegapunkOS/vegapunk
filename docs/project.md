# Vegapunk projects

A Vegapunk project is a directory that contains the file `.vegapunk/project.toml`, the manifest. `vegapunk init` creates it, `vegapunk project` reads it, and `vegapunk config` changes it ([docs/cli.md](cli.md)). This document defines the manifest format, the rules Vegapunk uses to detect what a project is made of, and what it discovers about the repository around it.

The decisions behind this format are recorded in [ADR-004](adr/004-project-manifest.md), the rule for changing a manifest in [ADR-005](adr/005-manifest-updates.md), and what detection and discovery may read in [ADR-006](adr/006-discovery-reads-names.md).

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
| `project.name` | Yes | The project name: 1 to 100 characters, no control characters or Unicode bidirectional formatting characters, no leading or trailing whitespace. |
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
- File contents are read only for the root `Cargo.toml` and `package.json`, to check whether they declare a workspace, and for `.git/HEAD`, to tell the branch ([repository discovery](#the-head)).
- [Repository discovery](#repository-discovery) also lists a few hidden directories at fixed paths, such as `.github/workflows`. Markers in them never count, and a problem there never changes the layout.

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

"Detection complete" here ignores [discovery gaps](#discovery-gaps), which can hide no project marker or declaration.

A layout recorded in the manifest always wins over detection. Detection does not warn when they disagree.

### Excluded directories

`detection.exclude` lists directories that are not part of the project, such as test fixtures and examples, so that their markers do not become components or make the layout undecided. Record them with `vegapunk init --exclude <directory>` or `vegapunk config add exclude <directory>`.

An excluded directory is a path relative to the project directory:

- 1 to 255 characters, with components separated by `/`;
- no leading or trailing `/`, no empty component (`a//b`), and no `.` or `..` component;
- no control characters, and no Unicode bidirectional formatting characters (U+061C, U+200E, U+200F, U+202A to U+202E, U+2066 to U+2069), which could make the manifest read differently from what it says.

A manifest that breaks these rules, or lists a path twice, is invalid, and the message gives the position of the path.

Detection never enters an excluded directory. Its entry still counts once against the entry limit in its parent, as a skipped directory's does, and nothing below it counts or can be a gap. Paths are compared byte for byte, as [names](#names) are: `Tests/fixtures` does not exclude `tests/fixtures`, even on a case-insensitive filesystem.

Excluding a path that does not exist, that is a file, or that detection already skips, such as `node_modules` or a hidden directory, has no effect and is not an error; [`vegapunk doctor`](cli.md#vegapunk-doctor) reports it as a warning. The exceptions are a [listed hidden directory](#what-discovery-examines), such as `.github`, which discovery then does not enter, and a directory discovery takes as evidence, such as `.jj`. An excluded directory is never evidence of a finding, such as `docs/adr` for architecture decisions. Exclusion applies to directories only, so a root file such as `Cargo.toml` is read as before even if its name is excluded. A workspace declaration in a root file also still counts: excluding its members can leave the layout undecided, and `vegapunk config set layout` then decides it.

### Suggested exclusions

When the layout is undecided, Vegapunk names the component directories that may be examples, test fixtures, or vendored code: those other than `.` with a path component equal, ignoring the case of ASCII letters, to one of these names:

`__fixtures__`, `__tests__`, `demo`, `demos`, `example`, `examples`, `fixture`, `fixtures`, `sample`, `samples`, `test`, `testdata`, `tests`, `third_party`

The suggestion comes from the path alone: Vegapunk reads nothing to make it, and never applies it. A real package can have such a name, such as `packages/demo`, and a fixture can have any name. Names that detection never enters, such as `vendor`, cannot name a component, so they are not listed. Only directories that `--exclude` accepts as they are can be suggested: a path with a control or bidirectional formatting character, one that is not valid UTF-8, or one longer than 255 characters is shown but never suggested. The message of an undecided layout lists the suggestions, and [`vegapunk init --interactive`](cli.md#vegapunk-init---interactive) numbers them among the directories it offers to exclude.

### Limits and gaps

- Detection examines at most **100,000** directory entries. Every listed entry counts, hidden and skipped ones included, and so do the entries of a directory that fails partway. The entries of the listed hidden directories do not count: each has its own limit of **1,000** entries ([repository discovery](#what-discovery-examines)). It reads one entry more to learn that a directory goes past the limit. The project's own `.vegapunk` does not count, so `vegapunk project` sees the same budget as the `vegapunk init` that created it. Only that exact name is exempt: on a case-insensitive filesystem, a directory listed as `.Vegapunk` counts as one entry.
- It reads at most **1 MiB** from a file whose contents it checks, plus one byte to tell a larger file.

A limit never fails a command. Detection is **incomplete**, and the report names each gap, when something could hide a marker, a workspace declaration, or a finding:

- the entry limit was reached while listing a directory;
- a directory below the project directory could not be listed completely;
- the root `Cargo.toml` or `package.json` could not be read, is larger than 1 MiB, or could not be parsed. It still counts as a project marker;
- a listed hidden directory could not be listed completely or has more than 1,000 entries. This is a [discovery gap](#discovery-gaps): it can hide findings but no project marker, so the layout ignores it.

A directory that reaches the limit or cannot be listed completely contributes nothing, and the walk stops at its 100,000-entry limit, so the result does not depend on the order in which the operating system lists entries. The listed hidden directories it has already found are still listed, with their own limit; one that passes its limit is a discovery gap, and the walk goes on. If the project directory itself cannot be listed, the command fails instead.

### Names

- Names are compared and sorted as the bytes the filesystem returns, without case folding or Unicode normalization. Paths in reports are relative to the project directory and use `/`.
- On a case-insensitive filesystem, such as the macOS default, a file listed as `cargo.toml` is not a marker. `.Vegapunk` and `.vegapunk` are the same directory there, while on Linux they are different.
- In reports, control characters in names are escaped, and bytes that are not valid UTF-8 are shown as U+FFFD.

### Known gaps

- Maven modules, Gradle multi-project builds, and Deno workspaces are not workspace declarations, because recognizing them needs their contents parsed. When their modules have their own build files, as usual, the layout is undecided until it is answered. A Gradle build whose subprojects have no build file of their own is reported as `single`.
- Test fixtures and examples count as components unless they are [excluded](#excluded-directories), so they can make the layout undecided. Excluding them, or deciding the layout with `vegapunk init --layout` or `vegapunk config set layout`, settles it.

## Repository discovery

Every command that shows a project also reports what the repository has around its code, in six categories: version control, CI, test configuration, code quality, agent instructions, and documents. Each **finding** names a tool or a document and lists its **evidence**: every file or directory that proves it.

Findings are observations. They say what is there, never whether it is good or enough, and they are recomputed every time, never stored in the manifest. Discovery follows [ADR-006](adr/006-discovery-reads-names.md): it learns from names, reads no file except `.git/HEAD`, and runs nothing, Git included. It never reads Git's configuration or remote URLs, which can hold credentials, nor the files it reports: an agent instructions file is reported because it exists, and Vegapunk never reads it.

### What discovery examines

- Every directory the [walk](#what-is-examined) enters, with the same exclusions and skipped names.
- These **listed hidden directories**, when they are directories at exactly these paths: `.git`, `.github`, `.github/workflows`, `.circleci`, `.buildkite`, `.cursor`, and `.claude`. Vegapunk lists each one, looks in it only for the names the tables below give for that path, and enters nothing below it. Each has a limit of **1,000** entries, apart from the walk's limit. An excluded listed hidden directory is not listed.
- Only the project directory: a project inside a repository whose root is above it reports no version control.

A marker matches a regular file or a directory, as its table says, and only in the places it names. **Anywhere** means any directory the walk enters, never inside a hidden directory. Symbolic links are never followed and prove nothing. Names are compared as bytes, except in the documents category, which ignores the case of ASCII letters, as code hosts do: `readme.md` is a README. A file may match a technology marker and a discovery marker at once; the two tables are independent.

Notation in the tables:

- `name`: exactly that name.
- `*.yml`: a non-empty name, a dot, and that extension.
- `jest.config.<config>`: that name, a dot, and one of the configuration extensions `js`, `cjs`, `mjs`, `ts`, `cts`, `mts`, `json`, `jsonc`, `json5`, `yaml`, `yml`, `toml`. A backup such as `jest.config.js.bak` does not match.
- `README[.*]`: the name alone, or with a dot and one extension that has no dot: `README`, `README.md`, but not `README.md.orig`.
- `LICENSE-*`: the name and at least one more character, without a dot: `LICENSE-MIT`.

In the place column, `.` is the project directory.

### Version control

| Marker | Type | Where | Finding |
|---|---|---|---|
| `.git` | directory | `.` | Git |
| `.git` | file | `.` | Git |
| `.hg` | directory | `.` | Mercurial |
| `.svn` | directory | `.` | Subversion |
| `.jj` | directory | `.` | Jujutsu |

### CI

| Marker | Type | Where | Finding |
|---|---|---|---|
| `*.yml`, `*.yaml` | file | `.github/workflows` | GitHub Actions |
| `.gitlab-ci.yml` | file | `.` | GitLab CI |
| `azure-pipelines.yml` | file | `.` | Azure Pipelines |
| `bitbucket-pipelines.yml` | file | `.` | Bitbucket Pipelines |
| `Jenkinsfile` | file | `.` | Jenkins |
| `.travis.yml` | file | `.` | Travis CI |
| `config.yml` | file | `.circleci` | CircleCI |
| `pipeline.yml`, `pipeline.yaml` | file | `.buildkite` | Buildkite |

### Test configuration

These are configuration files of test tools. A project can have tests without any of them: Rust's and Go's test runners need no configuration file, and tools configured inside `package.json` or `pyproject.toml` are not detected.

| Marker | Type | Where | Finding |
|---|---|---|---|
| `jest.config.<config>` | file | anywhere | Jest |
| `vitest.config.<config>` | file | anywhere | Vitest |
| `playwright.config.<config>` | file | anywhere | Playwright |
| `cypress.config.<config>`, `cypress.json` | file | anywhere | Cypress |
| `karma.conf.<config>` | file | anywhere | Karma |
| `.mocharc.<config>` | file | anywhere | Mocha |
| `pytest.ini`, `conftest.py` | file | anywhere | pytest |
| `tox.ini` | file | anywhere | tox |
| `noxfile.py` | file | anywhere | Nox |
| `phpunit.xml`, `phpunit.xml.dist` | file | anywhere | PHPUnit |
| `.rspec` | file | anywhere | RSpec |

### Code quality

| Marker | Type | Where | Finding |
|---|---|---|---|
| `.editorconfig` | file | anywhere | EditorConfig |
| `.prettierrc`, `.prettierrc.<config>`, `prettier.config.<config>` | file | anywhere | Prettier |
| `eslint.config.<config>`, `.eslintrc`, `.eslintrc.<config>` | file | anywhere | ESLint |
| `biome.json`, `biome.jsonc` | file | anywhere | Biome |
| `.stylelintrc`, `.stylelintrc.<config>`, `stylelint.config.<config>` | file | anywhere | Stylelint |
| `rustfmt.toml`, `.rustfmt.toml` | file | anywhere | rustfmt |
| `clippy.toml`, `.clippy.toml` | file | anywhere | Clippy |
| `deny.toml` | file | anywhere | cargo-deny |
| `ruff.toml`, `.ruff.toml` | file | anywhere | Ruff |
| `.flake8` | file | anywhere | Flake8 |
| `mypy.ini`, `.mypy.ini` | file | anywhere | mypy |
| `.golangci.yml`, `.golangci.yaml`, `.golangci.toml`, `.golangci.json` | file | anywhere | golangci-lint |
| `.rubocop.yml` | file | anywhere | RuboCop |
| `.pre-commit-config.yaml` | file | anywhere | pre-commit |
| `lefthook.yml`, `lefthook.yaml` | file | anywhere | Lefthook |
| `commitlint.config.<config>`, `.commitlintrc`, `.commitlintrc.<config>` | file | anywhere | commitlint |
| `.husky` | directory | `.` | Husky |

### Agent instructions

| Marker | Type | Where | Finding |
|---|---|---|---|
| `AGENTS.md` | file | anywhere | AGENTS.md |
| `CLAUDE.md` | file | anywhere | Claude Code |
| `CLAUDE.md` | file | `.claude` | Claude Code |
| `GEMINI.md` | file | anywhere | Gemini CLI |
| `.cursorrules` | file | `.` | Cursor |
| `rules` | directory | `.cursor` | Cursor |
| `.windsurfrules` | file | `.` | Windsurf |
| `copilot-instructions.md` | file | `.github` | GitHub Copilot |

### Documents

| Marker | Type | Where | Finding |
|---|---|---|---|
| `README[.*]` | file | `.`, `.github`, `docs` | README |
| `LICENSE[.*]`, `LICENSE-*`, `LICENCE[.*]`, `COPYING[.*]` | file | `.` | License |
| `CHANGELOG[.*]` | file | `.` | Changelog |
| `CONTRIBUTING[.*]` | file | `.`, `.github`, `docs` | Contributing guide |
| `SECURITY[.*]` | file | `.`, `.github`, `docs` | Security policy |
| `CODE_OF_CONDUCT[.*]` | file | `.`, `.github`, `docs` | Code of conduct |
| `CODEOWNERS` | file | `.`, `.github`, `docs` | Code owners |
| `adr` | directory | `.`, `docs`, `doc` | Architecture decisions |
| `decisions` | directory | `docs`, `docs/architecture` | Architecture decisions |

### The head

When `.git` is a directory, Vegapunk reads `.git/HEAD`, if the listing shows it as a regular file, checking on the open file that it is still one, with no other hard link, and reading at most **1 KiB**, plus one byte to tell a larger file. The head is:

- **a branch**, when the file holds exactly `ref: refs/heads/` and a valid branch name, with an optional final newline;
- **detached**, when it holds exactly 40 or 64 lowercase hexadecimal digits, with an optional final newline;
- **unknown** otherwise, including a `HEAD` that is missing, of another type, hard-linked, unreadable, or larger than 1 KiB.

A valid branch name is 1 to 255 bytes of UTF-8 that follow Git's rules for reference names: no control character, space, `~`, `^`, `:`, `?`, `*`, `[`, or `\`; no `..` and no `@{`; it does not start with `-`, is not `@` or `HEAD`, does not end with `.`, and has no empty component and no component that starts with `.` or ends with `.lock`. Vegapunk shows a branch only when its name is valid, and never shows anything else from `HEAD`, so a hostile repository cannot put arbitrary text into a report through it. A valid name is still text the repository chose, shown as it is.

A `.git` regular file, as Git writes for a linked worktree or a submodule, is reported as Git without being read: Vegapunk does not claim what it points to.

### Discovery gaps

A listed hidden directory that cannot be listed completely, or that has more than 1,000 entries, is a **discovery gap**. Detection is then incomplete, and the report names the gap, but the [layout](#layout) ignores it and the walk goes on. A problem with `HEAD` is not a gap: the head is unknown.

A category without findings means that no evidence was observed. It proves absence only when detection is complete: an unreadable directory may hide markers, and the report says so.

### Discovery's known gaps

- Tools configured inside other files, such as `[tool.pytest]` in `pyproject.toml`, `jest` in `package.json`, or rules in `Cargo.toml`, are not detected.
- Version control is examined only in the project directory, and Git's configuration, remotes, and history are never read.
- Findings are repository-wide. Their evidence shows where each file is, but they are not attributed to components.
