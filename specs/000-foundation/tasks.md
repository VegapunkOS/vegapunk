# Spec 000 — Tasks

Each task is one reviewable change. A task is done only when its **Done when** conditions are verified, not when its files exist.

**Sizes:** `S` means up to half a session. `M` means about one session.

**Status** records the verified state, not the state of the files. Evidence is in [review.md](review.md).

## Dependency graph

```mermaid
graph LR
  FND001[FND-001 Vision & roadmap] --> FND002[FND-002 Constitution]
  FND001 --> FND003[FND-003 Rust bootstrap]
  FND002 --> FND003
  FND001 --> FND007[FND-007 Security baseline]
  FND002 --> FND007
  FND002 --> FND008[FND-008 Decision registry]
  FND003 --> FND005[FND-005 Exit-code contract]
  FND005 --> FND004[FND-004 Minimal CLI]
  FND003 --> FND006[FND-006 Quality gates & CI]
  FND004 --> FND009[FND-009 Clean-install verification]
  FND006 --> FND009
  FND007 --> FND009
  FND008 --> FND009
  FND009 --> FND010[FND-010 Close-out review]
```

After FND-002, three tracks can run in parallel: FND-003 → 005 → 004, FND-007, and FND-008. FND-006 can start as soon as FND-003 is done.

## Backlog

### FND-001 · Write the vision, non-goals, and English roadmap

- **Status:** Done. The roadmap gives definitions of done for every phase; those of phases 08 and 09 were written on 2026-12-04 under the maintainer's delegation.
- **Depends on:** nothing
- **Size:** M
- **Covers:** 000-DOC-01, 000-DOC-06
- **Deliverables:**
  - `README.md`, replacing the current placeholder.
  - `docs/roadmap.md`, the English version of the approved roadmap with the adjustments from this spec.
- **Done when:**
  - The README states what Vegapunk is, at least three explicit non-goals (what it does not try to replace), its pre-alpha status, how to build from source, and its license.
  - The roadmap lists phases 00–09 with their definitions of done. It records what moved to Spec 001 and links ADR-001 and ADR-002.

### FND-002 · Write the constitution

- **Status:** Done
- **Depends on:** FND-001; answer to Q1
- **Size:** M
- **Covers:** 000-DOC-02
- **Deliverables:** `docs/constitution.md`
- **Done when:**
  - Every principle has a **Rule**, a **Verification** (automated check or review question), and an **Applies from** phase.
  - Agnosticism uses the operational definition: no mandatory provider dependency, demonstrated by conformance tests.
  - Principles not approved under Q1 are marked `Proposed`.
  - An amendment section explains how the constitution changes: a pull request plus an ADR when a change affects code.
  - It includes a proportionality rule: the full methodology applies to goals and high-risk work, with a documented lighter path for low-risk changes.

### FND-003 · Bootstrap the Rust package

- **Status:** Done
- **Depends on:** FND-001, FND-002
- **Size:** S
- **Covers:** 000-ENG-01, 000-ENG-02, 000-ENG-03, 000-DOC-05
- **Deliverables:**
  - `Cargo.toml`: version `0.1.0-dev`, edition 2024, `rust-version`, `[lints]` as in plan D-04, Apache-2.0 license metadata.
  - `Cargo.lock`, `rust-toolchain.toml`, `clippy.toml`.
  - `src/main.rs` and `src/lib.rs`.
  - `AGENTS.md` and `CLAUDE.md`.
- **Done when:**
  - `cargo build --locked` and `cargo clippy --all-targets --locked -- -D warnings` pass with the pinned toolchain.
  - Adding `unsafe {}` or `.unwrap()` to non-test code makes the build or clippy fail. Check this once by hand and record the result in the pull request.
  - `AGENTS.md` lists the build and test commands, the repository map, and the working rules. `CLAUDE.md` only points to it.

### FND-005 · Define the exit-code contract

- **Status:** Done
- **Depends on:** FND-003
- **Size:** S
- **Covers:** 000-CLI-05, 000-DOC-08
- **Deliverables:**
  - `src/error.rs` with `Status`, its conversion to `std::process::ExitCode`, and `Error`, plus unit tests.
  - `docs/cli.md` with the contract table from plan D-03.
  - `docs/adr/003-exit-code-contract.md`.
- **Done when:**
  - Unit tests assert the numeric value of every `Status` variant.
  - `docs/cli.md` matches those values.
  - No other module creates exit codes: `grep -rn ExitCode src/` returns only the `From<Status>` implementation in `error.rs` and the return type of `main`.

### FND-004 · Implement the minimal CLI

- **Status:** Done
- **Depends on:** FND-005
- **Size:** M
- **Covers:** 000-CLI-01 to 000-CLI-04, 000-CLI-06, 000-CLI-07, 000-ROB-01 to 000-ROB-04
- **Deliverables:**
  - `src/cli.rs`
  - `tests/cli.rs`, including the property-based tests, the closed-pipe test, and the empty-environment test.
