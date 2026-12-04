# Spec 001 — Tasks

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement these tasks one at a time. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `vegapunk init` and `vegapunk project`: create and read `.vegapunk/project.toml`, and detect technologies and layout without guessing.

**Architecture:** Pure domain modules (`manifest`, `detect`) are tested in memory. `files` is the only module that touches the filesystem, and a lint enforces it. `report` renders text and JSON, `project` coordinates, and `cli` parses and dispatches.

**Tech stack:** Rust 1.100.1, edition 2024, clap 4.6.10 (builder), serde 1.0.229 (derive), toml 1.2.3, serde_json 1.0.154, proptest and tempfile for tests.

**Spec:** [spec.md](spec.md) (what) and [plan.md](plan.md) (how). Read both before any task. Plan decisions are cited as D-NN.

Each task is one reviewable change. A task is done only when its **Done when** conditions are verified, not when its files exist. **Status** records the verified state; evidence goes in [review.md](review.md). **Sizes:** `S` is up to half a session, `M` about one session.

## Global constraints

- `scripts/check` passes after every task: formatting, clippy with `-D warnings`, tests, release build, `cargo-deny`. Never weaken a gate.
- No `unsafe`, `unwrap`, `expect`, `panic!`, `unreachable!`, panicking indexing, or `process::exit` outside tests (Cargo.toml lints).
- Runtime dependencies are exactly clap and the three of D-01, pinned like clap: `serde = { version = "1.0.229", default-features = false, features = ["std", "derive"] }`, `toml = { version = "1.2.3", default-features = false, features = ["std", "serde", "parse", "display"] }`, `serde_json = { version = "1.0.154", default-features = false, features = ["std"] }`. The comment above `[dependencies]` points to Spec 000 D-08 and Spec 001 D-01.
- No environment variables, network, or child processes in Vegapunk itself (001-CLI-04). Tests may start processes.
- Test names start with the requirement ID: `man_02_...` for 001-MAN-02, and `s001_cli_05_...` or `s001_doc_...` where Spec 000 has the same prefix.
- Fixtures are built in code inside temporary directories, never committed (D-12).
- Text output escapes every control character from the repository or the arguments, newline and tab included, with `char::escape_default` (`\n`, `\t`, `\u{1b}`).
- Commit only after the maintainer authorizes commits for Goal 002. Never push or merge without explicit authorization.

## Review focus

Inputs the spec implies but no acceptance criterion names. Each has a test in the task listed.

1. A read-only project directory: `init` exits with 3 and leaves nothing (PM-007, `ini_06_read_only_directory_fails_with_3_and_leaves_nothing`).
2. A current directory that no longer exists: `init` and `project` exit with 3 and a message, while `--help` still works (PM-006, `prj_01_missing_current_directory_is_a_runtime_error`).
3. A project directory whose own listing passes the entry budget, with a `Cargo.toml` among its entries: incomplete, gap at `.`, no component (PM-003, `det_05_root_over_budget_contributes_nothing`).
4. Directory names that are not valid UTF-8, on Linux: shown with U+FFFD, sorted by bytes, valid JSON (PM-006, `fs_02_non_utf8_names_are_shown_lossily_in_byte_order`).
5. `init` with standard output on a full device, on Linux: exit 3, no `.vegapunk` (PM-007, `ini_06_full_stdout_leaves_nothing_behind`).

## Dependency graph

```mermaid
graph LR
  PM001[PM-001 Manifest model] --> PM004[PM-004 Manifest files]
  PM002[PM-002 Detection rules] --> PM003[PM-003 Walk]
  PM003 --> PM004
  PM001 --> PM005[PM-005 Report]
  PM002 --> PM005
  PM004 --> PM006[PM-006 vegapunk project]
  PM005 --> PM006
  PM006 --> PM007[PM-007 vegapunk init]
  PM006 --> PM008[PM-008 Argument hardening]
  PM007 --> PM009[PM-009 Documentation]
  PM008 --> PM009
  PM007 --> PM010[PM-010 Dogfooding]
  PM009 --> PM011[PM-011 Close-out]
  PM010 --> PM011
```

PM-001 and PM-002 can run in parallel. PM-007 and PM-008 can run in parallel.

## Backlog

### Task 1 · PM-001 · Manifest model

- **Status:** Done (commit `8ce8866`; evidence in review.md)
- **Depends on:** nothing
- **Size:** M
- **Covers:** 001-MAN-01 to 001-MAN-06, the diagnostics of 001-PRJ-05 (D-02)
- **Deliverables:** `src/manifest.rs`; `serde` and `toml` in `Cargo.toml` and `Cargo.lock`; `pub mod manifest;` in `src/lib.rs`; `docs/project.md` created with the manifest format, schema 0, and the compatibility policy of ADR-004.

**Interfaces (produces):**

```rust
pub const SCHEMA: i64 = 0;
pub const MAX_BYTES: usize = 64 * 1024;
pub const PATH: &str = ".vegapunk/project.toml";
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Layout { Single, Monorepo }            // + const fn as_str(self) -> &'static str
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manifest { pub name: String, pub layout: Option<Layout> }
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameProblem { Empty, TooLong, ControlCharacter, SurroundingWhitespace, NotUtf8, NoName }
                                                // + const fn describe(self) -> &'static str
pub fn validate_name(name: &str) -> Result<(), NameProblem>;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Position { pub line: usize, pub column: usize }
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Invalid { pub problem: String, pub position: Option<Position> }
pub fn parse(bytes: &[u8]) -> Result<Manifest, Invalid>;
pub fn render(manifest: &Manifest) -> String;
```

