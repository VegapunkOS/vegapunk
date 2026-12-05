# Spec 005 — Review

This file records the reviews of Spec 005 and, at close-out, the evidence for each acceptance criterion.

## 1. Review of the spec and plan before implementation

**Reviewer:** OpenAI Codex (`codex exec`, read-only sandbox), on a clone at commit `0a9b90e`, asked for ambiguities, contradictions with Specs 001 to 004 and ADR-003 and ADR-006, the quality of the judgments and of the exit code in CI, safety, determinism and testability, and scope against goals 007 and 008. **Verdict:** REVISE, with 1 blocker, 7 major, and 6 minor findings. The reviewer found sound that the recorded layout stays authoritative, that discovery gaps keep out of the layout rule, that the reads stay bounded, and that the checks are computed without I/O.

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Blocker | The probe of `.vegapunk/project.toml.tmp` would follow a `.vegapunk` that is a symbolic link, even after `read_manifest` refused it, and look outside the project. | Fixed: `files::temporary` looks at the path only inside a `.vegapunk` that is a directory, never through a link; otherwise `temporary` is unknown (005-DR-01, 005-CHK-02, AC-004; `chk_02_temporary_never_follows_vegapunk`, red first). |
| 2 | Major | A closed output pipe must give exit 0 (ADR-003), but a doctor run with a problem would exit 1 after its output was cut off. | Fixed: the report's write says whether the reader closed standard output, and that outcome wins over the checks (005-DR-03, AC-012, plan D-03). |
| 3 | Major | Turning every manifest error into a problem would give exit 1 for operational failures, such as running out of descriptors, which ADR-003 assigns to exit 3. | Fixed: only a missing, interrupted, or broken manifest becomes a check; a failed read stays a runtime error (005-DR-02, AC-011, plan D-03). |
| 4 | Major | "Effective when the walk met it" would count `.vscode` and a root `node_modules` as effective, against 002-DET-02, and miss a directory marker such as `.jj`. | Fixed while writing PD-001's test, before this review's verdict was read: an exclusion is recorded only where the walk would have entered the directory or taken it as evidence (005-DET-01, AC-008, `s005_det_01_met_exclusions` with `.jj` and a root `node_modules`). |
| 5 | Major | The temporary file's advice said "remove it" from presence alone, against 002-CMD-05, and the plan's unknown state was missing from the spec. | Fixed: the advice says what the entry blocks and to remove it only if an earlier Vegapunk command was interrupted and none is running; `unknown` is specified (005-CHK-02). |
| 6 | Major | The layout advice offered `vegapunk init --layout` for every invalid manifest, which `init` refuses when `.vegapunk` exists, and `vegapunk config` for a non-canonical one, which `config` refuses. | Fixed: typed manifest states (missing, interrupted, broken) select the advice, and a non-canonical manifest gets the edit by hand (005-CHK-01, 005-CHK-03, AC-003). |
| 7 | Major | "Problem stops Vegapunk from working" did not say what exit 0 certifies; a stale temporary file, which blocks `config`, was only a warning. | Fixed: exit 0 certifies a valid manifest, a decided layout, and nothing left by an interrupted command; only those three checks can be problems, and the temporary file is one of them (section 2, definitions, 005-CHK-02). |
| 8 | Minor | The blanket "unknown when incomplete" rule suppressed judgments a gap cannot affect, such as a root license. | Fixed: 005-CHK-06 says where each check looks and which gaps can hide it; AC-007 names its gap and the expected statuses. |
| 9 | Minor | Git with an unknown head beside Jujutsu was unspecified, and the head advice implied malformed content when it may be missing or unreadable. | Fixed: a warning that still lists every finding, with advice saying the head could not be verified (005-CHK-05, AC-009). |
| 10 | Major | Calling CI, a license, and local version control things "every project needs" turns discovery's limits into judgments, and "on every change" is a policy the marker cannot verify. | Fixed: the repository checks are observations whose messages say where discovery looked and whose advice says when absence is expected; whether a project needs them waits for goal 007; the CI advice no longer states a policy (section 2, 005-CHK-05). |
| 11 | Minor | `project` was ambiguous in JSON, and raw versus escaped text was unclear. | Fixed: `project` is `{ "name": … }`, with an example; messages hold original text, escaped at the report boundary, and AC-010 checks the decoded values (005-RPT-02, 005-RPT-03). |
| 12 | Minor | Shortened evidence in the message would hide paths from JSON consumers. | Fixed: each check has an `evidence` array with every path; only the text message shortens (005-RPT-01, 005-RPT-02, AC-010). |
| 13 | Minor | Permission-based scenarios cannot deny access to a privileged runner. | Fixed: tests check first that permissions apply and skip the case under root, as in earlier specs (section 6). |
| 14 | Minor | PD-004 changes the README's help transcript and the exit-code tests, which were listed in PD-006. | Fixed in the tasks: PD-004 updates them. |

