# Spec 003 — Technical Plan

This plan describes how to meet [spec.md](spec.md), under [ADR-006](../../docs/adr/006-discovery-reads-names.md). The plans of Specs 001 and 002 still apply unless a section below changes them. Revised after the Codex review of the spec and this plan ([review.md](review.md), section 1).

## 1. Modules

One new module, no new dependency:

| File | Change | Requirements |
|---|---|---|
| `src/discover.rs` (new) | The discovery marker table, matching a listed entry against it, parsing `.git/HEAD`, and turning a listing into findings. No I/O, like `detect.rs`. | 003-DIS-01 to 003-DIS-04, 003-DIS-06, 003-VCS-01, 003-VCS-02 |
| `src/detect.rs` | `Listing` carries the discovery entries and the head's bytes; the layout rule ignores gaps in listed hidden directories | 003-DET-01 |
| `src/files.rs` | The walk lists the listed hidden directories, collects discovery entries, and reads `.git/HEAD` | 003-DIS-05, 003-VCS-02, 003-FS-01 |
| `src/report.rs` | The repository section of both reports | 003-REP-01, 003-REP-02 |
| `src/text.rs` | `escape` also escapes Unicode bidirectional formatting characters | 003-REP-03 |
| `src/project.rs` | `init` and `project` pass the findings to the report | 003-DIS-01 |

## 2. Technical decisions

### D-01 · The marker table

```rust
pub enum Category { VersionControl, Ci, TestConfiguration, CodeQuality, AgentInstructions, Documents }
enum Entry { File, Directory }
enum Place { Anywhere, In(&'static [&'static str]) }   // directory paths, "." for the root
enum Pattern { Name(&'static str), Extension(&'static str), Config(&'static str), Stem(&'static str), Prefix(&'static str) }
struct Marker { pattern: Pattern, entry: Entry, place: Place, category: Category, name: &'static str }
const MARKERS: &[Marker] = &[ ... ];
```

- `Extension("yml")` keeps Spec 001's meaning: a non-empty stem, a dot, then the extension.
- `Config("jest.config")` matches the stem, a dot, and one of the configuration extensions `js`, `cjs`, `mjs`, `ts`, `cts`, `mts`, `json`, `jsonc`, `json5`, `yaml`, `yml`, and `toml`, written `jest.config.{js,…}` in the documentation, so that backups such as `jest.config.js.bak` and templates such as `eslint.config.js.example` never match.
- `Stem("README")` matches the stem alone, or the stem, a dot, and a non-empty extension without another dot: `README`, `README.md`, but not `README.md.orig`. Written `README`, `README.*`.
- `Prefix("LICENSE-")` matches a name that starts with the prefix and has at least one more byte, without a dot after the prefix: `LICENSE-MIT`, not `LICENSE-MIT.bak`. Written `LICENSE-*`.
- `Place::Anywhere` means any directory the walk enters that has no hidden component. `Place::In` lists exact directory paths.
- In the documents category, the name and the pattern are compared after ASCII lowercasing both (003-DIS-04). Everywhere else, bytes are compared as they are.
- `pub fn marker(directory: &RelPath, name: &[u8], entry: Entry) -> Option<&'static Marker>` finds the one marker for an entry. A unit test checks that no entry can match two discovery markers, so the table's order never matters. The technology table is separate (003-DIS-03).

The tables, with the evidence each gives:

- **Version control.** At `.`: `.git` directory or regular file (Git), `.hg`, `.svn`, `.jj` directories (Mercurial, Subversion, Jujutsu).
- **CI.** `*.yml` and `*.yaml` files in `.github/workflows` (GitHub Actions); at `.`: `.gitlab-ci.yml` (GitLab CI), `azure-pipelines.yml` (Azure Pipelines), `bitbucket-pipelines.yml` (Bitbucket Pipelines), `Jenkinsfile` (Jenkins), `.travis.yml` (Travis CI); `config.yml` in `.circleci` (CircleCI); `pipeline.yml` and `pipeline.yaml` in `.buildkite` (Buildkite).
- **Test configuration,** anywhere (`.*` here means the configuration extensions): `jest.config.*` (Jest), `vitest.config.*` (Vitest), `playwright.config.*` (Playwright), `cypress.config.*` and `cypress.json` (Cypress), `karma.conf.*` (Karma), `.mocharc.*` (Mocha), `pytest.ini` and `conftest.py` (pytest), `tox.ini` (tox), `noxfile.py` (Nox), `phpunit.xml` and `phpunit.xml.dist` (PHPUnit), `.rspec` (RSpec).
- **Code quality,** anywhere: `.editorconfig` (EditorConfig); `.prettierrc`, `.prettierrc.*`, `prettier.config.*` (Prettier); `eslint.config.*`, `.eslintrc`, `.eslintrc.*` (ESLint); `biome.json`, `biome.jsonc` (Biome); `.stylelintrc`, `.stylelintrc.*`, `stylelint.config.*` (Stylelint); `rustfmt.toml`, `.rustfmt.toml` (rustfmt); `clippy.toml`, `.clippy.toml` (Clippy); `deny.toml` (cargo-deny); `ruff.toml`, `.ruff.toml` (Ruff); `.flake8` (Flake8); `mypy.ini`, `.mypy.ini` (mypy); `.golangci.yml`, `.golangci.yaml`, `.golangci.toml`, `.golangci.json` (golangci-lint); `.rubocop.yml` (RuboCop); `.pre-commit-config.yaml` (pre-commit); `lefthook.yml`, `lefthook.yaml` (Lefthook); `commitlint.config.*`, `.commitlintrc`, `.commitlintrc.*` (commitlint). At `.`: a `.husky` directory (Husky).
- **Agent instructions.** Anywhere: `AGENTS.md` (AGENTS.md), `CLAUDE.md` (Claude Code), `GEMINI.md` (Gemini CLI). In `.claude`: `CLAUDE.md` (Claude Code). At `.`: `.cursorrules` (Cursor), `.windsurfrules` (Windsurf). In `.cursor`: a `rules` directory (Cursor). In `.github`: `copilot-instructions.md` (GitHub Copilot).
- **Documents,** case-insensitive. At `.`, `.github`, and `docs`: `README`, `README.*` (README). At `.`: `LICENSE`, `LICENSE.*`, `LICENSE-*`, `LICENCE`, `LICENCE.*`, `COPYING`, `COPYING.*` (License); `CHANGELOG`, `CHANGELOG.*` (Changelog). At `.`, `.github`, and `docs`: `CONTRIBUTING`, `CONTRIBUTING.*` (Contributing guide); `SECURITY`, `SECURITY.*` (Security policy); `CODE_OF_CONDUCT`, `CODE_OF_CONDUCT.*` (Code of conduct); `CODEOWNERS` (Code owners). Directories: `adr` at `.`, in `docs`, and in `doc`; `decisions` in `docs` and in `docs/architecture` (Architecture decisions).

Documents are matched after ASCII lowercasing the name and the pattern. The `docs` and `doc` places are walked directories, so exclusions and skipped names apply to them as to any other.

### D-02 · The walk

`files::walk` keeps its order, and the walk's budget counts exactly what it counted before. Three rules change:

1. **Which directories are entered.** `fn enter(path: &RelPath, name: &[u8]) -> bool` is true for the seven listed hidden directories; otherwise false for any path with a hidden component; otherwise true unless the name is skipped. The excluded check stays as it is, so an excluded listed hidden directory is not entered.
2. **The budget of listed hidden directories.** A directory with a hidden component is listed with `Limits::hidden_entries` (1,000) as its budget, and its entries are not subtracted from the walk's remaining budget. Over that limit, the walk records an `EntryLimit` gap at that directory and goes on to the next directory instead of stopping; a failed listing records `Unreadable` as before. When the walk's own budget runs out, it skips every pending directory without a hidden component, as it stopped before, but still lists the pending listed hidden directories. `files::cost` charges a listing to the walk's budget, on success and on failure alike. The root listing still counts the entries `.git`, `.github`, and the others once each, as it always did.
3. **What is collected.** For each file of a listed directory, and each directory whose own path is not excluded, the walk asks `discover::marker` and pushes `(path, Entry)` into `listing.discovered` when it matches. Spec 001's `is_marker` is asked only in directories without a hidden component, so `.github/workflows/Cargo.toml` is never a project marker. Directory entries are checked before deciding whether to enter them, so `docs/adr` is evidence even though the walk also enters it.