`NameProblem::describe` copy: `it is empty`, `it is longer than 100 characters`, `it contains a control character`, `it starts or ends with whitespace`, `it is not valid UTF-8`, `the directory has no name`.

- [x] **Step 1: Add the dependencies.** Edit `Cargo.toml` as in the global constraints and run `cargo fetch` without `--locked`, once, with network access, so that it records the new crates in `Cargo.lock`. Every later command uses `--locked`. `cargo deny check` must pass.
- [x] **Step 2: Write the failing tests** in `src/manifest.rs`:

```rust
man_06_renders_exact_bytes:
  render(&Manifest { name: "acme".into(), layout: None }) ==
  "# Vegapunk project manifest. Format: docs/project.md in the Vegapunk repository.\nschema = 0\n\n[project]\nname = \"acme\"\n"
man_06_renders_layout_after_name:      ends_with("name = \"acme\"\nlayout = \"monorepo\"\n")
man_01_rejects_more_than_64_kib:       parse(&[b' '; MAX_BYTES + 1]).unwrap_err().problem == "the manifest is larger than 64 KiB"
man_01_rejects_invalid_utf8:           problem == "the manifest is not valid UTF-8"
man_02_missing_schema:                 problem == "`schema` is missing; this version reads schema 0"
man_02_other_schema:                   "schema = 1\n[project]\nname = \"a\"" -> "schema 1 is not supported; this version reads schema 0"
man_02_non_integer_schema:             "schema = \"0\"\n..." -> problem contains "must be an integer" and "this version reads schema 0"
man_02_schema_is_checked_before_unknown_keys:  "schema = 1\nfoo = 2\n..." -> the schema message, not an unknown-key one
man_03_name_rules:                     validate_name for "", 101 chars, "a\u{7}b", " a", "a\t" -> each NameProblem; "Ünïcode name 1" -> Ok
man_03_layout_values:                  "single" and "monorepo" parse; "both" is invalid with a position
man_04_unknown_key_is_named_with_position:  "...\n[project]\nname = \"a\"\ncolour = 1\n" -> problem contains "colour", position == Some(Position { line: 5, column: 1 })
man_04_unknown_table_is_rejected:      "[extra]" -> problem contains "extra"
prj_05_name_problem_has_the_position_of_the_value:  name = " a" -> problem contains "it starts or ends with whitespace", position on that line
prj_05_diagnostics_never_reproduce_source_lines:  a manifest whose bad line holds "SECRET-LINE-MARKER" -> problem does not contain it
prj_05_quoted_values_are_escaped_and_cut_to_100_characters: an unknown 300-char key with an ESC -> problem has no control character and quotes at most 100 characters of it
proptest man_01_arbitrary_bytes_never_panic(bytes in vec(any::<u8>(), 0..2048)) { let _ = parse(&bytes); }
proptest man_06_valid_names_round_trip(name in any valid name, layout in option of Layout) {
  parse(render(&m).as_bytes()) == Ok(m) }
```

- [x] **Step 3: Run** `cargo test --locked manifest` — expected: compile failure, then failures for every test above.
- [x] **Step 4: Implement** the five reading steps of D-02 (step 1, the file checks, belongs to PM-004). Generic parse: `toml::from_str::<toml::Table>`. Typed parse of the original text into private structs with `#[serde(deny_unknown_fields)]` and `name: toml::Spanned<String>`. Position: line and column computed from `toml::de::Error::span()` or the `Spanned` range, both counted from 1, the column in characters. Never use the error's `Display`; take `message()`, escape every control character, and cut any quoted key or value to 100 characters followed by `…`. Render with `toml::to_string` of a private struct `{ schema, project: { name, layout } }` after the header comment line.
- [x] **Step 5: Run** `cargo test --locked manifest` — expected: PASS. Then `scripts/check`.
- [x] **Step 6: Document** the manifest format, schema 0, name rules, and the compatibility policy (link ADR-004) in `docs/project.md`, section "Manifest".
- [x] **Step 7: Commit** (once authorized): `Add the project manifest model`.

**Done when:** the tests above pass; `cargo tree -e normal` lists only clap, serde, toml, and their dependencies; `scripts/check` passes.

### Task 2 · PM-002 · Detection rules

- **Status:** Done (commit `d464a13`; evidence in review.md)
- **Depends on:** nothing
- **Size:** M
- **Covers:** 001-DET-02 to 001-DET-04, 001-DET-06 (ordering), 001-DOC-01 (detection part)
- **Deliverables:** `src/detect.rs`; `serde_json` in `Cargo.toml`; `docs/project.md` section "Detection" with the marker tables, declarations, skipped directories, limits, and known gaps.

**Interfaces (produces):**

