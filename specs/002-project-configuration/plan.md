# Spec 002 — Technical Plan

This plan describes how to meet [spec.md](spec.md). The rule for changing an existing manifest is [ADR-005](../../docs/adr/005-manifest-updates.md). Spec 001's plan still applies unless a section below changes it. Revised after the Codex review of the spec and this plan ([review.md](review.md), section 1).

## 1. Modules

No new module and no new dependency. Each change lands in the module that already owns the responsibility:

| File | Change | Requirements |
|---|---|---|
| `src/manifest.rs` | `exclude` in the model; validation, parsing, and rendering of `detection`; `Change` and `apply` | 002-CFG-01 to 002-CFG-04, 002-CMD-03 |
| `src/files.rs` | The walk skips excluded directories; `replace_manifest`; telling a missing `.vegapunk` from a missing manifest | 002-DET-01, 002-DET-02, 002-CMD-05, 002-CMD-06, 002-CMD-08, 002-PRJ-03, 002-FS-01 |
| `src/project.rs` | `init` takes excluded directories; `config` | 002-INI-01, 002-INI-03, 002-CMD-01 to 002-CMD-09 |
| `src/report.rs` | `Excluded:` line, `detection.excluded`, the `config` advice, the `--exclude` suggestion | 002-PRJ-01, 002-PRJ-02, 002-INI-02 |
| `src/text.rs` | `quoted`: a path in double quotes | 002-PRJ-01, 002-CMD-07 |
| `src/cli.rs` | `init --exclude`, the `config` command | 002-CLI-01, 002-CMD-01 |
| `src/error.rs` | The new errors of D-08 | 002-CFG-04, 002-CMD-02 to 002-CMD-08, 002-PRJ-03 |

## 2. Technical decisions

### D-01 · The model and the format

`Manifest` gains `exclude: Vec<String>`, always sorted by bytes and without duplicates. `manifest::validate_exclude(&str) -> Result<(), PathProblem>` checks 002-CFG-02 in this order: empty, more than 255 characters, a control character, a leading `/`, a trailing `/`, an empty component, a `.` or `..` component. `PathProblem::describe` gives the reason, as `NameProblem` does. Spec 001 hid every hidden directory from detection, so the first draft's rule against `.vegapunk` is dropped: excluding it is valid and has no effect, like excluding `.git`.

Parsing (Spec 001 plan D-02):

1. `Head` gains `detection: Option<Spanned<toml::Value>>`. After the schema and the `project` check, `detection` must be a table: serde reads an array as a struct's fields, so `detection = [["x"]]` would otherwise pass as one exclusion. The error is `` `detection` must be a table ``, at the value's position.
2. `FileIn` gains `detection: Option<DetectionIn>`, with `deny_unknown_fields` and `exclude: Option<Vec<Spanned<String>>>`. Each path is validated with the position of its value, in file order; a duplicate is reported at its second occurrence. The paths are then sorted.

Rendering adds, when `exclude` is not empty:

```toml

[detection]
exclude = ["examples", "tests/fixtures"]
```

Each path is written by `toml::Value::String`'s `Display`, as the name is, on one line whatever its length.

`MAX_BYTES` (65,536) bounds what Vegapunk writes as well as what it reads: `init` and `config` render the new manifest and return `Error::TooLarge` (exit 2) when it is larger, before anything is created (002-CFG-04). With the name `acme`, 252 distinct 255-character paths fit and 253 do not; the boundary tests use paths sized to land on exactly 65,536 bytes and 65,537.

### D-02 · Changes

```rust
pub enum Change { SetLayout(Layout), UnsetLayout, AddExclude(String), RemoveExclude(String) }
impl Manifest { pub fn apply(&self, change: &Change) -> Option<Manifest> }  // None: already in effect
impl Change {
    pub fn done(&self) -> String       // `layout = "monorepo"`, `"examples" excluded`, ...
    pub fn in_effect(&self) -> String  // `layout is already "monorepo"`, `"examples" is not excluded`, ...
    pub fn by_hand(&self) -> String    // the edit, for any TOML form (below)
}
```

The edit by hand names tables and keys, not lines, so it applies to `[project]` sections and inline tables alike:

| Change | Edit by hand |
|---|---|
| Set the layout | `in the project table, set layout = "monorepo"` |
| Clear the layout | `in the project table, remove layout` |
| Add a path | `in the detection table, add "examples" to the exclude array (create them if missing)` |
| Remove a path | `in the detection table, remove "examples" from the exclude array` |

A manifest is canonical when `render(&parse(bytes)?) == bytes`.

### D-03 · `vegapunk config`

`project::config(root, change, stdout)` runs the checks of 002-CMD-09 in order:

