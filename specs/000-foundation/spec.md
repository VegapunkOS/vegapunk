# Spec 000 — Foundation

| Field | Value |
|---|---|
| Status | Done (2026-12-04); merged in [PR #1](https://github.com/VegapunkOS/vegapunk/pull/1) on 2026-12-05. See [review.md](review.md). |
| Phase | 00 — Foundation |
| Goal | Goal 001 — Foundation |
| Target release | Part of v0.1 (Project Foundation, specs 000–005; see the [roadmap](../../docs/roadmap.md#3-releases)) |
| Depends on | Nothing |
| Decisions | [ADR-001](../../docs/adr/001-deterministic-core.md), [ADR-002](../../docs/adr/002-extensions-as-external-processes.md), [ADR-003](../../docs/adr/003-exit-code-contract.md) |
| Plan | [plan.md](plan.md) |
| Tasks | [tasks.md](tasks.md) |

## 1. Goal

Establish a maintainable Rust binary and the minimum governance needed to build every later capability safely: a constitution, a security baseline, a decision record, and quality gates.

Spec 000 delivers no product feature. Its value is that every later spec starts from a baseline that is reproducible, verified, and documented.

## 2. Context

This spec implements Goal 001 (Foundation) and trims Phase 00 of the roadmap draft:

- **Moved to Spec 001 (Project Manifest):** the compatibility policy and the release pipeline. Neither is meaningful until the first persisted contract exists. Until then, installing from source with `cargo install` is enough.
- **Added:** [ADR-001](../../docs/adr/001-deterministic-core.md) (deterministic core) and [ADR-002](../../docs/adr/002-extensions-as-external-processes.md) (extensions as external processes) shape the core before any feature code exists. [ADR-003](../../docs/adr/003-exit-code-contract.md) records the exit-code contract.
- **Constitution:** principles must be verifiable, either by an automated check or by an explicit review question.

Changes made when aligning this spec with Goal 001 (2026-12-04):

- Added `docs/architecture.md` (000-DOC-09), which Goal 001 requires. It separates current implementation, proposed architecture, and future capabilities.
- Added 000-CLI-07: a failure to write output is reported, never silent.
- Typed errors and exit codes live together in `src/error.rs`, the module layout Goal 001 suggests. The plan had a separate `src/exit.rs`.
- The principles Goal 001 lists as non-negotiable are approved, which resolves Q1.

## 3. Users

| User | Need |
|---|---|
| Maintainers, including coding agents working on Vegapunk | A codebase that builds, tests, and enforces its rules automatically |
| Contributors | Can clone, build, and run every quality gate with one command |
| Automations that call the CLI | Stable, documented exit codes |

## 4. Scope

### In scope

- Vision and non-goals.
- A constitution with verifiable principles.
- A single Cargo package with a library and a binary, a pinned toolchain, and committed dependency versions.
- A minimal CLI: help, version, and handling of invalid input.
- A typed error model and an exit-code contract.
- Quality gates that run locally with one command and in CI on Linux and macOS.
- A dependency policy enforced by tooling.
- Security baseline v0: threat model, trust boundaries, and a vulnerability disclosure policy.
- A decision registry with ADR-001, ADR-002, and ADR-003 resolved.
- Context files for coding agents (`AGENTS.md`).
- Verification from a clean clone, and an independent close-out review with evidence.

### Out of scope

| Excluded | Where it belongs |
|---|---|
| Project manifest, configuration, `init`, `doctor` | Later increments ([roadmap](../../docs/roadmap.md#1-increments)) |
| Compatibility policy and release pipeline | Spec 001 (Project Manifest) |
| Machine-readable output (`--json`) | The first command that produces data |
| Reading or writing files, network access, starting processes | Later increments, under [docs/security.md](../../docs/security.md) |
| Calling models or agents, storing credentials | Excluded by ADR-001 for models; agents arrive in Phase 04 |
| Checks, trackers, extensions | Later increments, under ADR-002 |
| Signal handling and cancellation | Phase 04 (EXE-08) |
| Windows support | See open question Q4 |
| Async runtime, databases, plugins, dashboards, MCP servers, orchestration, scheduling, RAG | Not needed to meet this spec; excluded by Goal 001 |

## 5. Requirements

Every requirement ID (`000-XXX-NN`) appears in the test name or the review evidence that verifies it.

### 5.1 Command-line behavior

| ID | Requirement |
|---|---|
| 000-CLI-01 | `vegapunk --help` and `vegapunk -h` print usage to standard output and exit with the success code. |
| 000-CLI-02 | `vegapunk --version` and `vegapunk -V` print `vegapunk <version>` to standard output and exit with the success code. `<version>` is the version declared in `Cargo.toml`. |
| 000-CLI-03 | `vegapunk` with no arguments prints usage to standard error and exits with the usage-error code. |
| 000-CLI-04 | An unknown command, unknown flag, or invalid argument produces a message on standard error that names the offending input and points to `--help`. It exits with the usage-error code and writes nothing to standard output. Arguments are read from left to right: arguments after `--help` or `--version` are ignored, and invalid arguments before them are usage errors. A group of short options is read one letter at a time, so `-hx` means `-h -x`. |
| 000-CLI-05 | The binary exits only with codes defined in the exit-code contract (`docs/cli.md`). |
| 000-CLI-06 | Output contains no ANSI escape sequences, whatever the output destination or environment. Control characters other than newline and tab in echoed user input are escaped. |
| 000-CLI-07 | If writing requested output fails, the binary prints a message naming the cause to standard error and exits with the runtime-error code (3). A reader that closes the pipe early is not a failure (see 000-ROB-02). Known limitation: when standard output is not open for writing (closed, or opened read-only), output is lost silently (documented in `docs/cli.md`). |

### 5.2 Robustness and side effects

| ID | Requirement |
|---|---|
| 000-ROB-01 | No argument vector causes a panic, including empty strings, very long arguments, and invalid UTF-8 on Unix. |
| 000-ROB-02 | When the reader closes standard output early, for example `vegapunk --help \| true`, the binary stops writing and exits with the success code, without panicking or printing anything. |
| 000-ROB-03 | No Spec 000 invocation has side effects beyond writing to standard output and standard error. It does not create, modify, or delete files, does not access the network, and does not start processes. |
| 000-ROB-04 | The binary runs with an empty environment. It needs no API keys, tracker tokens, `HOME`, or `PATH`. |

### 5.3 Engineering

| ID | Requirement |
|---|---|
| 000-ENG-01 | The repository is one Cargo package with a library (`src/lib.rs`) and a binary (`src/main.rs`). The binary only passes process arguments to the library and turns the result into a process exit code. |
| 000-ENG-02 | The toolchain is pinned in `rust-toolchain.toml`. The minimum supported Rust version is declared in `Cargo.toml` (`rust-version`). The edition is 2024. `Cargo.lock` is committed. |
| 000-ENG-03 | Unsafe code is forbidden by compiler configuration. `unwrap`, `expect`, `panic!`, `todo!`, `unimplemented!`, and `dbg!` are denied outside tests by lint configuration. |
| 000-ENG-04 | One local command runs every quality gate: formatting, lints with warnings treated as errors, tests, a release build, and dependency policy checks. Every gate that resolves dependencies uses `--locked`. CI runs the same command on Linux and macOS. |
| 000-ENG-05 | Every direct dependency has a written justification in the plan or an ADR. Tooling enforces a license allow-list, rejects dependencies with known vulnerabilities or no maintenance, allows only crates.io as a source, and bans networking and async-runtime crates until an ADR allows them. |
| 000-ENG-06 | CI workflows pin third-party actions to full commit SHAs and give the workflow token read-only permissions. |

### 5.4 Governance documents

| ID | Requirement |
|---|---|
| 000-DOC-01 | `README.md` says what Vegapunk is, what it is not (non-goals), its maturity (pre-alpha), how to build from source, and its license. |
| 000-DOC-02 | `docs/constitution.md` lists the principles. Each one has a rule, a verification method (automated check or review question), and the phase from which it applies. Agnosticism uses the operational definition: no mandatory provider dependency, demonstrated by conformance tests. Principles not yet approved are marked proposed. The document explains how to amend it. |
| 000-DOC-03 | `docs/security.md` describes threat model v0. It covers assets, actors, trust boundaries (user, Vegapunk process, managed repository, external agents, extensions, network services), untrusted inputs, the current permission model, filesystem safety, secret handling, dependency risks, restrictions on executing untrusted code, and the security decisions waiting on R07. `SECURITY.md` explains how to report vulnerabilities privately. |
| 000-DOC-04 | `docs/adr/` contains the ADR process and ADR-001, ADR-002, and ADR-003, each `Accepted` or `Rejected` by a maintainer. |
| 000-DOC-05 | `AGENTS.md` gives coding agents the build and test commands, a map of the repository, and the working rules: specs first, no new dependency without justification, run the quality gates before finishing. `CLAUDE.md` delegates to `AGENTS.md` and does not duplicate it. |
| 000-DOC-06 | `docs/roadmap.md` is the English version of the approved roadmap, including the adjustments made in this spec, the sequence of increments, and the open research questions with what each one blocks. |
| 000-DOC-07 | `CONTRIBUTING.md` explains development setup, the quality-gate command, the spec and ADR process, and the contribution sign-off policy, or states that it is pending (see Q2). |
| 000-DOC-08 | `docs/cli.md` documents the implemented CLI behavior and the exit-code contract. |
| 000-DOC-09 | `docs/architecture.md` separates the current implementation, the proposed architecture (ADRs not yet accepted and open decisions), and future capabilities. It describes nothing as implemented that is not. |

## 6. Acceptance criteria

| ID | Scenario | Expected result | Verifies |
|---|---|---|---|
| AC-001 | Run `vegapunk --help` | Usage on standard output, exit code 0 | 000-CLI-01 |
| AC-002 | Run `vegapunk --version` | `vegapunk <Cargo.toml version>`, exit code 0 | 000-CLI-02 |
| AC-003 | Run an invalid command or flag | Understandable error on standard error that names the input, nothing on standard output, exit code 2 | 000-CLI-03, 000-CLI-04 |
| AC-004 | Build from a fresh clone | `cargo build --locked` succeeds on Linux and macOS | 000-ENG-02 |
| AC-005 | Run the quality gates | Every mandatory gate passes locally and in CI | 000-ENG-03 to 000-ENG-06 |
| AC-006 | Run without any API keys | Every Spec 000 behavior works with an empty environment | 000-ROB-04 |
| AC-007 | Run without an external tracker | Every Spec 000 behavior works without Linear, Jira, or GitHub Issues configured | 000-ROB-04 |
| AC-008 | Pass unexpected arguments | No panic, an exit code from the contract, and the working directory unchanged | 000-ROB-01 to 000-ROB-03, 000-CLI-05 |
| AC-009 | Install from source | `cargo install --locked --path .` produces a `vegapunk` binary that passes AC-001 and AC-002 | 000-ENG-02 |
| AC-010 | Audit the documentation | Every principle has a rule, a verification method, and an applicability phase, and every automated verification runs in the quality gates. The architecture document describes only implemented behavior as current | 000-DOC-02, 000-DOC-09 |
| AC-011 | Audit the decisions | ADR-001, ADR-002, and ADR-003 are `Accepted` or `Rejected`. If one is rejected, this spec is updated before closing | 000-DOC-04 |
| AC-012 | Close-out review | `specs/000-foundation/review.md` records, for each acceptance criterion, its status and evidence (command, output or CI run, commit SHA). The review is done by someone other than the implementer: a person or a separate agent session | All |
| AC-013 | Output cannot be written (full disk, closed pipe) | Full disk: message on standard error, exit code 3. Closed pipe: no message, exit code 0. Never a panic | 000-CLI-07, 000-ROB-02 |

## 7. Edge cases

- Invalid UTF-8 in arguments on Unix is a usage error, not a panic.
- Empty-string arguments and arguments of about 100 KB are handled like any other invalid input.
- A reader that closes the pipe early (`| head -1`, `| true`) produces no panic message.
- The binary runs correctly when the working directory is read-only.
- The binary runs correctly with no environment variables at all.
- The CLI defines no subcommands yet. Every invocation that does not reach `--help` or `--version` is a usage error.
- `vegapunk --` with nothing after the separator behaves like no arguments.
- Arguments after `--help` or `--version` are ignored; invalid arguments before them are usage errors. This includes the rest of a short-option group: `-hx` and `-h=1` print help, and `-xh` is a usage error.
- Control characters in arguments, such as ESC, are escaped when echoed in a diagnostic.

## 8. Open questions

| ID | Question | Recommendation | Blocks |
|---|---|---|---|
| Q1 | Which proposed principles are approved? | **Resolved (2026-12-04):** Goal 001 lists eleven non-negotiable principles; they are approved. Composability is not in that list and was dropped. Traceability, the repository as source of truth, and never relaxing acceptance criteria stay proposed. | — |
| Q2 | How should contributions be signed off: a Developer Certificate of Origin (DCO), a Contributor License Agreement (CLA), or neither? Who owns the copyright: a person, Wingsoft, or "The Vegapunk Authors"? | **Open.** Decide before the first external contribution. A CLA keeps relicensing options open, for example for commercial offerings. A DCO has less friction. This is a business decision for the project owner. | Merging external contributions; not this spec |
| Q3 | Has "Vegapunk" been checked for trademark conflicts? The name comes from a character in an existing franchise. | Run a trademark search in the software classes before investing further in branding: domains, logo, package names. | Nothing in this spec; branding work |
| Q4 | Which platforms are supported? | **Confirmed (2026-12-04, under the maintainer's delegation):** tier 1 is Linux x86_64 and macOS arm64, both covered by the CI workflow. Windows is unsupported until R07 and R10 settle process isolation, which is platform-specific. | — |

## 9. Definition of done

- Every acceptance criterion passes, with evidence recorded in `review.md`.
- The project builds and runs from a clean clone, passes its quality gates, and documents its security boundaries.
- No AI provider, agent, or tracker is required.
- Q1 is answered and Q4 is confirmed or changed. Q2 must be answered before the first external contribution is merged. Q3 may remain open.
