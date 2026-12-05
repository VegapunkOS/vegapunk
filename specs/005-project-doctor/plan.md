# Spec 005 — Technical Plan

This plan describes how to meet [spec.md](spec.md). The plans of Specs 001 to 004 still apply unless a section below changes them.

## 1. Modules

One new module, no new dependency:

| File | Change | Requirements |
|---|---|---|
| `src/doctor.rs` (new) | The checks: from the manifest's state, detection, discovery's findings, the met exclusions, and the temporary file's presence, to a list of checks. No I/O, like `detect.rs`. | 005-CHK-01 to 005-CHK-05 |
| `src/files.rs` | The walk records the excluded directories it meets; `temporary_exists` checks the temporary file's path without opening it | 005-DET-01, 005-CHK-02 |
| `src/detect.rs` | `Listing` gains `excluded` | 005-DET-01 |
| `src/report.rs` | The doctor's text and JSON reports | 005-RPT-01 to 005-RPT-03 |
| `src/project.rs` | `doctor`: reads what it can, runs the walk, the checks, and the report, and says whether any check is a problem | 005-DR-01, 005-DR-02 |
| `src/cli.rs`, `src/error.rs` | The `doctor` command; `Status::Negative`, exit code 1; `execute` returns the status of a successful command | 005-DR-03 |

## 2. Technical decisions

### D-01 · The checks as data

```rust
pub enum Status { Ok, Warning, Problem, Unknown }
pub struct Check { pub id: &'static str, pub title: &'static str, pub status: Status, pub message: String, pub advice: Vec<String> }
pub enum ManifestState { Valid { manifest: Manifest, canonical: bool }, Invalid { message: String, advice: Vec<String> } }
pub struct Input<'a> {
    pub manifest: &'a ManifestState,
    pub temporary: Result<bool, String>,   // Err: why it could not be checked
    pub detection: &'a Detection,
    pub findings: &'a [Finding],
    pub met_exclusions: &'a [RelPath],
}
pub fn checks(input: &Input) -> Vec<Check>;   // always 12, in the order of 005-CHK
```

Messages hold raw text; the report escapes them (D-04). `checks` is a pure function, so every status of every check is unit-tested without a filesystem.

### D-02 · Messages and advice

| Check | `ok` | `warning` or `problem` | `unknown` |
|---|---|---|---|
| `manifest` | `valid, schema 0` | the first line of the error `vegapunk project` prints, without `error: `; the advice is its other lines | — |
| `manifest_form` | `in the form vegapunk writes` | `differs from the form vegapunk writes, so vegapunk config will refuse to change it`; advice: `Change it by hand, or remove what vegapunk does not write, such as comments, so that vegapunk config can change it.` | `the manifest is not valid` |
| `temporary` | `nothing at .vegapunk/project.toml.tmp` | `.vegapunk/project.toml.tmp exists`; advice: `If no vegapunk command is running, an earlier vegapunk config was interrupted: remove it.` | `could not check .vegapunk/project.toml.tmp: <cause>` |
| `layout` | `<layout>, recorded in .vegapunk/project.toml`, `<layout>, detected from <evidence>`, or `no projects found yet, nothing to decide` | `undecided: <reason>`, with the advice of the project report (the `config` commands), or the `init --layout` commands without a valid manifest | — |
| `layout_agreement` | `agrees with detection`, `no layout is recorded`, or `detection does not settle it` | `<recorded> is recorded, but detection finds <detected> from <evidence>`; advice: `If the recorded layout is wrong, run: vegapunk config set layout <detected>` | `the manifest is not valid` |
| `detection` | `complete` | `incomplete`; advice: each gap as the project report words it, then `A gap can hide projects and findings. Make the directory readable, or exclude it if it is not part of the project: vegapunk config add exclude <directory>` | — |
| `exclusions` | `none`, or `<n> excluded, all apply` | `no effect: <quoted paths>`; advice: `Detection never meets them: they do not exist, are not directories, or are inside a directory it skips or excludes. Remove one with: vegapunk config remove exclude <directory>` | `the manifest is not valid`, or `detection is incomplete, so a gap may hide an excluded directory` |
| `version_control` | the findings, as in the project report | `none found`; advice: `Put the project under version control, such as Git.` Or `Git, head unknown`; advice: `.git/HEAD does not name a branch or a commit Vegapunk recognizes.` | `none found, but detection is incomplete` |
| `readme`, `license`, `ci`, `agent_instructions` | each finding as `<name> (<evidence>)`, evidence shortened as in the project report | `none found`; advice: a README that says what the project is and how to use it; a license file, such as `LICENSE`; CI that runs the project's checks on every change, such as `.github/workflows/ci.yml`; an `AGENTS.md` that tells coding agents how to build, test, and change the project, and the Vegapunk Agent Skill, `skills/vegapunk/SKILL.md` in the Vegapunk repository | `none found, but detection is incomplete` |

