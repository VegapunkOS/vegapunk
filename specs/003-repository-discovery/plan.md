# Spec 003 — Technical Plan

This plan describes how to meet [spec.md](spec.md). The plans of Specs 001 and 002 still apply unless a section below changes them.

## 1. Modules

One new module, no new dependency:

| File | Change | Requirements |
|---|---|---|
| `src/discover.rs` (new) | The discovery marker table, matching a listed entry against it, parsing `.git/HEAD`, and turning a listing into findings. No I/O, like `detect.rs`. | 003-DIS-01 to 003-DIS-04, 003-DIS-06, 003-VCS-01, 003-VCS-02 |
| `src/detect.rs` | `Listing` carries the discovery entries and the head's bytes; the layout rule ignores gaps in listed hidden directories | 003-DET-01 |
| `src/files.rs` | The walk lists the listed hidden directories, collects discovery entries, and reads `.git/HEAD` | 003-DIS-05, 003-VCS-02, 003-FS-01 |
| `src/report.rs` | The repository section of both reports | 003-REP-01 to 003-REP-03 |
| `src/project.rs` | `init` and `project` pass the findings to the report | 003-DIS-01 |

## 2. Technical decisions

### D-01 · The marker table

```rust
pub enum Category { VersionControl, Ci, TestConfiguration, CodeQuality, AgentInstructions, Documents }
enum Entry { File, Directory }
enum Place { Anywhere, In(&'static [&'static str]) }   // directory paths, "." for the root
enum Pattern { Name(&'static str), Prefix(&'static str), Extension(&'static str) }
struct Marker { pattern: Pattern, entry: Entry, place: Place, category: Category, name: &'static str }
const MARKERS: &[Marker] = &[ ... ];
```

- `Prefix("README.")` matches a name that starts with the prefix and has at least one more byte, written `README.*` in the documentation. `Extension("yml")` keeps Spec 001's meaning: a non-empty stem, a dot, then the extension.
- `Place::Anywhere` means any directory the walk enters that has no hidden component. `Place::In` lists exact directory paths.
- In the documents category, the name and the pattern are compared after ASCII lowercasing both (003-DIS-04). Everywhere else, bytes are compared as they are.
- `pub fn marker(directory: &RelPath, name: &[u8], entry: Entry) -> Option<&'static Marker>` finds the one marker for an entry. A unit test checks that no entry can match two markers, so the table's order never matters.

The tables, with the evidence each gives:

- **Version control.** At `.`: `.git` directory or regular file (Git), `.hg`, `.svn`, `.jj` directories (Mercurial, Subversion, Jujutsu).
- **CI.** `*.yml` and `*.yaml` files in `.github/workflows` (GitHub Actions); at `.`: `.gitlab-ci.yml` (GitLab CI), `azure-pipelines.yml` (Azure Pipelines), `bitbucket-pipelines.yml` (Bitbucket Pipelines), `Jenkinsfile` (Jenkins), `.travis.yml` (Travis CI); `config.yml` in `.circleci` (CircleCI); `pipeline.yml` and `pipeline.yaml` in `.buildkite` (Buildkite).
- **Test configuration,** anywhere: `jest.config.*` (Jest), `vitest.config.*` (Vitest), `playwright.config.*` (Playwright), `cypress.config.*` and `cypress.json` (Cypress), `karma.conf.*` (Karma), `.mocharc.*` (Mocha), `pytest.ini` and `conftest.py` (pytest), `tox.ini` (tox), `noxfile.py` (Nox), `phpunit.xml` and `phpunit.xml.dist` (PHPUnit), `.rspec` (RSpec).
- **Code quality,** anywhere: `.editorconfig` (EditorConfig); `.prettierrc`, `.prettierrc.*`, `prettier.config.*` (Prettier); `eslint.config.*`, `.eslintrc`, `.eslintrc.*` (ESLint); `biome.json`, `biome.jsonc` (Biome); `.stylelintrc`, `.stylelintrc.*`, `stylelint.config.*` (Stylelint); `rustfmt.toml`, `.rustfmt.toml` (rustfmt); `clippy.toml`, `.clippy.toml` (Clippy); `deny.toml` (cargo-deny); `ruff.toml`, `.ruff.toml` (Ruff); `.flake8` (Flake8); `mypy.ini`, `.mypy.ini` (mypy); `.golangci.yml`, `.golangci.yaml`, `.golangci.toml`, `.golangci.json` (golangci-lint); `.rubocop.yml` (RuboCop); `.pre-commit-config.yaml` (pre-commit); `lefthook.yml`, `lefthook.yaml` (Lefthook); `commitlint.config.*`, `.commitlintrc`, `.commitlintrc.*` (commitlint). At `.`: a `.husky` directory (Husky).
- **Agent instructions.** Anywhere: `AGENTS.md` (AGENTS.md), `CLAUDE.md` (Claude Code), `GEMINI.md` (Gemini CLI). At `.`: `.cursorrules` (Cursor), `.windsurfrules` (Windsurf). In `.cursor`: a `rules` directory (Cursor). In `.github`: `copilot-instructions.md` (GitHub Copilot).
- **Documents,** case-insensitive. At `.`: `README`, `README.*` (README); `LICENSE`, `LICENSE.*`, `LICENSE-*`, `LICENCE`, `LICENCE.*`, `COPYING`, `COPYING.*` (License); `CHANGELOG`, `CHANGELOG.*` (Changelog). At `.`, `.github`, and `docs`: `CONTRIBUTING`, `CONTRIBUTING.*` (Contributing guide); `SECURITY`, `SECURITY.*` (Security policy); `CODE_OF_CONDUCT`, `CODE_OF_CONDUCT.*` (Code of conduct); `CODEOWNERS` (Code owners). Directories: `adr` at `.`, in `docs`, and in `doc`; `decisions` in `docs` and in `docs/architecture` (Architecture decisions).

`LICENSE-*` needs `Prefix("license-")`, compared lowercased. The `docs` and `doc` places are walked directories, so exclusions and skipped names apply to them as to any other.

### D-02 · The walk

`files::walk` keeps its order and its budget. Two rules change:

1. **Which directories are entered.** `fn enter(path: &RelPath, name: &[u8]) -> bool` is true for the six listed hidden directories; otherwise false for any path with a hidden component; otherwise true unless the name is skipped. The excluded check stays as it is, so an excluded listed hidden directory is not entered.
2. **What is collected.** For each entry of a listed directory, the walk asks `discover::marker` and pushes `(path, Entry)` into `listing.discovered` when it matches. Spec 001's `is_marker` is asked only in directories without a hidden component, so `.github/workflows/Cargo.toml` is never a project marker. Directory entries are checked before deciding whether to enter them, so `docs/adr` is evidence even though the walk also enters it.

When the walk lists `.git` and finds `HEAD` as a regular file, it reads it with `read_limited` (1 MiB) and stores `listing.head = Head::Read(bytes)`, or `Head::Unusable` when reading fails or the file is too large. A `HEAD` of another type leaves `Head::NotRead`. None of these is a gap (003-VCS-02).

`Listing` gains:

```rust
pub discovered: Vec<(RelPath, Entry)>,   // any order
pub head: HeadFile,                      // NotRead, Unusable, or Read(Vec<u8>)
```

### D-03 · The head

`discover::parse_head(bytes: &[u8]) -> GitHead`, with `GitHead::{Branch(Vec<u8>), Detached, Unknown, Linked}`:

1. Strip one final `\n`, if present.
2. `ref: refs/heads/` followed by at least one byte: `Branch` with those bytes. No other validation: the name is shown escaped.
3. Exactly 40 or 64 bytes, each an ASCII hexadecimal digit (either case): `Detached`.
4. Anything else: `Unknown`.