```rust
/// A path relative to the project directory, as raw bytes joined by `/`. The root is ".".
/// Ord: the root first, then by bytes.
pub struct RelPath(Vec<u8>);   // root(), from_bytes(Vec<u8>), as_bytes(), parent(), file_name(), display() -> String (lossy)
#[derive(PartialOrd, Ord, ..)] pub enum GapKind { EntryLimit, Unreadable, TooLarge, Unparsable }  // as_str: "entry_limit", ...
#[derive(PartialOrd, Ord, ..)] pub struct Gap { pub kind: GapKind, pub path: RelPath }
pub enum RootFile { CargoToml, PackageJson }
#[derive(Default, ..)] pub struct Listing {
    pub markers: Vec<RelPath>,                 // regular files whose name is a marker, any order
    pub root_files: Vec<(RootFile, Vec<u8>)>,  // contents read within the size limit
    pub gaps: Vec<Gap>,                        // gaps found by the walk
}
pub fn is_marker(file_name: &[u8]) -> bool;
pub fn analyze(listing: &Listing) -> Detection;
pub struct Detection {
    pub components: Vec<Component>,   // sorted by path
    pub declarations: Vec<RelPath>,   // sorted
    pub evidence: Vec<RelPath>,       // monorepo: the declarations; single: the project markers; else empty
    pub gaps: Vec<Gap>,               // sorted by kind, then path; walk gaps plus Unparsable
    pub layout: Detected,
}                                     // + fn complete(&self) -> bool { self.gaps.is_empty() }
pub struct Component { pub path: RelPath, pub technologies: Vec<Technology> }   // sorted by name
pub struct Technology { pub name: &'static str, pub evidence: Vec<RelPath> }    // sorted
pub enum Detected { Monorepo, Single, NoProjects, Ambiguous(Reason) }
pub enum Reason { SeveralProjects, DeclaredWithoutProjects, Incomplete }  // as_str: "several_projects", ...
```

The marker table is one `const` slice of `(pattern, technology, kind)` with exactly the rows of D-06. `*.ext` matches a name that ends with `.ext` and is longer than it. Matching is exact and case-sensitive. Two markers with the same technology in one directory, such as `go.mod` and `go.work`, give one technology with both files as evidence.

- [x] **Step 1: Write the failing tests** in `src/detect.rs`, building `Listing` values by hand:

```rust
det_02_markers_match_exact_names:        is_marker(b"Cargo.toml"), !is_marker(b"cargo.toml"), is_marker(b"main.tf"), !is_marker(b".tf")
det_02_marker_table_matches_docs:        parse the "Project markers" and "Technology markers" tables of
                                         include_str!("../docs/project.md") into (marker, technology) sets; equal to the code's sets
det_03_components_list_technologies_with_evidence:  markers [apps/web/package.json, apps/web/tsconfig.json] ->
                                         component "apps/web": Node.js [apps/web/package.json], TypeScript [apps/web/tsconfig.json]
det_04_declaration_and_two_project_dirs_is_monorepo:  pnpm-workspace.yaml, package.json, packages/a/package.json -> Monorepo, evidence [pnpm-workspace.yaml]
det_04_declaration_with_one_project_dir_is_ambiguous: pnpm-workspace.yaml, package.json -> Ambiguous(DeclaredWithoutProjects)
det_04_one_project_dir_is_single:        Cargo.toml, src-less -> Single, evidence [Cargo.toml]
det_04_no_project_markers_is_no_projects: Dockerfile only, and empty -> NoProjects
det_04_two_project_dirs_without_declaration_is_ambiguous: pyproject.toml, frontend/package.json -> Ambiguous(SeveralProjects)
det_04_incomplete_without_monorepo_is_ambiguous: Cargo.toml + gap -> Ambiguous(Incomplete); declaration + 2 dirs + gap -> Monorepo
det_04_cargo_workspace_rules:            members = ["a"] declares; bare [workspace], members = [], members = [42] do not
det_04_package_json_workspace_rules:     ["a"], {"packages": ["a"]} declare; [], {}, [1] do not;
                                         {"workspaces": [], "workspaces": ["a"]} declares (last key wins)
det_05_unparsable_root_file_is_a_gap:    root_files [(CargoToml, b"[[[")] -> gap Unparsable "Cargo.toml"; Cargo.toml still a project marker
det_06_layout_evidence_lists_every_declaration_sorted: lerna.json and pnpm-workspace.yaml -> evidence in byte order
det_06_root_component_sorts_first:       components "-x" and "." -> "." first
proptest det_06_order_of_the_listing_does_not_matter(listing, permutation) { analyze(shuffled) == analyze(listing) }
```

- [x] **Step 2: Run** `cargo test --locked detect` — expected: failures for every test above.
- [x] **Step 3: Implement.** Add `serde_json` as in the global constraints (`cargo fetch` once, as in PM-001). Implement `analyze` with the declaration rules of D-06 and the first-match table of D-07. `package.json` is read as `serde_json::Value`, whose duplicate-key behavior is the last value; root file contents that are not UTF-8 or do not parse produce an `Unparsable` gap.
- [x] **Step 4: Run** `cargo test --locked detect` — expected: PASS. Then `scripts/check`.
- [x] **Step 5: Document** in `docs/project.md`, section "Detection": the two marker tables with headings `### Project markers` and `### Technology markers` and columns `| Markers | Technology |` (markers in backticks, comma-separated), the declaration rules, the layout table of D-07, the skipped directories and limits of D-05, the case and normalization behavior of 001-DET-06, and the known gaps.
- [x] **Step 6: Commit** (once authorized): `Add the detection rules`.

**Done when:** the tests above pass, including the table comparison against `docs/project.md`.

### Task 3 · PM-003 · Bounded walk and the filesystem lint

- **Status:** Done (commit `215a3d1`; evidence in review.md)
- **Depends on:** PM-002
- **Size:** M
- **Covers:** 001-DET-01, 001-DET-05, 001-DET-06 (walk), 001-DET-07, D-10
- **Deliverables:** `src/files.rs` with the walk; the `std::fs` bans of D-10 in `clippy.toml`; `#![allow(clippy::disallowed_methods)]` added next to the existing allowance in `tests/cli.rs` and `tests/supply_chain.rs`.

