# Spec 005 — Technical Plan

This plan describes how to meet [spec.md](spec.md). The plans of Specs 001 to 004 still apply unless a section below changes them.

## 1. Modules

One new module, no new dependency:

| File | Change | Requirements |
|---|---|---|
| `src/doctor.rs` (new) | The checks: from the manifest's state, detection, discovery's findings, the met exclusions, and the temporary file's presence, to a list of checks. No I/O, like `detect.rs`. | 005-CHK-01 to 005-CHK-05 |
| `src/files.rs` | The walk records the excluded directories it meets; `temporary` checks the temporary file's path without opening or following anything | 005-DET-01, 005-CHK-02 |
| `src/detect.rs` | `Listing` gains `excluded` | 005-DET-01 |
| `src/report.rs` | The doctor's text and JSON reports; `write_complete`, which says whether the reader closed standard output | 005-RPT-01 to 005-RPT-03, 005-DR-03 |
| `src/project.rs` | `doctor`: reads what it can, runs the walk, the checks, and the report, and says whether any check is a problem | 005-DR-01, 005-DR-02 |
| `src/cli.rs`, `src/error.rs` | The `doctor` command; `Status::Negative`, exit code 1; `execute` returns the status of a successful command | 005-DR-03 |

## 2. Technical decisions

### D-01 · The checks as data

```rust
pub enum Status { Ok, Warning, Problem, Unknown }
pub struct Check {
    pub id: &'static str, pub title: &'static str, pub status: Status,
    pub message: String, pub advice: Vec<String>, pub evidence: Vec<RelPath>,
}
pub enum ManifestState {
    Valid { manifest: Manifest, canonical: bool },
    Missing { message: String, advice: Vec<String> },       // no .vegapunk
    Interrupted { message: String, advice: Vec<String> },   // .vegapunk without a manifest
    Broken { message: String, advice: Vec<String> },        // invalid, or a wrong file type
}
pub enum Temporary { Absent, Present, Unchecked(String) }
pub struct Input<'a> {
    pub manifest: &'a ManifestState,
    pub temporary: &'a Temporary,
    pub detection: &'a Detection,
    pub findings: &'a [Finding],
    pub met_exclusions: &'a [RelPath],
    pub gap_lines: &'a [String],   // each gap, worded as the project report words it
}
pub fn checks(input: &Input) -> Vec<Check>;   // always 12, in the order of 005-CHK
```

Messages, advice, and evidence hold raw text, except a broken manifest's message, which is `vegapunk project`'s diagnostic, already escaped; the reports escape the rest (D-04). `checks` is a pure function, so every status of every check is unit-tested without a filesystem.

### D-02 · Messages and advice

| Check | `ok` | `warning` or `problem` | `unknown` |
|---|---|---|---|
| `manifest` | `valid, schema 0` | problem: the first line of the error `vegapunk project` prints, without `error: `. Advice: missing, `Run vegapunk init to create one.`; interrupted, the error's own advice; broken, `Fix it by hand, following docs/project.md in the Vegapunk repository, or move .vegapunk aside and run vegapunk init again.` | — |
| `manifest_form` | `in the form vegapunk writes` | warning: `differs from the form vegapunk writes, so vegapunk config will refuse to change it`; advice: `vegapunk config will print the edit to make by hand. To let it change the manifest, remove what it does not write, such as comments.` | `no valid manifest` |
| `temporary` | `nothing at .vegapunk/project.toml.tmp` | problem: `something is at .vegapunk/project.toml.tmp, so vegapunk config refuses to change the manifest`; advice: `If an earlier vegapunk command was interrupted and none is running, remove it.` | `could not check .vegapunk/project.toml.tmp: <reason>`, for example `.vegapunk is not a directory` |
| `layout` | `<layout>, recorded in .vegapunk/project.toml`, `<layout>, detected from <evidence>`, or `no projects found yet, nothing to decide` | problem: `undecided: <reason>`. Advice by state: canonical, the `vegapunk config set layout monorepo`/`single` and `vegapunk config add exclude <directory>` lines of the project report; not canonical, `Add layout = "monorepo" or layout = "single" under [project] in .vegapunk/project.toml, or exclude directories under [detection].`; missing, the `vegapunk init --layout monorepo`/`single` and `vegapunk init --exclude <directory>` lines; interrupted or broken, `Fix the manifest first (see the Manifest check); then decide the layout.` | — |
| `layout_agreement` | `agrees with detection`, `no layout is recorded`, or `detection does not settle it` | warning: `<recorded> is recorded, but detection finds <detected> from <evidence>`; advice: `If the recorded layout is wrong, run: vegapunk config set layout <detected>` | `no valid manifest` |
| `detection` | `complete` | warning: `incomplete`; advice: each gap line, then `A gap can hide projects and findings. Make the directory readable, or exclude it if it is not part of the project.` | — |
| `exclusions` | `none`, or `<n> excluded, all with an effect` | warning: `no effect: "<path>", …`; advice: `Detection never meets these where excluding them would change anything: they do not exist, are not directories, or are inside a directory it skips or excludes. Remove one with: vegapunk config remove exclude <directory>` | `no valid manifest`, or `"<path>", … may be hidden by a detection gap` |
| `version_control` | `<names>: <paths>`, Git named with its head as in the project report | warning: `none found in the project directory`; advice: `Put the project under version control, such as Git. If it is inside a larger repository, this is expected: Vegapunk does not look above the project directory.` Or, with Git's head unknown, every finding; advice: `Git's head could not be verified: .git/HEAD is missing, unreadable, or does not name a branch or a commit Vegapunk recognizes.` | `none found, but a detection gap could hide one` |
| `readme`, `license`, `ci`, `agent_instructions` | `<names>: <paths>` | warning: `none found` and where discovery looked; advice: a README that says what the project is and how to use it; a license file such as `LICENSE`, unless the license is stated elsewhere; CI configuration such as `.github/workflows/ci.yml`, unless CI is configured outside the repository; an `AGENTS.md` that tells coding agents how to build, test, and change the project, and the Vegapunk Agent Skill, `skills/vegapunk/SKILL.md` in the Vegapunk repository | `none found, but a detection gap could hide one` |

A message shows at most three paths in all, then `(+N more)`; `Check::evidence` keeps every path, sorted. Advice follows the manifest's state: a manifest not in the form Vegapunk writes gets the edit by hand instead of a `config` command; a present temporary file comes first; `config` commands put a path after `--`, and `init` takes `--exclude=<directory>`; a missing manifest's advice adds `--name=<name>` when the directory's name is not valid, and the layout when it is undecided; the detection advice depends on whether a gap is at a directory or at a file; and an absence names the excluded directories among the places looked at. The doctor tells an unreadable root file from an unreadable directory of the same name by the walk's project markers, and asks `can_have_effect`, built by `project::doctor` from the walk's enter rule and discovery's directory markers, whether a missing exclusion could ever have mattered. Hiding follows 005-CHK-06: an `EntryLimit` gap without a hidden component hides everything; any other gap at a directory hides the places at or below it; a gap at a file hides nothing for these checks.

### D-03 · Reading what can be read

`project::doctor(root, json, stdout) -> Result<Outcome, Error>`, where `Outcome` is `Healthy`, `Problems`, or `Closed`:

1. `files::read_manifest` and `manifest::parse`. `NoManifest { directory: false }` is `Missing`, `NoManifest { directory: true }` is `Interrupted`, `InvalidManifest` and `WrongFileType` are `Broken`; any other error, such as a failed read, is returned, as `vegapunk project` returns it.
2. `files::temporary(root)`: `symlink_metadata` of `.vegapunk`; not found is `Absent`; anything but a directory, a symbolic link included, is `Unchecked(".vegapunk is not a directory")`; a directory is followed by `symlink_metadata` of the temporary path: not found `Absent`, found `Present`, another error `Unchecked(<cause>)`. Nothing is opened or followed.
3. `files::walk` with the manifest's exclusions, or none; its errors fail the command.
4. `doctor::checks`, then the report, written with `report::write_complete`, which says whether the reader closed standard output early. `Closed` wins over `Problems`.

`cli::execute` returns `Result<Status, Error>`; `doctor` maps `Problems` to `Status::Negative` (exit code 1, ADR-003), and everything else to `Status::Success`.

### D-04 · Reports

Text, with the status column 10 characters wide and the title column as wide as the longest title and three spaces (23 for the twelve checks):

```
Project:   acme