The revised spec and plan were not reviewed again before implementation; the code-review rounds cover them.

## 2. Documentation audit (PD-006, AC-013, AC-014)

The author compared `docs/cli.md`, `docs/project.md`, `docs/security.md`, `docs/architecture.md`, the roadmap, the README, and the Agent Skill with the code and the tests at the documentation commit.

- **Checked by tests.** The list of checks in `docs/cli.md`, identifiers and titles in order (`s005_doc_01_cli_doc_lists_every_check`); `doctor --help` in `docs/cli.md` (`s001_doc_02_readme_and_cli_doc_show_the_real_help`, now covering `doctor`); the README's help and the doctor's transcript on the README's example tree (`s001_doc_02`, `s005_doc_01_readme_shows_the_doctor`); exit code 1 documented as emitted (`doc_08_cli_doc_lists_the_exit_codes_the_code_defines`, now covering `Status::Negative`); the skill's commands, `vegapunk doctor` included (`agt_01_skill_front_matter_and_commands`).
- **Checked by reading.** What exit code 0 certifies, each check's statuses and the places of the repository checks, the hiding rule for gaps, both report formats, and the failure cases, against `doctor.rs`, `project::doctor`, and `report.rs`; `docs/security.md` section 1 against `files::temporary`.
- **Found and fixed.** The sample report in `docs/cli.md` shows `Git, branch main`, which is true only on that branch; it now says so. While testing, before this audit: the title column was 21 characters, one short of `Excluded directories`, so it is now as wide as the longest title and three spaces; and the one-exclusion message read "1 excluded, all with an effect", now "1 excluded, with an effect".
- **Corrected in the spec while testing.** AC-007 now records the layout, because an incomplete detection never settles it (001-DET-04), so its doctor run would otherwise have a layout problem; AC-012's failing write uses `/dev/full` on Linux and a failing writer in a unit test, because a standard output opened read-only discards writes silently, the known limitation of `docs/cli.md`.

## 3. Dogfooding (AC-015)

`vegapunk doctor` in this repository, at the documentation commit and again after the round-1 fixes: exit 0, every check `ok`, `Result: no problems`. The sample in `docs/cli.md` is that output, with the branch shown as `main`.

## 4. Evaluations

**Mutation testing.** `cargo mutants` 27.1.0, restricted with `--in-diff` to the lines this spec changed in `src/` (`git diff 86863e2...HEAD`), with `-j 1` for want of disk space and the 100,001-file test skipped as before.