- **Done when:**
  - Tests for AC-001, AC-002, AC-003, AC-006, AC-007, AC-008, and AC-013 exist, carry requirement IDs in their names, and pass.
  - The property-based test runs at least 256 cases and covers invalid UTF-8 on Unix.
  - `src/main.rs` contains no logic beyond the call shown in plan D-03.

### FND-006 · Set up quality gates, CI, and the contribution guide

- **Status:** Done, except the Q2 decision, which must come before the first external contribution. `scripts/check` passes locally, and CI passed on Linux and macOS for commit `5a3719e` ([run 47338508347](https://github.com/VegapunkOS/vegapunk/actions/runs/47338508347)). The maintainer enabled branch protection on `main`, secret scanning with push protection, and private vulnerability reporting on 2026-12-04.
- **Depends on:** FND-003; Q4 (assumed)
- **Size:** M
- **Covers:** 000-ENG-04, 000-ENG-05, 000-ENG-06, 000-DOC-07
- **Deliverables:**
  - `scripts/check`, including the `--offline` option.
  - `deny.toml`
  - `.github/workflows/ci.yml`
  - `CONTRIBUTING.md`
- **Done when:**
  - `scripts/check` passes locally, and CI passes on Linux and macOS by running `scripts/check` followed by an installation check.
  - Adding a banned crate (for example `reqwest`) to a throwaway branch makes the gate fail.
  - Every action is pinned to a full SHA, and the workflow sets `permissions: contents: read`.
  - `CONTRIBUTING.md` covers setup, `scripts/check`, the spec and ADR process, and the sign-off policy, or states that it is pending until Q2 is decided.
  - A maintainer enables branch protection on `main` (CI required) and secret scanning with push protection.

### FND-007 · Write security baseline v0

- **Status:** Done. The maintainer enabled private vulnerability reporting on 2026-12-04.
- **Depends on:** FND-001, FND-002
- **Size:** M
- **Covers:** 000-DOC-03
- **Deliverables:**
  - `docs/security.md`
  - `SECURITY.md`
- **Done when:**
  - `docs/security.md` lists assets, actors, and trust boundaries: user, Vegapunk process, managed repository, external agents, extensions, and network services.
  - It names the untrusted inputs for each boundary and states the current permission model: no file access, no network, no processes.
  - It sets rules for filesystem safety, secrets, executing code, and data leaving the machine, and describes the supply-chain controls.
  - It lists the decisions waiting on R07, including the execution trust policy that the Engineering Checks increment needs before it can run project tools.
  - `SECURITY.md` describes private reporting, and a maintainer enables GitHub private vulnerability reporting.

### FND-008 · Document the architecture and resolve the decision registry

- **Status:** Done. The maintainer accepted ADR-001, ADR-002, and ADR-003 on 2026-12-04.
- **Depends on:** FND-002
- **Size:** S
- **Covers:** 000-DOC-04, 000-DOC-09
- **Deliverables:**
  - `docs/architecture.md`
  - Status updates to ADR-001, ADR-002, and ADR-003, and to the index in `docs/adr/README.md`.
- **Done when:**
  - `docs/architecture.md` separates current implementation, proposed architecture, and future capabilities, and describes nothing as implemented that is not.
  - A maintainer has marked each ADR `Accepted` or `Rejected`.
  - If either is rejected, `spec.md` and `plan.md` are updated to match before FND-009 starts.

### FND-009 · Verify installation from a clean clone

- **Status:** Done. CI [run 47338508347](https://github.com/VegapunkOS/vegapunk/actions/runs/47338508347) checked out commit `5a3719e` on Linux and macOS, installed it with `cargo install --locked --path .`, and ran `--version` and `--help` under `env -i`. The Codex review also built and installed that commit from a fresh local clone (`review.md`, section 9).
- **Depends on:** FND-004, FND-006, FND-007, FND-008
- **Size:** S
- **Covers:** AC-004, AC-006, AC-009
- **Deliverables:** the CI install job described in plan D-07.
- **Done when:**
  - On a fresh clone, `cargo build --locked` and `cargo install --locked --path .` succeed on Linux and macOS.
  - The installed binary passes AC-001 and AC-002 when run under `env -i`.
  - The links to those CI runs are ready to cite in the review.

### FND-010 · Close out and review Spec 000

- **Status:** Done (2026-12-04): every acceptance criterion has its evidence in `review.md` (sections 10 and 11), and the spec's status is `Done`. Two rounds of review by a separate Claude session (sections 1–7 of `review.md`) and four cross-model rounds by Codex (section 9): a review of commit `5a3719e`, then three verification rounds of the fixes. CI passed for every reviewed commit; section 10.1 lists the runs. The spec cannot be set to `Done` until the maintainer actions in FND-006, FND-007, and FND-008 are complete.
- **Depends on:** FND-009
- **Size:** S
- **Covers:** AC-010, AC-011, AC-012
- **Deliverables:** `specs/000-foundation/review.md`
- **Done when:**
  - Someone other than the implementer, a person or a separate agent session, has recorded each acceptance criterion with its status and evidence: command, output or CI run link, and commit SHA.
  - A **Lessons** section records what to change in the process or the agent instructions for Spec 001.
  - This spec's status is set to `Done`.
