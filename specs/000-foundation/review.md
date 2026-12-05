# Spec 000 — Close-out Review

> **Contents.** Sections 1–7: two review rounds by a separate Claude session, on the uncommitted working tree. Section 8: the implementer's follow-up to round 2. Section 9: a cross-model review of commit `5a3719e` by Codex, and the implementer's fixes. Section 10: automated evaluations of commit `5a3719e`.

## 1. Header

| Field | Value |
|---|---|
| Reviewer | A separate Claude agent session with no implementation context. Same model family as the implementer. Not a human. |
| Date | 2026-12-04 |
| Base commit | `9aadfd8e6e8f32e30bb3c892c8fb3e4e6fb22380c01d62eb7cfbc3ea2ac31ccd` ("Initial commit", SHA-256 object format) |
| Change set | **Uncommitted** working tree on `main`. No commit SHA exists for the reviewed change set yet. |
| CI | **Never run.** `gh api repos/VegapunkOS/vegapunk/actions/runs --jq .total_count` returns `0`. Everything that depends on CI is marked pending. |
| Environment | macOS arm64 (Darwin 27.2), rustup 1.29.3, rustc and cargo 1.100.1 (from `rust-toolchain.toml`), cargo-deny 0.22.3, `/bin/sh` = bash, also run under `dash` |