**Interfaces:**
- Consumes: `detect::{Listing, RelPath, Gap, GapKind, RootFile, is_marker}`.
- Produces:

```rust
pub struct Limits { pub entries: usize, pub file_bytes: u64 }
pub const LIMITS: Limits = Limits { entries: 100_000, file_bytes: 1024 * 1024 };
/// Err only when the project directory itself cannot be listed:
/// Error::Io { action: "list", path: "the project directory".into(), source }.
pub fn walk(root: &Path, limits: &Limits) -> Result<Listing, Error>;
```

`Error::Io { action: &'static str, path: String, source: io::Error }` is added to `src/error.rs` here, with status Runtime and the message `error: could not {action} {path}: {source}\n`.

- [x] **Step 1: Add the lint.** Extend `clippy.toml` with the types and methods of D-10, each with the reason `File access goes through src/files.rs (Spec 001 plan D-10)`. Run `cargo clippy --all-targets --locked -- -D warnings`: expected to fail in the two test files until their allowances are added, then pass.
- [x] **Step 2: Write the failing tests** in `src/files.rs` (tempdir fixtures, `std::os::unix::fs::symlink`, permissions via `PermissionsExt`):

```rust
det_01_symlinks_are_not_followed:          link -> outside dir holding Cargo.toml; loop link -> no marker, no gap
det_01_hidden_and_listed_dirs_are_skipped: .git/Cargo.toml, node_modules/x/package.json, target/Cargo.toml -> not listed
det_01_deep_markers_are_found:             a/b/c/d/e/f/Cargo.toml -> listed
det_02_only_regular_files_are_markers:     a directory named package.json, and a FIFO named Cargo.toml (made with `mkfifo`) -> not listed
det_05_budget_counts_skipped_entries:      Limits { entries: 3, .. }; root with .git, node_modules, a/ (a/Cargo.toml) -> gap EntryLimit at "a"
det_05_directory_over_budget_contributes_nothing:  entries: 5; root has "big" (10 files incl. Cargo.toml) and "zzz/Cargo.toml" -> no marker from either, one gap EntryLimit "big"
det_05_root_over_budget_contributes_nothing:   entries: 3; root with Cargo.toml + 5 files -> no markers, gap EntryLimit "."
det_05_unreadable_directory_is_a_gap:      chmod 000 "secret" (skip if still readable) -> gap Unreadable "secret"
det_05_unlistable_root_is_an_error:        walk on a missing path -> Err(Error::Io { action: "list", .. })
det_05_root_files_over_the_size_limit_are_a_gap: file_bytes: 8; 16-byte Cargo.toml -> gap TooLarge "Cargo.toml", marker kept, no contents
det_06_case_insensitive_names_are_not_read_as_markers: root file "cargo.toml" -> no marker, no contents
proptest det_06_creation_order_does_not_change_the_listing(tree of ≤ 12 paths, two creation orders; 16 cases) {
  analyze(&walk(a)) == analyze(&walk(b)) }
```

- [x] **Step 3: Run** `cargo test --locked files` — expected: failures.
- [x] **Step 4: Implement** `walk` as specified in D-05: explicit stack; list each directory fully while counting against the remaining budget, stopping the listing as soon as it would pass it; on any listing or `file_type` error, drop that directory's entries and record `Unreadable`; sort entries by name bytes; push subdirectories in reverse order; read the root `Cargo.toml` and `package.json` by their listed names, with `take(file_bytes + 1)`, checking `File::metadata().is_file()` on the handle. `src/files.rs` starts with `#![allow(clippy::disallowed_types, clippy::disallowed_methods)]` and a comment pointing to plan D-10.
- [x] **Step 5: Run** `cargo test --locked files` — expected: PASS. Then `scripts/check`, and confirm that `grep -rn "std::fs\|fs::" src --include=*.rs` shows file access only in `src/files.rs`.
- [x] **Step 6: Commit** (once authorized): `Add the bounded directory walk`.

**Done when:** the tests above pass; a scratch call of `std::fs::read` in `src/detect.rs` makes clippy fail (checked, then reverted).

### Task 4 · PM-004 · Reading and creating the manifest file

- **Status:** Done (commit `40d61d5`; evidence in review.md)
- **Depends on:** PM-001, PM-003
- **Size:** M
- **Covers:** 001-FS-01, 001-FS-03, 001-FS-04, 001-INI-04, 001-INI-05, the file part of 001-INI-06, D-02 step 1, D-04
- **Deliverables:** reading, creation, and clean-up in `src/files.rs`; new `Error` variants in `src/error.rs`.

**Interfaces:**
- Consumes: `manifest::{MAX_BYTES, PATH}`, `Error::Io`.
- Produces:

```rust
pub fn read_manifest(root: &Path) -> Result<Vec<u8>, Error>;   // at most MAX_BYTES + 1 bytes
pub fn ensure_absent(root: &Path) -> Result<(), Error>;        // Error::AlreadyExists if anything named .vegapunk exists
pub fn create_manifest(root: &Path, contents: &[u8]) -> Result<Created, Error>;  // D-04 steps 1–4, undoing itself on failure
#[must_use] pub struct Created { /* paths it made */ }
impl Created { pub fn undo(self) -> Result<(), Vec<String>>; }  // Err: names of what is left
// src/error.rs, all Runtime:
Error::AlreadyExists        // "error: .vegapunk already exists, so init changed nothing\nIf an earlier vegapunk init was interrupted, remove .vegapunk and run it again.\n"
Error::NoManifest           // "error: no Vegapunk project here: .vegapunk/project.toml was not found\nRun vegapunk init to create one.\n"
Error::WrongFileType { path: &'static str, expected: &'static str, found: &'static str }
                            // "error: .vegapunk is a symbolic link, not a directory\n"
Error::LeftBehind { cause: Box<Error>, left: Vec<String> }
                            // cause's message, then "error: could not clean up; left behind: {left, comma-separated}\n"
```