Checks:
  ok        Manifest              valid, schema 0
  problem   Layout                undecided: projects were found in more than one directory, and no workspace file declares them
                                  To decide, run one of:
                                    vegapunk config set layout monorepo
  ...

Result: 1 problem, 2 warnings, 1 unknown
```

Counts omit kinds that are zero; with none of the three, `Result: no problems`. Messages and advice are escaped with `text::escape`. JSON follows 005-RPT-02; strings go through the project reports' `escape_raw_characters`. For a missing manifest:

```json
{
  "version": 0,
  "project": { "name": null },
  "checks": [
    { "id": "manifest", "title": "Manifest", "status": "problem", "message": "no Vegapunk project here: .vegapunk/project.toml was not found", "advice": ["Run vegapunk init to create one."], "evidence": [] }
  ],
  "summary": { "problems": 1, "warnings": 0, "unknown": 3 }
}
```

### D-05 · Met exclusions

In `files::walk`, a directory entry whose path is excluded is pushed to `listing.excluded` when `enter` would have entered it or it matches a directory marker of discovery, instead of being ignored. The doctor reports the manifest's exclusions that are not in `listing.excluded` as having no effect, or as unknown when they could have had one (`could_have_effect`: not a file the walk saw, below directories the walk enters and does not exclude, and a directory it would enter or take as evidence) in a directory a gap could hide. The exclusions the doctor reports as having no effect are those in the manifest and not in `listing.excluded`.

### D-06 · Testing

- Unit tests in `src/doctor.rs`: every status of every check, from hand-built inputs, including the advice for a missing manifest and the unknowns of an incomplete detection.
- Unit tests in `src/files.rs`: met exclusions for each case of AC-008; `temporary` for nothing, a file, a directory, a link, a FIFO (under a timeout), a `.vegapunk` that is a link or a file.
- Unit tests in `src/report.rs`: the text layout, the result line, the JSON keys and their order, and escaping.
- Black-box tests in a new `tests/doctor.rs` for AC-001 to AC-013, with a timeout on every child; permission cases check first that permissions apply.
- AC-012's audit, AC-013's dogfooding, and AC-014's evaluations are recorded in `review.md`: mutation testing restricted to this spec's lines, coverage, and up to two Codex rounds on the code.

## 3. Risks

| Risk | Mitigation |
|---|---|
| Warnings read as requirements every project must meet | Only the three conditions exit code 0 certifies are problems; the repository checks are observations whose advice says when an absence is expected; whether a project must have them waits for capability profiles |
| A doctor that fails on what it should diagnose | Manifest errors become a problem check; only an unreadable project directory and a failed output fail the command |
| Exit code 1 breaks scripts that expect 0 or 3 | Code 1 is reserved by ADR-003 for exactly this, and only `doctor` emits it |
| Name-based facts are wrong, such as an empty `ci.yml` | The doctor judges presence, as discovery observes it, and says so in `docs/cli.md` |