- **A first attempt** stopped at the baseline: `int_06_diagnostics_survive_few_descriptors` (Spec 004) failed inside cargo-mutants, whose children inherit open descriptors, so a process limited to four could not start. The test now skips itself when `vegapunk --version` cannot run under the same limit (commit `b8a0d1c`, on goal 005's branch, merged here).
- **Run 1** (commit `60541cf`): 137 mutants, 107 caught, 25 unviable, 5 missed. The `evidence` of the `layout`, `detection`, and `exclusions` checks was never asserted, and `files::temporary` could report "not found" for an error it cannot classify; both are now tested (`chk_04_detection_advice_by_gap_kind`, the `layout` and `exclusions` evidence assertions, `chk_02_temporary_that_cannot_be_checked`).
- **Run 2** (commit `e13282b`, restricted to the lines the round-1 fixes changed in `src/`): 64 mutants, 50 caught, 12 unviable, 2 missed. `files::entered` replaced by `true` survived, because only a test closure stood in for it in the doctor's tests; `s005_det_01_entered` now tests it directly, and was checked to fail on that mutant. The other was the hand-written `Debug` of `doctor::Input`, which nothing needs; it is gone.

No mutant of this spec's code survives.

**Coverage.** `cargo llvm-cov` 0.9.3, all tests but the 100,001-file one, at commit `6d0d7eb`: 97.80% of regions and 97.88% of lines overall; `doctor.rs` 99.92% of lines, `report.rs` 99.36%, `project.rs` 97.95%, `files.rs` 96.76%.

## 5. Code review, round 1

**Reviewer:** OpenAI Codex (`codex exec`, workspace-write sandbox on a private clone), at commit `716f5b4`, asked for correctness against every requirement and criterion, the quality of the judgments and of the advice (trying each piece of advice), safety, regressions of Specs 001 to 004, test strength, and documentation accuracy. It ran `cargo test --locked` (483 tests), `scripts/check --offline`, and probes, and found no regression in 25 comparisons of `init`, interactive `init`, `project`, and `config` against the base. **Verdict:** REVISE, with 3 major and 10 minor findings.

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Major | A gap was taken to be at a file from its name, so an unreadable directory named `Cargo.toml` or `package.json` hid nothing. | Fixed: an unreadable gap is at a file only when the walk took that path as a project marker, which only a regular file can be (`chk_06_an_unreadable_directory_named_like_a_root_file_is_a_directory`). |
| 2 | Major | A gap at a hidden directory, such as a full `.github/workflows`, made agent instructions and an exclusion below it unknown, although neither can be there. | Fixed: each check's places include the hidden directories its markers use, and a gap at a hidden directory hides only those at or below it; an exclusion is unknown only when it could ever have had an effect (`chk_06_gaps_hide_only_their_places`, `chk_04_an_exclusion_that_cannot_matter_is_never_hidden`). |
| 3 | Major | The advice of the recorded-layout and exclusions checks named `config` commands that a manifest not in the form Vegapunk writes refuses. | Fixed: such a manifest gets the edit by hand (`chk_03_advice_follows_the_manifest`). |
| 4 | Minor | The layout advice named `config` while a temporary file blocked it, and the example commands broke on a path starting with `-`. | Fixed: a present temporary file comes first; the advice says `config` prints the edit by hand if it refuses for another reason, such as hard links; `config` commands put the path after `--`, and `init` takes `--exclude=<directory>`. |
| 5 | Minor | The missing-manifest advice, plain `vegapunk init`, fails when the directory's name is not valid or the layout is undecided. | Fixed: the advice adds `--name=<name>` and the layout when needed (`chk_01_missing_manifest_advice`). |
| 6 | Minor | The detection advice was the same for files and directories, and the CI advice suggested a place an exclusion hides. | Fixed: the advice depends on whether a gap is at a directory or at a file, and an absence names the excluded directories among the places looked at (`chk_04_detection_advice_by_gap_kind`, `chk_05_advice_names_excluded_places`). |
| 7 | Minor | The agent-instructions warning did not say where discovery looked, and the README and agent-instructions advice did not say when absence is expected. | Fixed, and AC-009's test asserts the new message. |
| 8 | Minor | The three-path limit applied per finding, not per check, and not to layouts and exclusions. | Fixed: a message names what was found and shows at most three paths in all; the JSON message is the same, and `evidence` lists every path. |
| 9 | Minor | Evidence omitted the temporary file and the manifest, and the detection check's evidence was in gap order. | Fixed (`chk_02_evidence`, `chk_04_detection_advice_by_gap_kind`). |
| 10 | Minor | A broken manifest's message reaches JSON already escaped, as `vegapunk project` prints it. | Accepted and documented in 005-RPT-03 and `docs/cli.md`: that message is the existing diagnostic, whose quoting and escaping bound what a hostile manifest can put in it; carrying the raw parts through would change `vegapunk project`'s errors for little gain. |
| 11 | Minor | AC-001's snapshot compared names only, and the walk's test compared the walk with itself. | Fixed: the snapshot compares entry types and file bytes, and the walk's test states the markers and findings it expects. |
| 12 | Minor | `docs/security.md` promised exit 3 for an oversized manifest for every command, and the certification of exit 0 did not mention a closed output. | Fixed in both documents. |
| 13 | Minor | The close-out evidence was missing at the reviewed commit. | Recorded in sections 3 and 4; CI follows the push. |

Each fix has a test. In this round the doctor's implementation was rewritten first and most of its tests updated or added after it, so these are not test-first fixes; mutation run 2 checks that the tests bite. `scripts/check --offline` passes after the fixes.

## 6. Code review, round 2

**Reviewer:** OpenAI Codex, same setup, at commit `030db11`, asked to verify each round-1 fix and its test, look for defects the fixes introduce, and check the documents again. It ran `cargo test --locked` (492 tests) and `scripts/check --offline`, confirmed by targeted reversals that the tests of round-1 findings 1 to 5, 9, and 11 bite, found finding 10's acceptance sound and accurately documented, and found no regression in fourteen comparisons with Spec 004. **Verdict:** REVISE, with 2 major, 7 minor, and 1 nit.

| # | Severity | Finding | Disposition |
|---|---|---|---|
| 1 | Major | An exclusion was unknown when its last component could matter, even below a skipped or excluded ancestor, or when it named a file the walk saw; and a known ineffective exclusion disappeared from the message when another was unknown. | Fixed: `could_have_effect` requires every ancestor to be entered and not excluded, and rejects a file the walk saw; the message keeps both lists (`chk_06_exclusions_that_could_never_matter`, through the binary). |
| 2 | Minor | A gap made a check unknown even when an exclusion already blocked the only place below it. | Fixed: a place inside an excluded directory is never hidden (`chk_06_an_excluded_place_is_not_hidden`). |
| 3 | Major | Evidence missed paths that support a judgment: the manifest for a recorded layout and for a disagreement, the effective exclusions, and the gaps behind an `unknown`. | Fixed (`chk_04_effective_exclusions_are_evidence`, `chk_06_an_excluded_place_is_not_hidden`, the `layout_agreement` and `exclusions` assertions). |
| 4 | Minor | The temporary-file prerequisite applied only to the undecided layout, and its advice promised a manual edit for any refusal. | Fixed: every `config` advice starts with removing a present temporary file, under the same conditions as the temporary check, and the unconditional promise is gone (`chk_03_temporary_file_comes_first_in_every_config_advice`). |
| 5 | Minor | The CI advice still suggested an excluded path, and the exclusion notice missed ordinary places and directory markers such as `.jj`. | Fixed: the notice names every exclusion that hides a place or a directory marker of the check, and says to put the file where detection looks or to stop excluding the directory (`chk_05_exclusion_notices_follow_the_rules`). |
| 6 | Minor | Some round-1 fixes had no test that fails without them: the production `can_have_effect`, the README's expected-absence advice, the three-path budget across findings and in a layout, and an oversized manifest. | Fixed: `chk_06_exclusions_that_could_never_matter`, `chk_05_advice_says_when_absence_is_expected`, `rpt_01_three_paths_in_all`, `dr_02_oversized_manifest`. The prose of round-1 finding 12 is checked by reading. |
| 7 | Minor | Classifying each unreadable gap scanned every project marker, quadratic in the walk's budget. | Fixed: only a gap in the project directory can be at a root file, so only those look at the markers. |
| 8 | Minor | The certification of exit 0 did not separate a closed reader from a discarded output. | Fixed in the spec and `docs/cli.md`: a closed reader gives 0; a discarded output, the known limitation, gives the checks' code. |
| 9 | Minor | `docs/project.md` implied that only listed hidden directories can be effective exclusions, and the plan was stale. | Fixed: `.jj`-style directory markers are named, and the plan describes the raw-text exception and the exclusion rule. |
| 10 | Nit | The coverage commit added five `.profraw` files at the repository root. | Fixed: they are removed, `*.profraw` is ignored, and the tests that start `/bin/sh` with an empty environment now run in a temporary directory and keep `LLVM_PROFILE_FILE`, which is how the profiles landed there. |

The fixes after round 2 have tests written with them, mostly after the code; they have not been reviewed again by the reviewer. A full disk interrupted the gates once while they were written; the space was recovered by removing build directories that the review runs left in the temporary directory.

## 7. Acceptance criteria

"Pass" means the named tests passed in `scripts/check --offline` on macOS arm64 at the close-out commit, and in CI on Linux x86_64 and macOS arm64 for [#6](https://github.com/VegapunkOS/vegapunk/pull/6) (run 47546907908 at `e13282b`, and run 47549304491 at `18d31e4`, after the round-2 fixes).

| AC | Evidence | Result |
|---|---|---|
| AC-001 | `dr_01_healthy_project` (text, JSON, and a snapshot of types and bytes), `dr_01_doctor_changes_nothing` | Pass |
| AC-002 | `dr_02_manifest_problems` (five states), `dr_02_manifest_errors_become_a_check`, `dr_02_vegapunk_as_a_file`, `dr_02_oversized_manifest` | Pass |
| AC-003 | `chk_02_non_canonical_manifest`, `chk_03_advice_with_a_non_canonical_manifest` | Pass |
| AC-004 | `chk_02_temporary_file` (with a FIFO, under a timeout), `chk_02_temporary`, `chk_02_temporary_never_follows_vegapunk`, `chk_02_temporary_that_cannot_be_checked` | Pass |
| AC-005 | `chk_03_undecided_layout`, `chk_03_layout` | Pass |
| AC-006 | `chk_03_recorded_layout_disagrees`, `chk_03_layout_agreement` | Pass |
| AC-007 | `chk_04_incomplete_detection`, `chk_06_gaps_hide_only_their_places`, `chk_06_an_excluded_place_is_not_hidden` | Pass |
| AC-008 | `chk_04_exclusions_without_effect`, `s005_det_01_met_exclusions`, `chk_06_exclusions_that_could_never_matter` | Pass |
| AC-009 | `chk_05_missing_basics`, `chk_05_several_version_controls` | Pass |
| AC-010 | `rpt_03_hostile_names`, `rpt_03_doctor_escapes`, `rpt_01_three_paths_in_all` | Pass |
| AC-011 | `dr_03_usage_and_runtime_errors`, `dr_02_read_failures_stay_runtime_errors` | Pass |
| AC-012 | `dr_03_closed_output` (`/dev/full` on Linux, in CI), `dr_03_closed_output_exits_with_0`, `dr_03_write_says_whether_the_reader_closed` | Pass (the Linux part in CI) |
| AC-013 | `s005_doc_01_cli_doc_lists_every_check` | Pass |
| AC-014 | Section 2 | Pass |
| AC-015 | Section 3 | Pass |
| AC-016 | Sections 4 to 6; CI runs 47546907908 and 47549304491 | Pass |