1. `cli` parses the arguments and validates a path with `project::exclude_path` (UTF-8, then `validate_exclude`), before it reads the current directory.
2. `files::read_manifest` and `manifest::parse`, as `vegapunk project` does.
3. `apply`. `None`: print `No change: <in_effect>` and return. Nothing is checked or opened for writing, so a no-op succeeds on any manifest, even with a stale temporary file.
4. Render the new manifest; `TooLarge` if it is over 64 KiB.
5. Compare the original bytes with `render` of the parsed manifest. Different: `ByHand { NotCanonical, edit }`.
6. `files::replace_manifest` (D-04). A refusal becomes `ByHand { Unreplaceable(reason), edit }`.
7. Print `Updated .vegapunk/project.toml: <done>`. A failure here becomes `AfterChange { cause, durable: true }`.

### D-04 · Replacing the manifest

`files::replace_manifest(root, contents) -> Result<(), Error>`:

1. Check again, without following links, that `.vegapunk` is a directory and the manifest a regular file (001-FS-01), and keep the manifest's metadata: permission bits, owner, group, and link count. More than one link is `Unreplaceable(Refusal::Links)`.
2. Create `.vegapunk/project.toml.tmp` with `create_new` and mode `0600`. `create_new` fails on any existing entry, dangling symbolic links included: that is `StaleTemporary`, and nothing is removed.
3. Compare the new file's owner and group with the manifest's, with `check_owner(manifest: Owner, temporary: Owner) -> Result<(), Refusal>`, a pure function: a difference is `Refusal::Owner`, and the temporary file is removed. The owner and group of a new file are known only once it exists, so this check comes after step 2 (002-CMD-09).
4. Set the temporary file's read, write, and execute bits to the manifest's (`File::set_permissions`, so the umask does not apply), then write and `sync_all`.
5. Open the temporary file for reading: an access control list inherited from `.vegapunk` can make a new file unreadable, and Vegapunk never publishes a manifest it cannot read back. Then rename it onto `project.toml`.
6. Sync `.vegapunk`. A failure is `AfterChange { cause, durable: false }`: the new manifest is in place.

A failure in steps 3 to 5 removes the temporary file, and only it; if that fails too, `LeftBehind` names it (002-CMD-08). `after_cleanup(cause, removal)` makes that decision apart from the filesystem, so a failed removal can be tested. `project::with_edit` adds the edit by hand to a refusal, also inside `LeftBehind`. Access control lists, extended attributes, and file flags are not copied (ADR-005). The assumption of Spec 001 section 2 still holds, including against a second Vegapunk command: no lock is taken.

Why not restore the old manifest when the report cannot be written, as `init` removes what it created? A second replacement can fail in its own ways, and `config` is idempotent: after an exit code 3, running the same command again makes the change or reports it in effect, once any temporary file the message named is removed. `init` cannot be rerun once `.vegapunk` exists, so it undoes; `config` does not need to.

### D-05 · Detection

`files::walk(root, limits, exclude: &[String])`, with `exclude` sorted. Before a subdirectory is pushed onto the stack, its relative path's bytes are looked up in `exclude` with a binary search. An excluded directory is treated like a skipped one: listed and counted once in its parent, never entered, so nothing below it counts and nothing below it can be a gap. Only directories are compared, so an excluded name never hides a file (002-DET-02). `detect::analyze` is unchanged: root workspace declarations still count when their members are excluded.

### D-06 · `init`

`InitOptions` gains `exclude: Vec<OsString>`. After the name (002-INI-03), each path in the order given goes through `project::exclude_path`; the first invalid one is `InvalidExclude` (exit 2). The valid paths are sorted and deduplicated, the manifest is rendered, and `TooLarge` is checked, all before `files::ensure_absent`. The paths go into the manifest and into the walk.

The undecided-layout message (`report::undecided`) repeats `--name` and every `--exclude` in its suggested commands, each as `--exclude='<path>'` quoted for a POSIX shell like the name, so a path that starts with `-` still works. It adds:

```
Or exclude directories that are not part of the project, such as test fixtures:
  vegapunk init --exclude <directory> <the same options>
```

### D-07 · The command line

```
vegapunk config set layout <single|monorepo>
vegapunk config unset layout
vegapunk config add exclude <PATH>
vegapunk config remove exclude <PATH>
```

`config` and each action set `subcommand_required` and `arg_required_else_help`, as the top-level command does. Each action takes the key as a positional argument limited by clap to `layout` or `exclude`, so an unknown key is clap's usage error, with its list of possible values. `set`'s value is limited to `single` and `monorepo`. A path is an `OsString` validated at dispatch (D-03), so its error is Vegapunk's `cannot exclude` message, not clap's. A path that starts with `-` needs `--`, as clap requires for every positional argument; `init` takes `--exclude=-x`.