**Scope.** `src/`, `tests/`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml`, `clippy.toml`, `deny.toml`, `scripts/check`, `.github/workflows/ci.yml`, `README.md`, `AGENTS.md`, `CLAUDE.md`, `CONTRIBUTING.md`, `SECURITY.md`, `docs/**`, and `specs/000-foundation/**`.

**Method.** There were two rounds. Round 1 reviewed the original change set and produced the findings in section 5. Round 2 re-verified every finding against the current working tree. In both rounds the reviewer did the following:

- Ran `scripts/check`, `scripts/check --offline`, and `dash scripts/check`.
- Ran the binary with about 40 argument vectors, including:
  - empty argv and an unusual argv[0] (through `execve`),
  - invalid UTF-8, a 100 KB argument, and ESC, BEL, CR, C1 (U+009B) and U+202E characters,
  - a read-only working directory,
  - a closed, read-only, or piped standard output.
- Copied only the files Git would track (`git ls-files --cached --others --exclude-standard`, 32 files, no `target/`) into an empty directory. In that copy it ran `cargo build --locked`, `scripts/check`, and `cargo install --locked --path .`.
- Simulated the CI install step with `bash --noprofile --norc -eo pipefail`.
- Checked the pinned action SHAs and the repository settings with read-only `gh api` calls.
- Checked every relative Markdown link and anchor.
- Ran mutation tests and lint probes in a scratch copy, never in this repository:
  - **Round 1 (original tree):**

    | Mutation | Result |
    |---|---|
    | Remove `.bin_name("vegapunk")` | Survived |
    | `arg_required_else_help(false)` | Survived |
    | Successful parse returns success | Survived (the branch is unreachable) |
    | `Error::source()` returns `None` for usage errors | Survived |
    | Remove the stdout flush | Killed |
    | Remove clap's `suggestions` feature | Killed |
    | Enable clap's `color` feature | Survived |
    | Remove clap's `error-context` feature | Survived (`suggestions` already enables it) |
    | Treat a broken pipe as an error | Killed by the unit test, and by the black-box test in 40 of 40 runs |
    | Add `ureq` | `cargo deny check bans` failed |

  - **Round 2 (current tree):**

    | Mutation | Result |
    |---|---|
    | R1: remove `escape_controls` | Killed |
    | R2: let ESC through | Killed |
    | R3: escape newlines too | **Survived** (finding N1) |
    | R4: escape tabs too | **Survived** (finding N2) |
    | R5: remove `.bin_name` | Killed |
    | R6: `Error::source()` returns `None` for usage errors | Killed |
    | R7: remove the stdout flush | Killed |
    | R8: treat a broken pipe as an error | Killed |
    | R9: `arg_required_else_help(false)` | Survived. Acceptable: no arguments still give a usage error on standard error with exit code 2. |
    | R10: send help to standard error | Killed |
    | R11: runtime error exits with code 1 | Killed |

  - **Lint probes (round 2).** Each construct was added to the non-test code in `src/cli.rs`:
    - **Clippy fails on:** `unwrap()`, `unsafe {}`, `unreachable!()`, panicking indexing, `std::process::exit`, `std::net::TcpStream`, `std::net::UdpSocket`, and `std::process::Command`.
    - **Clippy passes on:** `assert!`, `ExitCode::from(9)`, `std::fs::write`, `std::process::abort`, and `std::os::unix::net::UnixStream`.

**Limitations.**

- Linux was not exercised locally. The Linux-only `/dev/full` test did not run.
- The reviewer shares the implementer's model family, so its blind spots may overlap.

## 2. Acceptance criteria

| ID | Status | Evidence (observed by the reviewer) |
|---|---|---|
| AC-001 | Pass | `vegapunk --help` and `vegapunk -h`: exit 0, 157 B on stdout starting `Vegapunk OS`, 0 B on stderr. The README help block equals the binary output (`diff` is empty). Tests `cli_01_*` pass. |
| AC-002 | Pass | `vegapunk --version` and `vegapunk -V`: `vegapunk 0.1.0-dev`, exit 0, empty stderr. Tests `cli_02_*` compare the output with `CARGO_PKG_VERSION`. |
| AC-003 | Pass | `vegapunk --frobnicate`: exit 2, 0 B on stdout, stderr `error: unexpected argument '--frobnicate' found` … `For more information, try '--help'.`. `deploy` behaves the same way. `--versoin` adds `tip: a similar argument exists: '--version'`. No arguments print help to stderr with exit 2. Tests `cli_03_*` and `cli_04_*` pass. |
| AC-004 | Pass locally, CI pending | In the clean copy, `cargo build --locked` finished. Linux is not verified until CI runs. |
| AC-005 | Pass locally, CI pending | `scripts/check` exits 0 with `All quality gates passed.`, both in the working tree and in the clean copy. `scripts/check --offline` exits 0 and runs `cargo deny --locked --offline check`. `dash scripts/check --offline` exits 0. No CI run exists. |
| AC-006 | Pass | `env -i vegapunk --version` prints `vegapunk 0.1.0-dev` with exit 0. Every black-box test runs with `env_clear()`. The CI `env -i` step is pending. |
| AC-007 | Pass | Nothing in `src/` reads configuration, files, or environment variables. clap is built without the `env` and `wrap_help` features, so it reads none either. The empty-environment tests pass. |
| AC-008 | Pass | The property test `rob_01_rob_03_cli_05_arbitrary_arguments` runs 256 cases per run, and 8 consecutive full-suite runs were green. It asserts exit 0 or 2, the matching streams, no `panicked`, no ESC, and an empty temporary directory. `rob_01_*` and `rob_03_read_only_working_directory_changes_nothing` pass. By hand: empty argv gives exit 2 and no panic. |
| AC-009 | Pass locally, CI pending | From the clean copy, `cargo install --locked --path . --root <tmp>` printed `Installed package vegapunk v0.1.0-dev`. `env -i <tmp>/bin/vegapunk --version` printed `vegapunk 0.1.0-dev`, and `--help` exited 0. The simulated CI install step exited 0. Linux is not verified until CI runs. |
| AC-010 | Pass | P1–P14 each have a Rule, a Verification, and an Applies from phase. Every automated verification runs inside `scripts/check`: P2 (the clippy gate), P3 (`env_clear` tests), P4 (`deny.toml` bans and `clippy.toml` `disallowed-types`), P5 (exact version test), P6 (the test suite), and P7 (property test and `deny.toml`). `docs/architecture.md` §1 matches the observed behavior. The requirement-ID coverage rule in P6 is checked by hand in section 3. |
| AC-011 | Pending maintainer | ADR-001, ADR-002, and ADR-003 are all `Proposed`. |
| AC-012 | Partial | This document, written by a separate session. It cannot cite a commit SHA (nothing is committed) or CI run links (no run exists). |
| AC-013 | Pass locally, CI pending | **Full disk:** `cli::tests::cli_07_failed_output_write_*` and `cli_07_failed_output_flush_*` pass with failing writers (`StorageFull`). The Linux-only black-box test `cli_07_failed_write_to_stdout_is_reported_and_exits_3` (`/dev/full`) has not run. **Closed pipe:** `vegapunk --help \| true` exits 0 with no stderr, and the `rob_02_*` tests pass. **Known limitation:** standard output that cannot be written because of EBADF exits 0 silently (finding m1). |

## 3. Requirement coverage

| Requirement | Verified by | Status |
|---|---|---|
| 000-CLI-01 | `cli_01_long_help_prints_usage_to_stdout_and_exits_0`, `cli_01_short_help_…`, `cli_01_help_describes_the_product`, `cli_01_help_ignores_arguments_after_it`, `cli_01_usage_names_vegapunk_whatever_the_program_name`, `cli::tests::cli_01_help_goes_to_stdout` | Pass |
| 000-CLI-02 | `cli_02_long_version_prints_name_and_cargo_version`, `cli_02_short_version_…` | Pass |
| 000-CLI-03 | `cli_03_no_arguments_prints_usage_to_stderr_and_exits_2` | Pass |
| 000-CLI-04 | `cli_04_unknown_flag_…`, `cli_04_unknown_command_…`, `cli_04_misspelled_flag_suggests_the_correct_one`, `cli_04_double_dash_alone_…`, `cli_04_invalid_argument_before_help_is_a_usage_error`, `cli::tests::cli_04_usage_errors_go_to_stderr_only` | Pass |
| 000-CLI-05 | `error::tests::cli_05_status_codes_match_the_documented_contract`, `cli_05_usage_errors_end_with_the_usage_status`, and the property test. Review: only `Status` creates exit codes, and the `exit` lint denies `process::exit`. | Pass |
| 000-CLI-06 | `cli_06_output_contains_no_ansi_escapes_even_when_color_is_forced`, `cli_06_control_characters_in_arguments_are_escaped_in_errors`, and the ESC assertions in the property test. Mutations R1 and R2 were killed. | Pass |
| 000-CLI-07 | Three `error::tests::cli_07_*` tests and two `cli::tests::cli_07_*` tests. The Linux-only `cli_07_failed_write_to_stdout_is_reported_and_exits_3` is pending CI. | Pass locally, CI pending. The limitation is documented, but its wording is incomplete (m1). |
| 000-ROB-01 | `rob_01_empty_string_…`, `rob_01_very_long_…`, `rob_01_invalid_utf8_…`, and the property test | Pass |
| 000-ROB-02 | `rob_02_closed_stdout_pipe_exits_0_without_messages`, `cli::tests::rob_02_closed_pipe_ends_quietly_with_success`, `cli::tests::rob_02_failed_stderr_write_still_returns_the_error_status` | Pass |
| 000-ROB-03 | The property test (empty temporary directory) and `rob_03_read_only_working_directory_changes_nothing`. `clippy.toml` `disallowed-types` covers sockets and `process::Command` (lint probes), and `deny.toml` bans networking crates. Review: `src/` does not use `std::fs`. | Pass |
| 000-ROB-04 | `rob_04_version_works_with_an_empty_environment`, every black-box test (`env_clear`), and a manual `env -i` run | Pass. The CI `env -i` step is pending. |
| 000-ENG-01 | Review: `src/main.rs` has 7 lines and 3 statements and only forwards arguments and streams to `cli::run`. | Pass |
| 000-ENG-02 | `rust-toolchain.toml` pins `1.100.1`. `Cargo.toml` has `rust-version = "1.100.1"` and `edition = "2024"`. `Cargo.lock` exists and every `--locked` command passes. | Pass locally. "`Cargo.lock` is committed" is pending a commit. |
| 000-ENG-03 | The `[lints]` section in `Cargo.toml` and the lint probes in section 1 | Pass |
| 000-ENG-04 | `scripts/check` runs fmt, clippy `-D warnings`, test, release build, and cargo-deny. `ci.yml` runs it on `ubuntu-latest` and `macos-latest`. | Pass locally, CI pending |
| 000-ENG-05 | Plan D-08 justifies `clap`, `proptest`, and `tempfile`. `cargo deny --locked check` prints `advisories ok, bans ok, licenses ok, sources ok`. Adding `ureq` gave `error[banned]` (round 1; `deny.toml` is unchanged since). | Pass |
| 000-ENG-06 | `gh api …/git/ref/tags/v7.0.1` returns `3d3c42e5…`, and `…/v2.90.13` returns `b581dad4…`. Both match `ci.yml`. The workflow has `permissions: contents: read` and `persist-credentials: false`. | Pass |
| 000-DOC-01 | `README.md` has what Vegapunk is, 4 non-goals, the pre-alpha status, build from source, and the license. | Pass |
| 000-DOC-02 | `docs/constitution.md`: P1–P11 approved and P12–P14 proposed, each with a Rule, a Verification, and an Applies from phase. Agnosticism has an operational definition. There are Proportionality and Amendments sections. | Pass |
| 000-DOC-03 | `docs/security.md` covers assets, actors, all six trust boundaries, untrusted inputs, the permission model, filesystem safety, secrets, execution, supply chain, and the decisions waiting on R07. `SECURITY.md` describes private reporting and a fallback. | Pass for the documents. Enabling private reporting is pending a maintainer. |
| 000-DOC-04 | `docs/adr/README.md` and ADR-001, ADR-002, and ADR-003 exist. None is `Accepted` or `Rejected`. | Pending maintainer |
| 000-DOC-05 | `AGENTS.md` has commands, a repository map, and working rules. `CLAUDE.md` contains only `@AGENTS.md`. | Pass |
| 000-DOC-06 | `docs/roadmap.md` has increments, phases 00–09, R07–R10 with what each blocks, and links to the ADRs. | Pass |
| 000-DOC-07 | `CONTRIBUTING.md` covers setup (with cargo-deny pinned to 0.22.3), `scripts/check`, the spec and ADR process, and states that the sign-off policy waits on Q2. | Pass |
| 000-DOC-08 | `docs/cli.md` matches the observed behavior: options, argument precedence, `--` alone, escaping, output streams, and exit codes. | Pass, with one wording gap (m1) |
| 000-DOC-09 | `docs/architecture.md` separates current, proposed, and future. The current section matches the code. | Pass |

## 4. Goal 001 acceptance criteria

| # | Criterion | Evidence | Status |
|---|---|---|---|
| 1 | Compiles from a clean checkout with the documented toolchain | Clean copy of the files Git would track: `cargo build --locked` and `scripts/check` pass with 1.100.1. A real clone is impossible until the change set is committed. | Pass locally; clone and Linux pending |
| 2 | Help and version; invalid arguments give predictable errors without panicking; consistent exit codes | AC-001, AC-002, AC-003, AC-008. Precedence of `--help` and `--version` is documented and tested. | Pass |
| 3 | All mandatory gates pass (fmt, clippy `-D warnings`, test, release build; plus cargo-deny) | `scripts/check` exits 0, both online and offline | Pass locally, CI pending |
| 4 | Tests verify observable CLI behavior | 22 black-box tests on macOS (23 on Linux) and 11 library tests. 8 of the 11 round-2 mutations were killed. R9 survives within the contract. | Pass (N1 and N2 are gaps) |
| 5 | Works without AI providers, API keys, external services, or network at runtime | AC-006 and AC-007. No network code, and network access is banned by `deny.toml` and `clippy.toml`. | Pass |
| 6 | Documentation accurately describes the implemented scope | `README.md`, `cli.md`, and `architecture.md` match the observed behavior. Some stale sentences remain in plan and spec (m6, m8, N4, N5). | Pass with minor open items |
| 7 | Significant architectural decisions documented as ADRs | ADR-001, ADR-002, and ADR-003, all `Proposed` | Pass (acceptance pending maintainer) |
| 8 | Remaining research questions explicitly registered | `roadmap.md` §4 (R07–R10, with what each blocks) and `spec.md` §8 (Q1–Q4) | Pass |
| 9 | No unnecessary infrastructure or speculative modules | 4 source files and 5 runtime crates. No empty modules. Every document maps to a requirement. | Pass |
| 10 | Independently verifiable through documented commands | This review used only `scripts/check`, `cargo build`, `cargo install`, and the documented binary invocations. | Pass |
| 11 | Engineering rules | **Rules met:** no `unsafe`; no panic on external input; each direct dependency justified; no credentials (pattern scan, round 1); no telemetry. Actions are pinned to full SHAs with a read-only token. **Exception:** "no silent failures" holds except for the documented EBADF limitation (m1). | Pass with the m1 exception |

## 5. Findings

Severity: **M** major, **m** minor, **n** nit, **N** new in round 2.

| ID | Finding (round 1) | Resolution | Round-2 evidence |
|---|---|---|---|
| M1 | `scripts/check --offline` passed `--disable-fetch`, which cargo-deny 0.22.3 rejects | Fixed | The script now runs `cargo deny --locked --offline check`. `scripts/check --offline` exits 0, under `dash` as well. |
| M2 | `review.md` was missing but linked and cited. FND-009 claimed "clean clone" and FND-010 claimed "review done". | Fixed | This file exists. FND-009 now says "clean copy of the working tree". FND-010 now says "In progress". |
| M3 | `--help` and `--version` silently ignore later arguments, contradicting "any other invocation is a usage error" | Documented, and the behavior is pinned | `docs/cli.md` and 000-CLI-04 describe left-to-right precedence. `vegapunk --help deploy --frobnicate` exits 0. `deploy --help` exits 2. Tests `cli_01_help_ignores_arguments_after_it` and `cli_04_invalid_argument_before_help_is_a_usage_error` pin both. The property test now checks that exit code and streams agree. |
| m1 | EBADF on standard output exits 0 silently | Documented as limitation; **wording still open** | `docs/cli.md` mentions only "not open at all (`>&-`)". `vegapunk --help 1</dev/null`, where standard output is open read-only, also exits 0 with no message. **Fix:** say "not open for writing". |
| m2 | ANSI escapes in arguments were echoed to standard error | Fixed | ESC, BEL, CR, and U+009B are shown as `\u{1b}`, `\u{7}`, `\r`, and `\u{9b}`. `od -c` shows no 033 byte. R1 and R2 were killed. The regression seed `tests/cli.proptest-regressions` (`args = ["\u{1b}"]`) records that the new property caught the defect. |
| m3 | False claim that ESLint and Ruff use the same 1/2/3 split | Fixed | ADR-003:22 and plan.md:90 are reworded. ADR-003 now has Medium confidence for code 3. |
| m4 | The plan's table said code 3 is not emitted | Fixed | plan.md:85 now says "Yes, when output cannot be written". |
| m5 | FND-001 was Done, but the roadmap did not link the ADRs | Fixed | roadmap.md:46 links ADR-001, ADR-002, and ADR-003. |
| m6 | "CI runs only `scripts/check`" and the local cargo-deny version was unpinned | Fixed, except one line | cargo-deny is pinned to 0.22.3 in `AGENTS.md`, `CONTRIBUTING.md`, plan §1, and the script's error message. Plan D-06 and FND-006 are reworded. **Open (n):** plan.md:220 still says "CI calls only that command". |
| m7 | Proposed ADR-003 was implemented although "Code must not depend on [Proposed ADRs]" | Fixed by changing the rule | `adr/README.md` (lifecycle) and `architecture.md` §2 now let the introducing spec depend on its Proposed ADR. That spec cannot close until the ADR is accepted. The maintainer should confirm this rule change. |
| m8 | "Tested in CI" stated as fact while CI has never run | Partly fixed | `README.md` and `architecture.md` now describe the workflow. **Open:** plan.md:207 ("both tested in CI") and spec.md:160 (Q4, "tested in CI"). |
| m9 | The vulnerability-reporting channel was not enabled and had no fallback | Fallback added; enabling is pending maintainer | `SECURITY.md:9` adds a fallback. `gh api …/private-vulnerability-reporting` still returns `{"enabled":false}`. |
| m10 | The lints missed `unreachable!`, indexing, `process::exit`, and similar | Fixed | Lint probes fail on all of them. `assert!` is documented as review-only in constitution P2. Residual: N6. |
| m11 | Untested claims (`bin_name`, read-only working directory, color mechanism) | Fixed | R5 was killed by `cli_01_usage_names_vegapunk_whatever_the_program_name`. `rob_03_read_only_working_directory_changes_nothing` was added. Plan D-02 and `architecture.md` now credit plain-text rendering and escaping, not the disabled feature. |
| m12 | `deny.toml` bans do not cover `std::net` or `std::process` | Fixed | `clippy.toml` `disallowed-types` covers them, and the probes for `TcpStream`, `UdpSocket`, and `Command` fail clippy. Residual: N6. |
| m13 | v0.1 contents contradicted each other across spec, plan, and roadmap | Fixed | spec.md:8, plan D-10, and roadmap.md:212 all say "specs 000–005". |
| m14 | FND-007 named Spec 002 as the one needing the execution trust policy | Fixed | tasks.md:136 now names the Engineering Checks increment. |
| m15 | CI cancelled in-progress runs on `main`; no job timeout | Fixed | `cancel-in-progress` now applies to pull requests only, and `timeout-minutes: 30` is set. |
| n1 | "8-step" cycle versus 10 steps listed | Fixed | tasks.md:58 |
| n2 | In-scope list omitted ADR-003 | Fixed | spec.md:55 |
| n3 | "Every gate runs with `--locked`" and "reproducible builds" overstated | Fixed | ENG-04, `CONTRIBUTING.md`, and `security.md` §7 ("Pinned inputs") are reworded. |
| n4 | The CI install step did not check output | Fixed | The step compares the version with `Cargo.toml` and greps for `^Usage: vegapunk$`. The simulation with `-eo pipefail` exits 0. |
| n5 | `scripts/check` ignored extra arguments | Fixed | `scripts/check --offline junk` exits 2 with the usage message. |
| n6 | The `error-context` feature was redundant | Fixed | Removed. The runtime dependency tree is unchanged: 5 crates. |
| n7 | "main.rs at most 5 lines" | Fixed | Plan §4 now says "three statements". |
| n8 | `vegapunk --` alone was undocumented | Fixed (documented) | `cli.md` and spec §7. The test still passes only because the help text lists `--help`, which is acceptable for a documented alias of "no arguments". |
| n9 | `source()` for usage errors was untested | Fixed | R6 was killed. |
| n10 | The invalid UTF-8 test asserted little | Fixed | It now uses `assert_usage_error`. |
| n11 | AC-013 was out of order | Fixed | spec.md §6 |
| N1 (m) | **New.** No test pins the line structure of diagnostics. Mutation R3 (escape newlines too) survives and turns every usage error and the no-arguments help into a single line with literal `\n`. | Open | **Fix:** assert the exact standard error for one usage error, for example `--frobnicate`. |
| N2 (n) | **New.** No test covers the tab exception in `escape_controls`. R4 survives. | Open | — |
| N3 (n) | **New.** Raw newlines and tabs in arguments are echoed unescaped by design, so an argument can add fake lines to a diagnostic: `vegapunk "$(printf 'x\n\nerror: forged line')"` prints a separate `error: forged line` line. U+202E is echoed as is. This is not an ANSI escape, so 000-CLI-06 holds. | Open; decide | **Option:** escape the echoed value itself, not the rendered message. |
| N4 (n) | **New.** The TOML block in plan D-04 (plan.md:114–125) still lists only the original six lints. | Open | `Cargo.toml` is the source of truth. |
| N5 (n) | **New.** FND-005's check ("searching `src/` for `ExitCode::from` returns only `error.rs`") is vacuous: the search finds nothing, because `error.rs` uses `Self::from`. | Open | `grep -rn ExitCode src/` returns `error.rs:32` and the signature at `main.rs:3`. |
| N6 (n) | **New.** Residual gaps in the lints. `std::process::abort`, `std::os::unix::net::UnixStream`, `ExitCode::from` outside `error.rs`, and `std::fs` all pass clippy. Only `std::fs` and `assert!` are documented as review-only. | Open | Lint probes in section 1 |

## 6. Pending before Spec 000 can close

1. **Commit and push** the change set. This makes "`Cargo.lock` is committed" (000-ENG-02) true and gives this review a commit SHA (AC-012).
2. **First CI run** green on `ubuntu-latest` and `macos-latest`. It must include the Linux-only `/dev/full` test and the install step. Record the run links here (AC-004, AC-005, AC-009, AC-013, 000-ENG-04).
3. **Maintainer decision on ADR-001, ADR-002, and ADR-003:** each `Accepted` or `Rejected` (AC-011, 000-DOC-04, FND-008). This includes confirming the changed ADR lifecycle rule (m7).
4. **GitHub settings**, all verified as disabled today:
   - branch protection on `main` requiring CI (`Branch not protected`),
   - secret scanning with push protection (`disabled`),
   - private vulnerability reporting (`{"enabled":false}`).
5. **Open questions:**
   - Q4: confirm the platforms (spec §9).
   - Q2: the sign-off policy. It must be decided before the first external contribution is merged, but it does not block closing this spec.
   - Q3 may stay open.
6. **Recommended before close:**
   - Fix the m1 wording ("not open for writing").
   - Remove the stale lines (m6: plan.md:220; m8: plan.md:207 and spec.md:160; N4; N5).
   - Add the exact-output test (N1).
7. Then update this review with the commit SHA, the CI links, and the ADR decisions, and set the spec status to `Done` (FND-010).

## 7. Lessons

1. **Execute every documented command path.** `--offline` was documented in four places, but the gate never ran it, so a tool-version change broke it unnoticed. Pin the version of every tool the docs name, and make each documented mode run somewhere: in CI, or as a review checklist item.
2. **A status needs an artifact.** FND-009 and FND-010 claimed verification and a review before the evidence existed. Add an agent rule: a task status other than "Not started" must cite evidence that exists in the tree, or say "pending".
3. **Write contracts from observed behavior.** The CLI contract and spec missed clap's precedence rule and the ESC echo. Generate `cli.md` examples from real runs. Make property tests assert the documented relationships, such as exit code versus stream, not only that the code is in an allowed set. The strengthened property found the ESC defect immediately.
4. **Run mutations at close-out.** In both rounds, mutation testing found claims that no test protected: `bin_name`, the color mechanism, and the line layout. Add a short mutation pass to the review checklist for Spec 001.
5. **Test the mechanism, not just the outcome.** The plan credited the disabled `color` feature for plain output. Enabling the feature changed nothing, because rendering to a string strips styles. When a plan says "X guarantees Y", a mutation of X must make a test fail.
6. **Check that grep-based Done-when conditions return what they claim** (N5).
7. **Commit early on a branch.** Without a commit there is no clone, no CI, and no SHA, so three acceptance criteria could only be checked approximately.
8. **Reviewer independence.** This review shares the implementer's model family. For Spec 001, which introduces the first persisted contract, a maintainer or a reviewer from a different model family should do or spot-check the close-out review.

## 8. Implementer follow-up after round 2

*Written by the implementer, not by the reviewer. The reviewer has not re-verified these changes. They need a check in the next review pass or by a maintainer.*

| Finding | Change | Evidence observed by the implementer |
|---|---|---|
| m1 | `docs/cli.md` and 000-CLI-07 now say "not open for writing (closed, or opened read-only)". | Documentation change only |
| m6 | plan.md §4 for 000-ENG-04 now reads "CI runs it, then an installation check". | Documentation change only |
| m8 | plan D-11 and spec Q4 now say "covered by the CI workflow" instead of "tested in CI". | Documentation change only |
| N1 | New test `cli_04_usage_error_has_the_documented_layout` asserts the exact standard error for `--frobnicate`. | Mutation R3 (escape newlines too) now fails this test. |
| N2 | New test `cli_06_tabs_in_arguments_are_kept_in_errors`. | Mutation R4 (escape tabs too) now fails this test. |
| N3 | **Accepted, not fixed.** No current option takes a value, so any argument with a newline is already a usage error. `docs/cli.md` documents the behavior and says it will be revisited when the first option that takes a value is added. | Documentation change only |
| N4 | The TOML block in plan D-04 now matches `Cargo.toml`. It lists the checks that remain review-only. | Documentation change only |
| N5 | FND-005's Done-when now uses `grep -rn ExitCode src/`. That command returns `error.rs` (the `From<Status>` impl) and `main.rs` (the return type). | `grep` output as stated |
| N6 | `clippy.toml` now forbids `std::os::unix::net::{UnixStream, UnixListener, UnixDatagram}` and `std::process::abort`. `ExitCode` outside `error.rs`, `std::fs`, and `assert!` stay review-only, as documented in plan D-04 and constitution P2. | Lint probes in a scratch copy: `std::process::abort()` and `UnixStream::connect` fail clippy. |

After these changes:

- `scripts/check` and `scripts/check --offline` exit 0 on macOS arm64.
- The suite has 35 tests: 11 library and 24 black-box (25 on Linux).

## 9. Cross-model review of commit `5a3719e`

### 9.1 Method

| Field | Value |
|---|---|
| Reviewer | OpenAI Codex CLI 0.169.1, model `gpt-6.2-sol`, reasoning effort medium. A different model family from the implementer and from the reviewer of sections 1–7. Not a human. |
| Date | 2026-12-04 |
| Target | Commit `5a3719e` on branch `goal-001-foundation` ([PR #1](https://github.com/VegapunkOS/vegapunk/pull/1)), in a private clone |
| Sandbox | Writes allowed only in the clone, the temporary directory, and `~/.cargo`. No network: every cargo command ran offline. |
| Instructions | Find defects in the code, tests, gates, documents, and status records. Form a view of the code before reading this review. Leave the clone clean. |

Codex ran the gates, built and installed the commit from a fresh clone, probed the binary with raw argument bytes, pipes, and pseudo-terminals, and tried mutations and lint probes in scratch copies. It left the clone clean. Its full report is not stored in the repository; the findings below are summarized from it.

### 9.2 Findings and fixes

*The **Fix** and **Evidence** columns were written by the implementer. Codex has not re-verified them yet.*

| # | Codex severity | Finding | Fix | Evidence observed by the implementer |
|---|---|---|---|---|
| X1 | Blocker for close-out | AC-011 is unmet: all three ADRs are `Proposed`. The ADR lifecycle also contradicted AC-011: AC-011 allows a rejected ADR followed by a spec update, but the lifecycle said the spec cannot close until the ADR is accepted. | The lifecycle now reads "accepted, or rejected and the specification updated so that it no longer depends on it" (`docs/adr/README.md`, `docs/architecture.md`). AC-011 still waits on a maintainer. | Documentation change only |
| X2 | Major | A short-option group such as `-hx`, `-h=1`, `-h` followed by a newline, or `-h` followed by invalid UTF-8 prints help and exits 0. This contradicted section 8's N3 claim that any argument containing a newline is a usage error. | The behavior is kept and documented as a rule: a group is read one letter at a time, so `-hx` means `-h -x`, consistent with help taking precedence (`docs/cli.md`, 000-CLI-04, spec section 7). The N3 claim is corrected: an argument with a newline is a usage error unless it follows help or version. In that case nothing is echoed, so no line can be forged in a diagnostic. **Reversible assumption:** rejecting such groups strictly is possible if a maintainer prefers it. | New tests `cli_01_short_option_group_is_read_letter_by_letter`, `cli_02_version_ignores_arguments_after_it`, and `cli_04_invalid_letter_before_help_in_a_group_is_a_usage_error` |
| X3 | Major | `cargo-deny` accepts a local path dependency, so "crates.io only" was overstated. | The claim now reads "no registry other than crates.io and no Git sources". A path dependency is first-party code in this repository and is reviewed with the change (000-ENG-05, `security.md`, `architecture.md`, plan D-08, `deny.toml`). | Documentation change only |
| X4 | Major | The CI install check discarded the binary's exit status, so a binary that printed the right text and exited 2 passed. | Each output is captured in its own assignment, and the step runs with `shell: bash`, which adds `pipefail`. | Simulation: a stand-in that prints the expected text and exits 2 fails the step with exit 2; the real binary passes with 0. |
| X5 | Minor | `scripts/check` accepted any `cargo-deny` version, and `--offline` applied only to `cargo deny`. | The script refuses any version other than 0.22.3. `--offline` sets `CARGO_NET_OFFLINE=true` for every cargo command. | A stand-in reporting `cargo-deny 0.21.0` makes the script exit 1 with the install command. |
| X6 | Minor | `std::net::ToSocketAddrs::to_socket_addrs` (name resolution) passed clippy. | Added to `disallowed-methods`. Plan D-04 now calls the lints a guard, not a proof. | Three call forms (`ToSocketAddrs::to_socket_addrs(&x)`, `"host:0".to_socket_addrs()`, `("host", 0).to_socket_addrs()`) fail clippy. |
| X7 | Minor | The property test missed C1 controls such as U+009B: replacing `is_control` with `is_ascii_control` passed all tests. Its "panicked" check also failed when the input itself contained "panicked". | The property test rejects any control character other than newline and tab, and samples C1 inputs. The "panicked" check is removed: a panic exits with 101, which the exit-code check already rejects. `cli_06_control_characters_in_arguments_are_escaped_in_errors` now includes U+009B. | The `is_ascii_control` mutation now fails two tests. |
| X8 | Minor | Several tests could pass with their behavior broken. | The closed-pipe test closes the reader before the binary starts. The `--` test compares its standard error with the no-arguments case. Version precedence has its own tests. The error-source tests check the concrete source type. The read-only directory test is renamed `rob_03_works_in_a_read_only_working_directory`, and `security.md` now claims only that the working directory is left unchanged. **Not changed:** newlines echoed in diagnostics stay unpinned, because `docs/cli.md` lists them as a limitation to revisit, not as a contract. | Mutation "a broken pipe is a runtime error" now fails `rob_02_closed_stdout_pipe_exits_0_without_messages` on every run. |
| X9 | Minor | Status records overstated or were out of date: FND-001 was `Done` although phases 08 and 09 have no definition of done; FND-009 and this review said nothing was committed; sections 2 and 3 say every black-box invocation runs with an empty environment, but the color test adds `CLICOLOR_FORCE` and `TERM`. | FND-001 records the deviation for the maintainer. FND-006, FND-009, and FND-010 cite the commit and the CI run. **Correction to sections 2 and 3:** black-box invocations start from an empty environment; the color test adds the two variables it needs, and the test helper keeps `LLVM_PROFILE_FILE` when a coverage tool sets it. | Documentation change only |

After these fixes, on macOS arm64:

- `scripts/check` and `scripts/check --offline` exit 0.
- The suite has 39 tests: 11 library and 28 black-box (29 on Linux).
- `cargo-mutants`: 23 mutants, 20 caught, 3 unviable, 0 missed.
- `cargo-llvm-cov`: 96.47% of lines, with the same two uncovered places as in section 10.

### 9.3 Acceptance criteria according to Codex, at `5a3719e`

Confirmed: AC-001, AC-002, AC-006, AC-007, AC-008 (for tested inputs), AC-013 (Linux `/dev/full` not run by Codex). Confirmed on macOS only: AC-004, AC-005, AC-009. Refuted: AC-003, by X2. Qualified: AC-010, by X3. Unmet: AC-011. Partial: AC-012.

### 9.4 Verification round on commit `0a5373a`

Codex (same CLI and model, session `01a24128-e0f7-7962-b27e-699acad57dc5`) verified section 9.2 against commit `0a5373a` in a fresh private clone. It reproduced the evidence itself: stand-in binaries, mutations with a fixed `PROPTEST_RNG_SEED`, clippy probes, path-dependency probes, `cargo-mutants`, coverage, and the three reproducible builds.

| Row | Codex verdict | Reason when not resolved |
|---|---|---|
| X1 | Partly resolved | The lifecycle is fixed; the ADRs are still `Proposed`. |
| X2 | Partly resolved | The rule is right, but `docs/cli.md` still said that every argument with a newline is a usage error. |
| X3 | Partly resolved | A path dependency can point outside the repository, so reviewing the diff cannot establish where it comes from. |
| X4 | Resolved | |
| X5 | Partly resolved | The version probe ignored its exit status and ran before offline mode was set. |
| X6 | Resolved | |
| X7 | Resolved | |
| X8 | Resolved | |
| X9 | Partly resolved | FND-001 was still `Done` with an unaccepted deviation; FND-010 cited no CI run. |

On X2, Codex judged the decision on its merits: keep `-hx` meaning `-h -x`. The cost is that a mistyped flag appended to a group that starts with `h` or `V` still succeeds, which follows from the documented early exit.

New findings, and the implementer's fixes (*not yet re-verified by Codex*):

| # | Codex severity | Finding | Fix | Evidence observed by the implementer |
|---|---|---|---|---|
| Y1 | Major | `docs/cli.md` promised that every argument with a newline is a usage error and that newlines are kept, while `-h` followed by a newline exits 0, and X8 called newline echo outside the contract. | The newline and tab echo is now a **known limitation** that scripts must not rely on, with an example. The group rule says the rest of the group is ignored whatever it contains, and that `--help=1` is a usage error. | The documented example prints a forged `error:` line and exits 2. |
| Y2 | Minor | The `cargo-deny` version probe discarded its exit status and ran before offline mode. | Offline mode is set first, and a failing probe counts as "not installed". | A stand-in that prints `cargo-deny 0.22.3` and exits 2 makes the script exit 1. |
| Y3 | Minor | Path dependencies can point outside the repository, and `cargo-deny` skips them. | New test `tests/supply_chain.rs` reads `Cargo.lock` and requires every package except Vegapunk itself to come from crates.io. The documents say "crates.io only" again, now with this test as the evidence. | With a path dependency outside the repository, `eng_05_every_dependency_comes_from_crates_io` fails and names the crate; on the real tree it passes. |
| Y4 | Minor | FND-001 was `Done` although one of its conditions is unmet. | FND-001 is now "Waiting on a maintainer". | Documentation change only |
| Y5 | Nit | Section 10 split the requirements 13/13 instead of 11/15, and the coverage row did not say that it needed the harness change. | Both corrected. | Documentation change only |

### 9.5 Third round, on commit `f92652e`

Codex (session `01a2412f-682f-7842-835b-8bd0880a2d06`) verified section 9.4. Y1, Y2, Y4, and Y5: **Resolved**. Y3: **Partly resolved**. It also found that `architecture.md` still said every control character is escaped, without the newline and tab exception.

| # | Codex severity | Finding | Fix | Evidence observed by the implementer |
|---|---|---|---|---|
| Z1 | Major | The first `tests/supply_chain.rs` exempted any package named `vegapunk`, so an external path dependency with that name passed every gate. | The test no longer parses `Cargo.lock`. It asks Cargo for the graph with `cargo tree` and exempts only the root package, matched by name, version, and path. | An external path dev-dependency named `vegapunk` now fails the test. |
| Z2 | Major | The test split `Cargo.lock` on the literal `[[package]]`. The valid TOML header `[[ package ]]` hid a path dependency, and an extra space before `=` caused a false failure. | Same fix: Cargo parses its own lock file. | With `[[ package ]]` in `Cargo.lock`, `cargo test --locked` still fails and names the path dependency. |
| Z3 | Nit | `architecture.md` said control characters in echoed input are escaped, without the newline and tab exception. | Exception added. | Documentation change only |

**Residual risk, not fixed:** source replacement in a `.cargo/config.toml`, for example vendoring crates.io into a local directory, would still display as crates.io. No such file exists in the repository, and adding one would show up in review.

### 9.6 Fourth round, on commit `181f1e9`

Codex (session `01a24133-b710-79e3-9bb7-b14ac74b947d`) verified Z1–Z3 by reproducing both earlier bypasses: **all resolved**. It then tried to bypass the new test. A Windows-only path dependency, a build dependency, a local procedural macro, a `[patch.crates-io]` path override, a local Git source, and an alternate registry were all caught, and a crates.io procedural macro passed as it should. It found these gaps:

| # | Codex severity | Finding | Resolution | Evidence observed by the implementer |
|---|---|---|---|---|
| W1 | Major | An optional path dependency, enabled only by a feature, passed: `cargo tree` used the default features. | `--all-features` added. | Codex's fixture (`optional = true` plus a feature) now fails the test and names the crate. |
| W2 | Major | A path dependency of another workspace member passed: only the root package was examined. | `--workspace` added. Any workspace member other than the root now fails the test until the exemption is extended deliberately. | Codex's fixture (a `member` with a path dependency) now fails the test and names both the member and the dependency. |
| W3 | Minor | Confirmed the residual risk in section 9.5: `cargo vendor` with source replacement in `.cargo/config.toml` passes the full gate. | **Accepted, not fixed.** It requires adding a configuration file and a vendor directory, which review would see. Recorded in plan D-08. | — |
| W4 | Minor | A newline in the checkout path makes the test fail falsely, because the output is split into lines. | **Accepted, not fixed.** It fails closed, and such paths are very unusual. | — |
| W5 | Minor | Offline, with sources cached for the host only, the test fails because the all-targets graph needs other targets' sources. | Documented in the test and in `CONTRIBUTING.md`: run `cargo fetch --locked` once while online. The failure is closed and its message names the missing crate. | Documentation change only |

The W1 and W2 fixes were verified by the implementer with Codex's own reproduction steps. No further Codex round was run.

## 10. Automated evaluations of commit `5a3719e`

*Run by the implementer.*

| Evaluation | Result |
|---|---|
| CI ([run 47338508347](https://github.com/VegapunkOS/vegapunk/actions/runs/47338508347)) | Passed on `ubuntu-latest` and `macos-latest`. Linux ran 25 black-box tests, including `cli_07_failed_write_to_stdout_is_reported_and_exits_3` against `/dev/full`, which had never run before. The install check passed on both. |
| Mutation testing (`cargo-mutants` 27.1.0) | 23 mutants: 20 caught, 3 unviable, 0 missed. |
| Coverage (`cargo-llvm-cov` 0.9.3) | Measured on `5a3719e` plus the test-harness change described below, without which the committed tree fails under coverage. 96.41% of lines (161 of 167), 97.44% of regions. Uncovered: the `Ok(_)` branch in `cli.rs`, documented as unreachable, and the `flush` method of a test writer that is never reached. |
| Reproducible build | Three release builds on the same machine, from the same source path, into different target directories, produced the same SHA-256 (`dc7f447c…`). Reproducibility across machines is not verified. |
| Traceability | All 26 requirement IDs have evidence: the 11 CLI and ROB requirements through tests named after them, the 15 DOC and ENG requirements through the gates and this review. |

Measuring coverage exposed a test-harness gap. The black-box tests cleared the whole environment, including `LLVM_PROFILE_FILE`, so the instrumented binary wrote its profile into the working directory. The property test correctly reported that as a side effect. The test helper now keeps that one variable when it is set.

### 10.1 CI runs for the reviewed commits

Every run passed on `ubuntu-latest` and `macos-latest`, including the installation check.

| Commit | Content | Run | Tests (library + black-box + supply chain), Linux / macOS |
|---|---|---|---|
| `5a3719e` | Foundation | [47338508347](https://github.com/VegapunkOS/vegapunk/actions/runs/47338508347) | 11 + 25 / 11 + 24 |
| `0a5373a` | Fixes for section 9.2 | [47340327880](https://github.com/VegapunkOS/vegapunk/actions/runs/47340327880) | 11 + 29 / 11 + 28 |
| `f92652e` | Fixes for section 9.4 | [47341490627](https://github.com/VegapunkOS/vegapunk/actions/runs/47341490627) | 11 + 29 + 2 / 11 + 28 + 2 |
| `181f1e9` | Fixes for section 9.5 | [47342248641](https://github.com/VegapunkOS/vegapunk/actions/runs/47342248641) | 11 + 29 + 2 / 11 + 28 + 2 |
| `4560ed9` | Fixes for section 9.6 | [47343263802](https://github.com/VegapunkOS/vegapunk/actions/runs/47343263802) | 11 + 29 + 2 / 11 + 28 + 2 |

### 10.2 Lessons

1. **A different model family found what two same-family rounds missed:** three major findings (X2–X4), each with a concrete reproduction.
2. **A perfect mutation score is not proof.** `cargo-mutants` reported no missed mutants, yet a hand-written mutation (X7) survived, because the tool does not generate that kind of change. Use both.
3. **Check exit statuses, not only output,** in every shell check (X4).
4. **Do not hand-roll a parser for a security check.** The first source check parsed `Cargo.lock` itself and was bypassed twice; asking Cargo was both simpler and stronger (Z1, Z2). Each new check still needed an attacker's eye: the next round found two more gaps (W1, W2).
5. **Review rounds converge but do not end on their own.** Findings went from nine to five to three to two, each set narrower. Decide in advance how many rounds a spec gets.

## 11. Later decisions and changes, recorded during Spec 001

*Written on 2026-12-04, on the Spec 001 branch, so that this record stays current. Spec 000 itself is unchanged.*

- **ADR-001, ADR-002, and ADR-003 are accepted** by the maintainer (2026-12-04), so AC-011 and 000-DOC-04 pass.
- **The repository settings are enabled** by the maintainer (2026-12-04), verified through the GitHub API: branch protection on `main` requiring both CI jobs (`Quality gates (ubuntu-latest)` and `Quality gates (macos-latest)`) on an up-to-date branch, with force pushes and deletion blocked and an administrator bypass; secret scanning with push protection; and private vulnerability reporting.
- **000-CLI-06's tab exception is superseded** by 001-CLI-05: every control character in diagnostics is escaped, newline and tab included. `cli_06_tabs_in_arguments_are_kept_in_errors` was replaced by `s001_cli_05_tabs_are_escaped`, which still verifies 000-CLI-06's escaping. The known limitation N3 (forged lines) is closed.
- **The usage line** is now `Usage: vegapunk [COMMAND]`, since commands exist; `cli_04_usage_error_has_the_documented_layout` and the CI smoke step were updated.
- **000-ROB-03 now covers only the invocations Spec 000 defines.** `init` creates files by design (Spec 001), so the property test `rob_01_rob_03_cli_05_arbitrary_arguments` skips argument vectors that name a command.

- **Every requirement now has a test named after it.** Fourteen documentation and engineering requirements were verified by review only. `tests/docs.rs` now checks the structure each asks for: the package layout and thin binary, the pinned toolchain and edition, the lint configuration, the gates in `scripts/check` and CI, a plan justifying each direct dependency, actions pinned to commit SHAs with a read-only token, and the required sections of the README, constitution, security baseline, ADRs, `AGENTS.md`, roadmap, `CONTRIBUTING.md`, `docs/cli.md`, and `docs/architecture.md`. Each was shown to fail when its file was changed. Review still judges the prose, and 000-DOC-04's acceptance of ADR-001 and ADR-002 remains the maintainer's.

**Closed on 2026-12-04.** The maintainer delegated the remaining decisions that need no business or legal judgment, and Claude made them: the roadmap now defines done for phases 08 and 09 (FND-001), Q4 confirms the tier-1 platforms, and principles P12 to P14 are approved. Every acceptance criterion has its evidence, and the spec's status is `Done`; merging PR #1 is the maintainer's ratification. Q2 (copyright owner, and a DCO or a CLA) stays with the maintainer, as a business decision, and must be answered before the first external contribution is merged. Q3 may stay open.