`found` is one of `a symbolic link`, `a directory`, `a regular file`, `a FIFO`, `a socket`, `a device`, `something else`.

- [x] **Step 1: Write the failing tests** in `src/files.rs`:

```rust
fs_01_symlinked_manifest_is_refused:        .vegapunk/project.toml -> link -> WrongFileType { found: "a symbolic link", .. }
fs_01_symlinked_vegapunk_dir_is_refused:    .vegapunk -> link to a dir with project.toml -> WrongFileType
fs_01_file_named_vegapunk_is_refused:       .vegapunk is a regular file -> WrongFileType { expected: "a directory", .. }
fs_03_fifo_manifest_is_refused_without_blocking:  mkfifo .vegapunk/project.toml -> WrongFileType { found: "a FIFO", .. }, returns
fs_01_directory_at_manifest_path_is_refused: WrongFileType { found: "a directory", .. }
prj_04_missing_manifest:                    empty dir, and .vegapunk without project.toml -> NoManifest
man_01_read_stops_after_the_limit:          a 1 MiB file -> read_manifest returns MAX_BYTES + 1 bytes
ini_04_anything_named_vegapunk_blocks:      empty dir, file, dangling link -> ensure_absent == Err(AlreadyExists)
ini_05_creates_exactly_two_entries:         create_manifest -> tree is exactly [.vegapunk/, .vegapunk/project.toml] with the given bytes
ini_05_create_refuses_an_existing_dir:      .vegapunk made after ensure_absent -> AlreadyExists, nothing changed
fs_04_undo_removes_only_what_it_created:    create, add .vegapunk/other.txt, undo -> project.toml gone, other.txt and .vegapunk kept, Err(vec![".vegapunk".into()])
fs_04_undo_leaves_an_empty_tree:            create, undo -> Ok, root empty
ini_06_failed_creation_cleans_up:           read-only root (skip as root) -> Err(Io), nothing left
```

- [x] **Step 2: Run** `cargo test --locked files` — expected: the new tests fail.
- [x] **Step 3: Implement** with `symlink_metadata` checks before opening, `File::metadata()` on the handle, `take(MAX_BYTES + 1)`; creation as D-04 steps 1–4 with `create_dir`, `OpenOptions::new().write(true).create_new(true)`, `sync_all`, `rename`, then `File::open(dir).sync_all()` for `.vegapunk` and the root. `undo` uses `remove_file` on the names it created and `remove_dir`, never `remove_dir_all`.
- [x] **Step 4: Run** `cargo test --locked files` — expected: PASS. Then `scripts/check`.
- [x] **Step 5: Commit** (once authorized): `Read and create the manifest file safely`.

**Done when:** the tests above pass; `grep -n "remove_dir_all\|File::create\|fs::write" src/files.rs` finds nothing.

### Task 5 · PM-005 · Report rendering

- **Status:** Done (commit `2f96df3`; evidence in review.md)
- **Depends on:** PM-001, PM-002
- **Size:** M
- **Covers:** 001-PRJ-02, 001-PRJ-03, 001-FS-02, 001-INI-07 (format), the stderr text of 001-INI-03 (D-11, D-08)
- **Deliverables:** `src/report.rs`; `write_output` moves from `src/cli.rs` to `report::write`, with its tests.

**Interfaces:**
- Consumes: `manifest::Layout`, `detect::{Detection, Detected, Reason, RelPath}`.
- Produces:

```rust
pub enum Source { Manifest, Detection }
pub enum LayoutView { Decided { layout: Layout, source: Source, evidence: Vec<RelPath> }, NoProjects, Ambiguous(Reason) }
pub fn layout_view(decision: Option<Layout>, detection: &Detection) -> LayoutView;
pub struct Report<'a> { pub name: &'a str, pub layout: LayoutView, pub detection: &'a Detection }
pub fn text(report: &Report<'_>) -> String;
pub fn json(report: &Report<'_>) -> String;          // serde_json::to_string_pretty + "\n"
pub fn undecided(detection: &Detection, name: Option<&str>, json: bool) -> String;  // full stderr text, starting "error: "
pub fn escape(text: &str) -> String;                 // every control character, newline and tab included
pub fn write(stdout: &mut dyn Write, text: &str) -> Result<(), Error>;  // BrokenPipe -> Ok(())
```

- [x] **Step 1: Write the failing tests** in `src/report.rs`:

```rust
prj_02_text_report_matches_d11:       the D-11 sample detection -> exactly the D-11 text block
prj_02_undecided_layout_says_how_to_decide: Ambiguous(SeveralProjects), no decision -> "Layout:" line mentions
                                      "layout = \"single\"" and "layout = \"monorepo\"" and ".vegapunk/project.toml"
prj_02_no_projects_says_nothing_to_decide: NoProjects -> "Layout:    undecided: no projects found yet, nothing to decide"
prj_02_gaps_are_listed:               gaps -> "Detection: incomplete" then "  stopped at 100,000 entries in: big", "  could not list: secret", "  could not parse: package.json"
prj_03_json_has_fixed_keys_in_order:  keys in order version, project{name, manifest, schema}, layout{value, source, evidence, undecided}, components, detection{complete, gaps}
prj_03_json_undecided_values:         each Reason -> "several_projects", "declared_without_projects", "incomplete"; NoProjects -> "no_projects"
fs_02_control_characters_are_escaped_in_text: component "a\u{1b}b" -> text contains "a\\u{1b}b", no control character
fs_02_json_escapes_control_characters: same -> JSON contains "a\\u001bb" and parses
fs_02_non_utf8_paths_sort_by_bytes_before_display: [b"a\xff", b"a\xfe"] -> "a\u{fffd}" twice, in byte order
ini_03_undecided_lists_components_and_commands: D-11 stderr sample, exactly
ini_03_suggestions_repeat_name_and_json: name "it's -x", json -> "vegapunk init --layout monorepo --name='it'\\''s -x' --json"
```

`write` keeps the Spec 000 tests (`cli_07_...`, `rob_02_...`), moved with it.

- [x] **Step 2: Run** `cargo test --locked report` — expected: failures.
- [x] **Step 3: Implement.** Text columns are aligned by character count. JSON uses private `#[derive(Serialize)]` structs whose field order is the key order; paths go through `RelPath::display`. Pattern-marker evidence in text shows the first file and `(+N more)`.
- [x] **Step 4: Run** `cargo test --locked` — expected: PASS. Then `scripts/check`.
- [x] **Step 5: Commit** (once authorized): `Render the project report as text and JSON`.

**Done when:** the tests above pass; the Spec 000 output tests still pass from their new place.

### Task 6 · PM-006 · `vegapunk project`

- **Status:** Done (commit `99a337d`; evidence in review.md)
- **Depends on:** PM-004, PM-005
- **Size:** M
- **Covers:** 001-PRJ-01 to 001-PRJ-05, 001-CLI-01 to 001-CLI-04, 001-DET-07, 001-FS-02, 001-FS-03; AC-007, AC-009, AC-011 (manifest part)
- **Deliverables:** `src/project.rs` with `show`; the `project` subcommand in `src/cli.rs`; `src/main.rs` passes `std::env::current_dir()`; `Error::InvalidManifest`; `tests/project.rs`.

**Interfaces:**
- Consumes: everything above.
- Produces:

```rust
// src/cli.rs (signature change; update its unit-test helper)
pub fn run<I, T>(args: I, current_dir: io::Result<PathBuf>, stdout: &mut dyn Write, stderr: &mut dyn Write) -> Status;
// src/project.rs
pub fn show(root: &Path, json: bool, stdout: &mut dyn Write) -> Result<(), Error>;
// src/error.rs, Runtime:
Error::InvalidManifest(manifest::Invalid)   // "error: invalid manifest .vegapunk/project.toml:{line}:{column}: {problem}\n", without ":{line}:{column}" when unknown
```

A `current_dir` error becomes `Error::Io { action: "read", path: "the current directory".into(), .. }`, only when a command runs. `tests/project.rs` has helpers `vegapunk_in(dir, args) -> Output` (empty environment, as in `tests/cli.rs`), `tree(dir, &[(path, contents)])`, and `snapshot(dir) -> Vec<(PathBuf, Vec<u8>)>`.

- [x] **Step 1: Write the failing tests.** In `src/cli.rs`: `prj_01_missing_current_directory_is_a_runtime_error` (`run(["vegapunk", "project"], Err(NotFound.into()), ..)` → `Status::Runtime`; `["vegapunk", "--help"]` with the same error → `Status::Success`). In `tests/project.rs`, with a hand-written manifest:

```rust
prj_01_reports_and_changes_nothing:        snapshot before == after; exit 0; stdout starts "Project:   acme\n"
prj_03_json_is_one_object:                 --json -> serde_json::from_slice ok, stderr empty
prj_04_no_manifest_suggests_init:          exit 3, stderr contains "vegapunk init", stdout empty
prj_05_invalid_manifests:                  AC-007 cases, each -> exit 3, stderr starts "error: ", no line of the manifest, no hang
                                           (FIFO case runs with a 10-second timeout)
s001_cli_01_help_lists_both_commands:      --help stdout contains "init" and "project"; `project --help` mentions --json
s001_cli_03_json_changes_stdout_only:      --json with no manifest -> stderr is the same plain text as without it
fs_01_det_01_hostile_trees:                AC-009: outside link, loop, unreadable dir (skipped as root), "a\u{1b}b/Cargo.toml"
fs_02_non_utf8_names_are_shown_lossily_in_byte_order:  #[cfg(target_os = "linux")] dirs b"x\xff", b"x\xfe" each with Cargo.toml
proptest fs_03_arbitrary_manifest_bytes(bytes; 64 cases) { exit code is 0 or 3 }
```

- [x] **Step 2: Run** `cargo test --locked` — expected: the new tests fail.
- [x] **Step 3: Implement** `show`: `files::read_manifest` → `manifest::parse` → `files::walk(root, &files::LIMITS)` → `detect::analyze` → `report::layout_view(manifest.layout, ..)` → `report::text` or `report::json` → `report::write`. In `cli.rs`, the `project` subcommand with `--json` (`ArgAction::SetTrue`), and `disable_help_subcommand(true)`.
- [x] **Step 4: Run** `cargo test --locked` — expected: PASS, Spec 000 suites included (update their help-text assertions only where the new usage line requires it). Then `scripts/check`.
- [x] **Step 5: Commit** (once authorized): `Add vegapunk project`.