Output, on standard output, with paths quoted by `text::quoted` (double quotes, `"` and `\` escaped):

| Outcome | Line |
|---|---|
| Layout set | `Updated .vegapunk/project.toml: layout = "monorepo"` |
| Layout cleared | `Updated .vegapunk/project.toml: layout removed` |
| Path added | `Updated .vegapunk/project.toml: "examples" excluded` |
| Path removed | `Updated .vegapunk/project.toml: "examples" no longer excluded` |
| In effect | `No change: layout is already "monorepo"`, `No change: layout is not set`, `No change: "examples" is already excluded`, `No change: "examples" is not excluded` |

`config` has no `--json`: its one line and its exit code are the whole result, and `vegapunk project --json` shows the decisions.

### D-08 · Reports

- Text: `Excluded:  "examples", "tests/fixtures"` after the `Layout:` lines, only when something is excluded.
- JSON: `detection` becomes `{ "excluded": [...], "complete": ..., "gaps": [...] }`, `excluded` always present. The JSON version stays 0 (ADR-004: version 0 is unstable).
- The undecided-layout advice of `vegapunk project` becomes:

```
Layout:    undecided: <reason>
           To decide, run one of:
             vegapunk config set layout monorepo
             vegapunk config set layout single
           Or exclude directories that are not part of the project:
             vegapunk config add exclude <directory>
```

### D-09 · Errors

| Variant | Status | Message |
|---|---|---|
| `InvalidExclude { shown, problem }` | Usage | `error: cannot exclude '<path>': <problem>` |
| `TooLarge { bytes }` | Usage | `error: the manifest would be <bytes> bytes, more than the limit of 65536` then `Exclude fewer directories, or shorter paths.` |
| `NoManifest { directory: bool }` | Runtime | With `directory`: `error: no Vegapunk project here: .vegapunk exists, but .vegapunk/project.toml was not found` then `If an earlier vegapunk init was interrupted, remove .vegapunk and run vegapunk init again.` Without: unchanged. |
| `NotCanonical` | Runtime | `error: .vegapunk/project.toml differs from the form vegapunk writes, so vegapunk config will not rewrite it` then `Rewriting it would lose its comments or formatting.` |
| `Unreplaceable(Refusal)` | Runtime | `error: .vegapunk/project.toml has other hard links, and replacing it would separate them`, or `... belongs to another owner or group, and replacing it would change them` |
| `ByHand { cause, edit }` | `cause`'s | `<cause>` then `Make the change by hand: <edit>` |
| `StaleTemporary` | Runtime | `error: .vegapunk/project.toml.tmp already exists, so vegapunk config changed nothing` then `If an earlier vegapunk command was interrupted, remove it and run the command again.` |
| `AfterChange { cause, durable }` | Runtime | `<cause>` then `The change to .vegapunk/project.toml was made.` or `... was made, but it may not survive a crash.`, then `Running the same command again is safe.` |

### D-10 · Testing

- Unit tests in `src/manifest.rs`: every path rule and its boundary (255 and 256 characters); parsing with positions; `detection` as an array, a string, and an inline table; `exclude` as a string; duplicates; rendering and round trips; the 64 KiB boundary; `apply`, `done`, `in_effect`, and `by_hand` for each change.
- Unit tests in `src/files.rs`: the walk with excluded directories, with paired fixtures at the entry budget and one entry over, an excluded unreadable directory (no gap), and an excluded name that is a file; `check_owner` for every combination of owner and group; `replace_manifest` with a stale file, directory, and dangling link at the temporary path, mode preservation under a `022` umask, and clean-up after a failed step.
- Unit tests in `src/project.rs`: `config` with a writer that fails, so the change is in place and the error says so.
- Black-box tests in `tests/project.rs` for every acceptance criterion. Flushing `.vegapunk` is made to fail by removing its read permission (mode `0333`): creating, writing, and renaming still work, and opening the directory to sync it does not; the test checks first that permissions apply, as Spec 001's do. The group test changes the manifest's group to another group of the user; it runs where the user has two groups, as on the CI runners, and `check_owner`'s unit tests cover the decision everywhere.
- `tests/docs.rs` pins `config --help` and each action's help, and the README transcript is regenerated.
- Property tests: any valid set of excluded paths renders and parses back; any sequence of changes that ends where it started gives the bytes it started from.
- Evaluations as for Spec 001: mutation testing, coverage, and up to two Codex rounds on the code.

## 3. Risks

| Risk | Mitigation |
|---|---|
| People with comments in their manifest cannot use `config` | The message shows the edit to make by hand, for any TOML form. ADR-005 says when to revisit. |
| A change to the canonical form makes existing manifests non-canonical | Schema 0 is unstable before v1.0; any such change needs release notes. A test pins the canonical bytes. |
| An excluded path hides a real component | Excluded paths are decisions, shown in every report. |
| Exit code 3 after the change was made | The message says so, and running the command again is safe (D-04). |
| Two commands at once | Outside the threat model; documented in ADR-005, `docs/cli.md`, and `docs/security.md`. |