A `.git` regular file gives `Linked` without reading anything. `Head::Unusable` and `Head::NotRead` under a `.git` directory give `Unknown`.

### D-04 · Findings

`discover::findings(listing: &Listing) -> Repository`:

```rust
pub struct Finding { pub category: Category, pub name: &'static str, pub evidence: Vec<RelPath>, pub head: Option<GitHead> }
pub struct Repository { pub findings: Vec<Finding> }   // sorted by category, then name bytes
```

Entries are grouped by `(category, name)` in a `BTreeMap`; evidence is a `BTreeSet<RelPath>`, so order follows `RelPath`'s (001-DET-06). Only Git has a head. Every lookup goes through `discover::marker` again, so a listing built by hand in tests behaves as one built by the walk.

### D-05 · Gaps and the layout

`analyze` decides completeness for the layout from the gaps that can hide a project marker or a declaration: every gap except an `Unreadable` gap whose path has a hidden component. Only listed hidden directories can produce such a gap, because no other hidden directory is entered. `Detection::complete()` still means "no gap at all", so reports say `incomplete`. The JSON report is unchanged: `complete` is false and the gap is listed.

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
- Labels: `Version control`, `CI`, `Test configuration`, `Code quality`, `Agent instructions`, `Documents`. In the `Not found:` row they are lowercased, except `CI`, and joined by `, `.
- Evidence: up to three paths joined by `, `; with more, the first three and ` (+N more)`.
- No finding at all: the section is `Repository: nothing found`, after one blank line, like the other sections.

JSON: `JsonRepository` with the six arrays in order, between `components` and `detection`. A finding is `{ "name", "evidence" }`, plus `head` for version control: `{ "state", "branch" }` for Git and `null` for the others. Field order is key order.

### D-07 · Documentation and its test

`docs/project.md` gains a section "Repository discovery" with one table per category: marker, entry type, places, and finding. A unit test in `discover.rs`, like Spec 001's `det_02_marker_table_matches_docs`, parses these tables from `include_str!("../docs/project.md")` and compares them with `MARKERS`, both ways.

### D-08 · Testing

- Unit tests in `src/discover.rs`: each pattern, place, and entry type; case-insensitive documents; no entry matching two markers; `parse_head` for every case in AC-002; grouping and order; the docs-table test.
- Unit tests in `src/files.rs`: the enter rule; hidden directories listed only at their exact paths and never below; `HEAD` read, unusable, and of another type; symbolic links at every listed path; paired budget fixtures that include `.git` and `.github/workflows`; an unreadable `.github/workflows`.
- Unit tests in `src/detect.rs`: a gap in a listed hidden directory leaves the layout decided; an entry-limit gap there does not.
- Unit tests in `src/report.rs`: the text rows, the evidence shortening, `nothing found`, the `Not found:` row, and the JSON shape.
- Black-box tests in `tests/project.rs` for every acceptance criterion. Every existing test that compares a whole text report gains the `Repository: nothing found` line, or its findings.
- The property test of Spec 001 (`det_06`) creates discovery markers too, at their places and elsewhere.
- Evaluations as before: mutation testing restricted to this spec's lines, coverage, and up to two Codex rounds on the code.

## 3. Risks

| Risk | Mitigation |
|---|---|
| A finding is read as a judgment, such as "no tests" for a Rust project, whose test runner needs no configuration | The category is "test configuration", and `docs/project.md` says what each category can and cannot prove. Judgments are goal 006's. |
| Marker tables grow stale as tools change | The tables are data, documented, and tested against the code; a new marker is a one-line change. |
| Lowercase document names on Linux and the byte rule elsewhere | 003-DIS-04 limits the exception to documents, where code hosts ignore case too. |
| Reading `.git/HEAD` of a hostile repository | Regular file only, checked on the open handle, at most 1 MiB, never interpreted beyond D-03, shown escaped. |
| Existing reports change for every project | The JSON version stays 0 (schema 0 is unreleased); the text report has no stability promise before v1.0. |