**Done when:** the tests above pass; `vegapunk project` in a scratch copy of a real repository prints a report and leaves `git status` clean.

### Task 7 · PM-007 · `vegapunk init`

- **Status:** Done (commit `710190b`; evidence in review.md)
- **Depends on:** PM-006
- **Size:** M
- **Covers:** 001-INI-01 to 001-INI-08, 001-MAN-06, 001-FS-04; AC-001 to AC-006, AC-008, AC-010, AC-016, AC-017
- **Deliverables:** `project::init`; the `init` subcommand; `Error::InvalidName` and `Error::LayoutUndecided`; tests in `src/project.rs` and `tests/project.rs`.

**Interfaces:**

```rust
pub struct InitOptions { pub name: Option<OsString>, pub layout: Option<Layout>, pub json: bool }
pub fn init(root: &Path, options: &InitOptions, stdout: &mut dyn Write) -> Result<(), Error>;
// src/error.rs, Usage:
Error::InvalidName { shown: String, problem: NameProblem }
    // "error: cannot use '{shown}' as the project name: {problem}\nChoose a name with --name, for example: vegapunk init --name my-project\n"
Error::LayoutUndecided(String)   // the text from report::undecided
```

Order inside `init` (001-INI-08): name (from `--name`, else `root.file_name()`, `NoName` for `/`) → `files::ensure_absent` → `files::walk` → `detect::analyze` → layout (decision, detection, nothing to decide, or `LayoutUndecided`) → `manifest::render` → build the report → `files::create_manifest` → `report::write("Created .vegapunk/project.toml\n\n" + text)` or the JSON alone → on a write error, `Created::undo`, returning `Output` or `LeftBehind`.

- [x] **Step 1: Write the failing tests.** In `src/project.rs` (tempdir, injected writers):

```rust
ini_06_failed_report_write_removes_everything:  writer fails after 10 bytes -> Err(Output), root empty       (AC-017)
ini_06_failed_flush_removes_everything:          writer fails on flush -> Err(Output), root empty            (AC-017)
ini_06_broken_pipe_keeps_the_manifest:           BrokenPipe -> Ok, manifest present
ini_08_name_is_checked_before_existing_dir:      .vegapunk exists, name " x" -> InvalidName                   (AC-016)
ini_08_existing_dir_is_checked_before_layout:    .vegapunk exists, ambiguous tree -> AlreadyExists           (AC-016)
```

In `tests/project.rs`:

```rust
ini_01_empty_directory:                    AC-001: exit 0; manifest == render(dir name, None); report "nothing to decide"; Dockerfile-only case lists Containers
ini_02_invalid_directory_name_needs_name:  dir " lead" -> exit 2, stderr contains "--name", nothing created; with --name ok
ini_03_single_rust_project:                AC-002: no layout in manifest; report "Layout:    single, detected from Cargo.toml"
ini_03_pnpm_monorepo:                      AC-003 both runs
ini_03_ambiguous_then_answered:            AC-004: exit 2 + nothing written + both commands; then --layout monorepo -> layout = "monorepo"
ini_04_second_init_changes_nothing:        AC-005: bytes identical, exit 3
ini_07_json_prints_only_json:              --json stdout parses; no "Created" line
prj_01_project_matches_init_report:        AC-006: `project` text == init text without its first two lines; tree unchanged
man_06_det_06_creation_order:              AC-008: two trees, different creation orders, `init --name acme` -> identical stdout and manifest bytes
det_05_entry_limit:                        AC-010: 100,001 empty files in "many/" plus Cargo.toml -> init exit 2 naming the gap; --layout single exit 0, report "Detection: incomplete"
ini_06_read_only_directory_fails_with_3_and_leaves_nothing: chmod 555 (skip as root) -> exit 3, tree unchanged
ini_06_full_stdout_leaves_nothing_behind:  #[cfg(target_os = "linux")] stdout = /dev/full -> exit 3, no .vegapunk
```

- [x] **Step 2: Run** `cargo test --locked` — expected: the new tests fail.
- [x] **Step 3: Implement** `init` in the order above and the `init` subcommand: `--name` with `value_parser!(OsString)`, `--layout` with `PossibleValuesParser::new(["single", "monorepo"])`, `--json`.
- [x] **Step 4: Run** `cargo test --locked` — expected: PASS. Then `scripts/check`.
- [x] **Step 5: Commit** (once authorized): `Add vegapunk init`.

**Done when:** the tests above pass, and each AC listed under **Covers** maps to a named test.

### Task 8 · PM-008 · Argument hardening

- **Status:** Done (commit `0025194`; evidence in review.md)
- **Depends on:** PM-006
- **Size:** S
- **Covers:** 001-CLI-01 (help surface), 001-CLI-05; AC-015
- **Deliverables:** the escaped re-parse in `src/cli.rs` (D-08); updates to `tests/cli.rs`.

- [x] **Step 1: Write the failing tests** in `tests/cli.rs`:

```rust
s001_cli_05_newline_cannot_forge_a_line:    run(["--help=\nerror: forged"]) -> exit 2; no stderr line starts with "error: forged"; stderr contains "\\n"
s001_cli_05_newline_in_layout_is_escaped:    ["init", "--layout", "x\ny"] -> exit 2; no stderr line starts with "y"
s001_cli_05_tabs_are_escaped:                ["a\tb"] -> stderr contains "a\\tb" (replaces cli_06_tabs_in_arguments_are_kept_in_errors)
s001_cli_05_backslash_name_keeps_the_original_outcome: ["init", "--name", "a\\nb", "--bogus"] -> exit 2, names "--bogus"
s001_cli_01_no_help_command:                 ["help"] -> exit 2
s001_cli_01_version_only_at_top_level:       ["init", "--version"] -> exit 2; ["--version"] -> exit 0
s001_cli_01_help_after_invalid_name:         ["init", "--name", " x", "--help"] -> exit 0, help on stdout
```

In the property test `rob_01_rob_03_cli_05_arbitrary_arguments`, add `prop_assume!` that no argument equals `init` or `project`, since those commands now have side effects or need a manifest.

- [x] **Step 2: Run** `cargo test --locked --test cli` — expected: the new tests fail.
- [x] **Step 3: Implement** in `cli::execute`: on a parse error, if any argument contains a control character, re-parse arguments escaped with `escape_default` per control character; use the second error when its `kind()` matches the first, else `command().error(kind, format!("invalid arguments: {}", escaped args joined by spaces))`. Keep the newline and tab exception in `escape_controls`: it applies to clap's rendered text, whose own line breaks must stay, and user input now reaches it already escaped.
- [x] **Step 4: Run** `cargo test --locked` — expected: PASS. Then `scripts/check`.
- [x] **Step 5: Commit** (once authorized): `Escape every control character in argument errors`.

**Done when:** AC-015 passes and no Spec 000 test was deleted without a replacement named for the requirement it still verifies.

### Task 9 · PM-009 · Documentation

- **Status:** Done (commit `6f24a17`; evidence in review.md)
- **Depends on:** PM-007, PM-008
- **Size:** S
- **Covers:** 001-DOC-01 to 001-DOC-05; AC-014
- **Deliverables:** as in plan D-13: `docs/cli.md` (both commands, options, text and JSON output with the key list of D-11, exit codes with examples, the removed newline limitation, `init` partial-stdout note), `docs/security.md` (boundary crossed, its controls, the concurrency assumption, the lint), `docs/architecture.md` (modules as current; the two settled decisions leave the open list), `docs/roadmap.md` (Goals 002 and 004, release pipeline), `docs/adr/README.md` (ADR-004 row), `AGENTS.md` (map), `README.md` (help transcript from the built binary), `docs/project.md` completed.

- [x] **Step 1: Write** each change. Regenerate the README transcript with `cargo run --locked -q -- --help`.
- [x] **Step 2: Audit:** for each sentence in the changed documents that describes behavior, find the test or code that backs it; list unbacked ones and fix the text. Run `scripts/check`, and check that every relative Markdown link resolves (a short script, not committed).
- [x] **Step 3: Commit** (once authorized): `Document the project manifest and its commands`.

**Done when:** AC-014 holds and is recorded in `review.md` with the audit list.

### Task 10 · PM-010 · Dogfooding

- **Status:** Done (commit `0c86c5b`; evidence in review.md)
- **Depends on:** PM-007
- **Size:** S
- **Covers:** AC-012
- **Deliverables:** `.vegapunk/project.toml` at the repository root.

- [x] **Step 1:** Run `cargo run --locked -q -- init` at the repository root. Expected: exit 0, `Layout:    single, detected from Cargo.toml`, component `.` with Rust and no other component. If anything else appears, stop and report it: it is either a detection defect or a stray fixture.
- [x] **Step 2:** Run `cargo run --locked -q -- project --json` and record the output in `review.md`.
- [x] **Step 3: Commit** (once authorized): `Add Vegapunk's own project manifest`.

**Done when:** the manifest is in the tree and `vegapunk project` succeeds on the repository in CI-equivalent conditions (`scripts/check` passes).

### Task 11 · PM-011 · Close-out

- **Status:** Done, except step 5: CI runs once the branch is pushed. The maintainer accepted ADR-004 on 2026-12-04 (step 6).
- **Depends on:** PM-009, PM-010
- **Size:** M
- **Covers:** AC-013, AC-018; the definition of done
- **Deliverables:** `review.md` completed: each AC with its evidence, the evaluations, and the code-review rounds.

- [ ] **Step 1:** `scripts/check` and `scripts/check --offline`; record both outputs.
- [ ] **Step 2:** `cargo mutants` on `src/manifest.rs`, `src/detect.rs`, `src/files.rs`, `src/report.rs`, `src/project.rs`; every surviving mutant is killed by a new test or justified in `review.md`.
- [ ] **Step 3:** `cargo llvm-cov` with `LLVM_PROFILE_FILE` forwarded; record line coverage per new module and explain any uncovered branch.
- [ ] **Step 4:** Codex code review, round 1, as in Spec 000's review: a private clone at the reviewed commit, `codex exec` without network, and a clean `git status` afterwards; fix findings; round 2 only if round 1 found a blocker or major issue. At most two rounds (D-12). Mark author-written fixes as not re-verified until a reviewer checks them.
- [ ] **Step 5:** After the maintainer authorizes pushing, CI on Linux and macOS; record the run IDs.
- [ ] **Step 6:** Ask the maintainer to accept or reject ADR-004 (AC-018). Spec 001 closes only after that.

**Done when:** every AC in spec section 7 has evidence in `review.md`, and every review finding is fixed or explicitly accepted.
