# Spec 002 — Technical Plan

This plan describes how to meet [spec.md](spec.md). The rule for changing an existing manifest is [ADR-005](../../docs/adr/005-manifest-updates.md). Spec 001's plan still applies unless a section below changes it.

## 1. Modules

No new module and no new dependency. Each change lands in the module that already owns the responsibility:

| File | Change | Requirements |
|---|---|---|
| `src/manifest.rs` | `exclude` in the model; validation, parsing, and rendering of `[detection]`; `apply` of a change | 002-CFG-01 to 002-CFG-03, 002-CMD-05 |
| `src/files.rs` | The walk skips excluded directories; `replace_manifest` | 002-DET-01, 002-DET-02, 002-CMD-04, 002-FS-01 |
| `src/project.rs` | `init` takes excluded directories; `config` | 002-INI-01, 002-CMD-01 to 002-CMD-06 |
| `src/report.rs` | `Excluded:` line, `detection.excluded`, the `--exclude` suggestion | 002-PRJ-01, 002-INI-02 |
| `src/cli.rs` | `init --exclude`, the `config` command | 002-CLI-01 |
| `src/error.rs` | `InvalidExclude`, `NotCanonical`, `StaleTemporary` | 002-CMD-02 to 002-CMD-04 |

## 2. Technical decisions

### D-01 · The model

`Manifest` gains `exclude: Vec<String>`, always sorted by bytes and without duplicates. `manifest::validate_exclude(&str) -> Result<(), PathProblem>` checks 002-CFG-02 in this order: empty, longer than 255 characters, control character, leading `/`, trailing `/`, empty component, `.` or `..` component, `.vegapunk`. `PathProblem::describe` gives the reason, as `NameProblem` does.

Parsing (plan D-02 of Spec 001, step 5): `FileIn` gains `detection: Option<DetectionIn>`, with `deny_unknown_fields` and `exclude: Option<Vec<Spanned<String>>>`. Each path is validated with the position of its value; a duplicate is reported at its second occurrence. The paths are then sorted.

Rendering adds, when `exclude` is not empty:

```toml

[detection]
exclude = ["examples", "tests/fixtures"]
```

Each path is written by `toml::Value::String`'s `Display`, as the name is.

### D-02 · Changes and the canonical check

```rust
pub enum Change { SetLayout(Layout), UnsetLayout, AddExclude(String), RemoveExclude(String) }
impl Manifest { pub fn apply(&self, change: &Change) -> Option<Manifest> }  // None: nothing changes
pub fn is_canonical(bytes: &[u8], manifest: &Manifest) -> bool              // render(manifest) == bytes
```

`config` reads and parses the manifest, applies the change, and stops with exit 0 if nothing changes (002-CMD-05). Only then does it check that the file is canonical (ADR-005 rule 2): a change that writes nothing never needs the check. The message for a manifest that is not canonical shows the exact edit, for example `under [project], set layout = "monorepo"`.

### D-03 · Writing

`files::replace_manifest(root, contents)`:

1. Check again, without following links, that `.vegapunk` is a directory and the manifest a regular file (001-FS-01).
2. Create `.vegapunk/project.toml.tmp` with `create_new`. If it exists, return `StaleTemporary` and change nothing.
3. Write, `sync_all`, rename onto `project.toml`, and sync `.vegapunk`.
4. On a failure after step 2, remove the temporary file, and only it.

The rename replaces the manifest: the one existing file Vegapunk replaces (002-FS-01). The assumption of Spec 001 section 2 still holds: no other process changes the directory during the command.

### D-04 · Detection

`files::walk(root, limits, exclude: &[String])`. Before a subdirectory is pushed onto the stack, its relative path is compared with the excluded set. An excluded directory is treated like a skipped one: listed and counted once in its parent, never entered. Excluded paths that match nothing, or that name a file, simply match nothing (002-DET-02).

### D-05 · `init`

`InitOptions` gains `exclude: Vec<OsString>`. After the name (001-INI-08), each path must be UTF-8 and pass `validate_exclude`; otherwise `InvalidExclude` (exit 2). The paths go into the manifest and into the walk that settles the layout. The undecided-layout message repeats every `--exclude` in its suggested commands and adds:

```
Or exclude directories that are not part of the project, such as test fixtures:
  vegapunk init --exclude <directory>
```

### D-06 · The command line

```
vegapunk config set layout <single|monorepo>
vegapunk config unset layout
vegapunk config add exclude <PATH>
vegapunk config remove exclude <PATH>
```

Each action is a clap subcommand whose first argument is the key, limited by clap to the keys that action supports, so an unknown key is a usage error. `set`'s value is limited to `single` and `monorepo`. Paths are read as `OsString` and validated like `--exclude`. Output, on standard output:

| Outcome | Line |
|---|---|
| Layout set | `Updated .vegapunk/project.toml: layout = "monorepo"` |
| Layout cleared | `Updated .vegapunk/project.toml: layout removed` |
| Path added | `Updated .vegapunk/project.toml: "examples" excluded` |
| Path removed | `Updated .vegapunk/project.toml: "examples" no longer excluded` |
| No change | `No change: layout is already "monorepo"`, `No change: layout is not set`, `No change: "examples" is already excluded`, `No change: "examples" is not excluded` |

### D-07 · Reports

Text: `Excluded:  examples, tests/fixtures` after the `Layout:` lines, only when something is excluded. JSON: `detection` becomes `{ "excluded": [...], "complete": ..., "gaps": [...] }`. The JSON version stays 0 (ADR-004: version 0 is unstable).

### D-08 · Errors

| Variant | Status | Message |
|---|---|---|
| `InvalidExclude { shown, problem }` | Usage | `error: cannot exclude '<path>': <problem>` |
| `NotCanonical { edit }` | Runtime | `error: .vegapunk/project.toml was edited by hand, so vegapunk config will not rewrite it` then `Make this change by hand: <edit>` |
| `StaleTemporary` | Runtime | `error: .vegapunk/project.toml.tmp exists, probably left by an interrupted command` then `Remove it and run the command again.` |

### D-09 · Testing

- Unit tests in `src/manifest.rs`: every path rule; parsing with positions; duplicates; rendering and round trips; `apply` for each change and each no-op; `is_canonical`.
- Unit tests in `src/files.rs`: the walk with excluded directories and the budget; `replace_manifest`, including the stale temporary file and clean-up.
- Black-box tests in `tests/project.rs` for every acceptance criterion; `tests/docs.rs` extended to `config --help`.
- Property tests: any valid set of excluded paths renders and parses back; any sequence of changes that ends where it started gives the bytes of a fresh `init`.
- Evaluations as for Spec 001: mutation testing, coverage, a Codex review of this spec and plan, and up to two Codex rounds on the code.

## 3. Risks

| Risk | Mitigation |
|---|---|
| People with comments in their manifest cannot use `config` | The message shows the edit to make by hand. ADR-005 says when to revisit. |
| A change to the canonical form makes existing manifests non-canonical | Schema 0 is unstable; any such change needs release notes. A test pins the canonical bytes. |
| An excluded path hides a real component | Excluded paths are decisions, shown in every report. |