When the walk lists `.git` and finds `HEAD` as a regular file, `read_head` opens it, checks on the open handle that it is a regular file with one link, and reads at most 1 KiB (and one byte more, to tell a larger file). It stores `listing.head = HeadFile::Read(bytes)`, or `HeadFile::Unusable` when any check or read fails or the file is too large. A `HEAD` of another type leaves `HeadFile::NotRead`. None of these is a gap (003-VCS-02).

`Listing` gains:

```rust
pub discovered: Vec<(RelPath, Entry)>,   // in walk order
pub head: HeadFile,                      // NotRead, Unusable, or Read(Vec<u8>)
```

### D-03 · The head

`discover::parse_head(bytes: &[u8]) -> GitHead`, with `GitHead::{Branch(String), Detached, Unknown, File}`:

1. Strip one final `\n`, if present. Any other `\n` or `\r` left makes the head unknown.
2. `ref: refs/heads/` followed by a valid branch name: `Branch`. A valid branch name is 1 to 255 bytes of UTF-8 and follows Git's rules for reference names (`git check-ref-format --branch`), with one more: no control character at all, C1 included, which Git allows. So: no control character, no space, `~`, `^`, `:`, `?`, `*`, `[`, or `\`; no `..` and no `@{`; it does not start with `-` or `/`, does not end with `/`, `.`, or `.lock`, and has no empty component and no component that starts with `.` or ends with `.lock`; and it is not `@` or `HEAD`.
3. Exactly 40 or 64 bytes, each in `0-9a-f`: `Detached`.
4. Anything else: `Unknown`. Nothing of the content is kept.

A `.git` regular file gives `File` without reading anything. `HeadFile::Unusable` and `HeadFile::NotRead` under a `.git` directory give `Unknown`.

### D-04 · Findings

`discover::findings(listing: &Listing) -> Repository`:

```rust
pub struct Finding { pub category: Category, pub name: &'static str, pub evidence: Vec<RelPath>, pub head: Option<GitHead> }
pub struct Repository { pub findings: Vec<Finding> }   // sorted by category, then name bytes
```

Entries are grouped by `(category, name)` in a `BTreeMap`; evidence is a `BTreeSet<RelPath>`, so order follows `RelPath`'s (001-DET-06). Only Git has a head; the two Git markers (directory and file) give one finding. Every lookup goes through `discover::marker` again, so a listing built by hand in tests behaves as one built by the walk.

### D-05 · Gaps and the layout

A gap whose path has a hidden component is a discovery gap: only listed hidden directories can produce one, because no other hidden directory is listed. `analyze` builds the layout from the other gaps exactly as before, so Spec 001's decision table, including the precedence of `monorepo`, is untouched. `Detection::complete()` still means "no gap at all", so reports say `incomplete` and list every gap. A discovery gap at its limit is reported as `stopped at 1,000 entries in .github/workflows`.

### D-06 · Reports

Text, after the components and before `Detection:`:

```
Repository:
  Version control      Git, branch main      .git
  CI                   GitHub Actions        .github/workflows/ci.yml, .github/workflows/release.yaml
                       GitLab CI             .gitlab-ci.yml
  Not found:           test configuration
```

- The category column is 21 characters wide: the longest label, `Agent instructions`, and three spaces. The name column is as wide as the longest name shown, Git's head included, plus three spaces, as in the components.
- Labels: `Version control`, `CI`, `Test configuration`, `Code quality`, `Agent instructions`, `Documents`. In the `Not found:` row they are lowercased, except `CI`, and joined by `, `. When detection is incomplete, the row ends with ` (detection is incomplete)`, and so does `Repository: nothing found`.
- Git's name: `Git, branch <name>`, `Git, detached HEAD`, `Git, head unknown`, `Git, .git is a file`.
- Evidence: up to three paths joined by `, `; with more, the first three and ` (+N more)`.
- No finding at all: the section is `Repository: nothing found`, after one blank line, like the other sections.