### D-03 · Reading what can be read

`project::doctor(root, json, stdout) -> Result<bool, Error>`:

1. `files::read_manifest` and `manifest::parse`. Any error becomes `ManifestState::Invalid` with the error's text split as in D-02; nothing is returned early.
2. `files::temporary_exists(root)`: `symlink_metadata` of `.vegapunk/project.toml.tmp`; not found is `false`, found is `true`, any other error is the reason it could not be checked. Nothing is opened, so a FIFO there cannot block.
3. `files::walk` with the manifest's exclusions, or none; its errors fail the command as for `vegapunk project`.
4. `doctor::checks`, then the report, written with `report::write`. Returns whether any check is a problem.

`cli::execute` returns `Result<Status, Error>`; `doctor` maps `true` to `Status::Negative` (exit code 1, ADR-003), and every other command returns `Status::Success`.

### D-04 · Reports

Text, with the status column 10 characters wide and the title column 21:

```
Project:   acme

Checks:
  ok        Manifest              valid, schema 0
  problem   Layout                undecided: projects were found in more than one directory
                                  To decide, run one of:
                                    vegapunk config set layout monorepo
  ...

Result: 1 problem, 2 warnings, 1 unknown
```

Counts omit kinds that are zero; with none of the three, `Result: no problems`. Messages and advice are escaped with `text::escape` (paths already shown by `show`, names with `escape`). JSON follows 005-RPT-02, with DEL, C1, and bidirectional characters written as `\uXXXX` through the project reports' `escape_raw_characters`.

### D-05 · Met exclusions

In `files::walk`, a directory entry whose path is excluded is pushed to `listing.excluded` when `enter` would have entered it or it matches a directory marker of discovery, instead of being ignored. The exclusions the doctor reports as having no effect are those in the manifest and not in `listing.excluded`.

### D-06 · Testing

- Unit tests in `src/doctor.rs`: every status of every check, from hand-built inputs, including the advice for a missing manifest and the unknowns of an incomplete detection.
- Unit tests in `src/files.rs`: met exclusions for each case of AC-008; `temporary_exists` for a file, a directory, a link, a FIFO (under a timeout), and nothing.
- Unit tests in `src/report.rs`: the text layout, the result line, the JSON keys and their order, and escaping.
- Black-box tests in a new `tests/doctor.rs` for AC-001 to AC-011, with a timeout on every child.
- AC-012's audit, AC-013's dogfooding, and AC-014's evaluations are recorded in `review.md`: mutation testing restricted to this spec's lines, coverage, and up to two Codex rounds on the code.

## 3. Risks

| Risk | Mitigation |
|---|---|
| Warnings read as requirements every project must meet | The checks are limited to what every managed project needs; the rest waits for capability profiles; the advice says what would satisfy each check, not that the project is wrong |
| A doctor that fails on what it should diagnose | Manifest errors become a problem check; only an unreadable project directory and a failed output fail the command |
| Exit code 1 breaks scripts that expect 0 or 3 | Code 1 is reserved by ADR-003 for exactly this, and only `doctor` emits it |
| Name-based facts are wrong, such as an empty `ci.yml` | The doctor judges presence, as discovery observes it, and says so in `docs/cli.md` |
