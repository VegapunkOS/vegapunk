# Architecture

This document separates three things that are easy to confuse:

1. **[Current implementation](#1-current-implementation):** what exists in the code today and is verified by tests.
2. **[Proposed architecture](#2-proposed-architecture):** decisions written as ADRs but not yet accepted, and decisions not yet made.
3. **[Future capabilities](#3-future-capabilities):** what the roadmap plans. None of it is implemented.

If this document and the code disagree, the code is right and this document has a defect.

## 1. Current implementation

Vegapunk is a single Rust binary, `vegapunk`, with no commands yet. It parses its arguments, prints help or its version, and reports invalid input with a documented exit code ([cli.md](cli.md)).

### Components

```
 process arguments ──► src/main.rs ──► cli::run ──► standard output (help, version)
                       (boundary)        │      └─► standard error (diagnostics)
                                         ▼
                              error::Status ──► process exit code
```

| File | Responsibility |
|---|---|
| `src/main.rs` | Process boundary. Passes the arguments, standard output, and standard error to `cli::run` and converts the returned `Status` into an exit code. Contains no logic. |
| `src/cli.rs` | The command-line definition (clap) and dispatch. Writes requested output and diagnostics to the writers it receives, so tests can run it in memory. |
| `src/error.rs` | `Error`, the typed error enum, and `Status`, the only definition of exit codes. |
| `src/lib.rs` | Library root. Everything except the process boundary is in the library so tests can call it directly. |

### Properties

- **No side effects:** no file access, no network access, no child processes, and no environment variables read.
- **No panics on input:** property-based tests run the binary with arbitrary argument vectors, including invalid UTF-8.
- **Plain-text output:** clap's color support is disabled, diagnostics are rendered as plain text, and control characters in echoed user input, other than newline and tab, are escaped.
- **One runtime dependency:** `clap`. Justified in [plan D-02](../specs/000-foundation/plan.md#d-02--argument-parsing-with-clap-builder-api).
- **Supply-chain policy:** `deny.toml` enforces a license allow-list, rejects known vulnerabilities and unmaintained crates, allows only crates.io as a source (path dependencies are rejected by `tests/supply_chain.rs`), and bans networking and async-runtime crates. `clippy.toml` forbids the standard library's network sockets, name resolution, and `std::process::Command`.

### Quality gates

`scripts/check` runs formatting, clippy with warnings as errors, tests, a release build, and the dependency policy. The CI workflow (`.github/workflows/ci.yml`) runs the same script on Linux x86_64 and macOS arm64, then installs the binary and runs it with an empty environment.

## 2. Proposed architecture

These decisions are recorded but not accepted. Under the [ADR lifecycle](adr/README.md#lifecycle), only the specification that introduces a proposed ADR may depend on it, and that specification cannot close until the ADR is accepted, or rejected and the specification updated so that it no longer depends on it.

| Decision | Status | Summary |
|---|---|---|
| [ADR-001](adr/001-deterministic-core.md) | Proposed | The core never calls models. Model reasoning is delegated to external agents, and the core validates their output deterministically. |
| [ADR-002](adr/002-extensions-as-external-processes.md) | Proposed | Checks, trackers, agents, and other integrations run as external processes that speak versioned protocols. There is no provider-specific code in the core. |
| [ADR-003](adr/003-exit-code-contract.md) | Proposed | Exit codes separate negative outcomes (1), usage errors (2), and runtime errors (3). Introduced and implemented by Spec 000, which cannot close until it is accepted, or rejected and Spec 000 updated. |

Decisions not yet made. Each will be settled by the increment that first needs it:

| Open decision | Needed by | Depends on |
|---|---|---|
| The repository as source of truth: what Vegapunk stores in the managed repository, in which formats, and what stays out | Project Manifest | R10 |
| Manifest and configuration format, versioning, and compatibility policy | Project Manifest, Project Configuration | R10 |
| Execution trust policy: what Vegapunk may run, with which permissions and isolation | Engineering Checks (first command that runs project tools) | R07 |
| Decision and autonomy model: which decisions a person approves and which a policy may approve | Specification and task increments, before any agent execution | R07, R08 |
| Persistence of execution state | Agent execution | R10 |
| Reusing existing systems (PlanDB, Furrow, AgentField, SWE-AF, CodeAF) instead of building | Each component that overlaps with them | R09 |

## 3. Future capabilities

The [roadmap](roadmap.md) plans these capabilities. They describe the product vision. None of them is implemented, and no code or module exists for them.

- Adaptive project inception: understanding new and existing projects.
- Specification-driven engineering: requirements, specifications, tasks, and dependencies.
- Capability profiles and engineering standards.
- Architecture contracts and fitness functions.
- Execution through external coding agents.
- Independent verification and evidence management.
- Multi-agent coordination.
- Continuous learning and harness improvement.
- Software lifecycle and operations management.