JSON: `JsonRepository` with the six arrays in order, between `components` and `detection`. A finding is `{ "name", "evidence" }`, plus `head` for version control: `{ "state", "branch" }` for Git, with `state` one of `branch`, `detached`, `unknown`, and `file`, and `null` for the others. Field order is key order.

`manifest::validate_name` and `manifest::validate_exclude` refuse the same characters, after control characters, with `NameProblem::Bidirectional` and `PathProblem::Bidirectional`, so that a name or path that holds one never reaches a manifest, a suggested shell command, or an edit by hand, where escaping would change what is pasted.

`text::escape` also escapes U+061C, U+200E, U+200F, U+202A to U+202E, and U+2066 to U+2069 as `\u{…}`, like control characters. It is the one escaping function for text output, so every report and diagnostic gains this (003-REP-03). The JSON report writes the same characters, DEL, and the C1 control characters as `\uXXXX` escapes after serialization, since `serde_json` escapes only the other control characters: they can only appear inside strings, so a parser reads the same values.

### D-07 · Documentation and its test

`docs/project.md` gains a section "Repository discovery" with one table per category: marker, entry type, places, and finding. A unit test in `discover.rs`, like Spec 001's `det_02_marker_table_matches_docs`, parses these tables from `include_str!("../docs/project.md")` and compares them with `MARKERS`, both ways.

### D-08 · Testing

- Unit tests in `src/discover.rs`: each pattern, including the configuration extensions and the rejected backups; each place and entry type; case-insensitive documents; no entry matching two markers; `parse_head` for every content in AC-002 and every branch-name rule; grouping and order; the docs-table test.
- Unit tests in `src/files.rs`: the enter rule; hidden directories listed only at their exact paths and never below (an unreadable `.git/hooks` produces no gap); their own limit, the walk's unchanged budget, and the walk going on after a discovery gap; `read_head` with a regular file, a FIFO, a directory, a symbolic link, a second hard link, 1,024 and 1,025 bytes, and an unreadable file; symbolic links at every listed path; directly excluded directory markers.
- Unit tests in `src/detect.rs`: a discovery gap leaves the layout decided, and Spec 001's table is unchanged otherwise, including `monorepo` with an entry-limit gap after the declaration and two project directories.
- Unit tests in `src/report.rs` and `src/text.rs`: the text rows, the evidence shortening, `nothing found`, the `Not found:` row and its incomplete note, the JSON shape, and the bidirectional characters.
- Black-box tests in `tests/project.rs` for AC-001 to AC-013. Every existing test that compares a whole text report gains the `Repository: nothing found` line, or its findings. Each special file that could block a read is used under a timeout, as in Spec 001.
- The property test of Spec 001 (`det_06`) creates discovery markers too, at their places and elsewhere.
- AC-014's audit, AC-015's dogfooding, and AC-016's evaluations are recorded in `review.md`: mutation testing restricted to this spec's lines, coverage, and up to two Codex rounds on the code.

## 3. Risks

| Risk | Mitigation |
|---|---|
| A finding is read as a judgment, such as "no tests" for a Rust project, whose test runner needs no configuration | The category is "test configuration", and `docs/project.md` says what each category can and cannot prove. Judgments are goal 006's. |
| Marker tables grow stale as tools change | The tables are data, documented, and tested against the code; a new marker is a one-line change. |
| Lowercase document names on Linux and the byte rule elsewhere | 003-DIS-04 limits the exception to documents, where code hosts ignore case too. |
| Reading `.git/HEAD` of a hostile repository | Regular file with one link only, checked on the open handle, at most 1 KiB, and shown only when it is a valid branch name (D-03); anything else is `unknown`, never echoed. |
| A large or hostile `.git` changes detection | Listed hidden directories have their own limit and never touch the walk's budget, so Specs 001 and 002 see the same results. |
| Existing reports change for every project | The JSON version stays 0 (schema 0 is unreleased); the text report has no stability promise before v1.0. |
