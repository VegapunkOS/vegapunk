# Architecture

This document separates three things that are easy to confuse:

1. **[Current implementation](#1-current-implementation):** what exists in the code today and is verified by tests.
2. **[Architecture decisions](#2-architecture-decisions):** decisions written as ADRs, accepted or proposed, and decisions not yet made.
3. **[Future capabilities](#3-future-capabilities):** what the roadmap plans. None of it is implemented.

If this document and the code disagree, the code is right and this document has a defect.

## 1. Current implementation

Vegapunk is a single Rust binary, `vegapunk`, with four commands ([cli.md](cli.md)). `vegapunk init` makes the current directory a Vegapunk project by creating its manifest, `.vegapunk/project.toml`. With `--interactive`, it first asks what detection cannot settle: the name, directories to exclude, and the layout. `vegapunk project` reads the manifest and reports what Vegapunk detects in the directory: technologies, components, and whether it is a monorepo, and what it discovers about the repository: version control, CI, test configuration, code-quality tools, agent instructions, and documents ([project.md](project.md)). `vegapunk doctor` says whether Vegapunk can work with the project as it is, and what is worth looking at, with advice for each check. `vegapunk config` changes one decision in the manifest: the layout, or a directory excluded from detection.

### Components

The modules follow a logical ports-and-adapters split inside one package (R10): domain modules know nothing about the filesystem or the command line, one module touches the filesystem, and the interface modules handle input and output.

```
 process arguments ──► src/main.rs ──► cli::run ──► project::{init, show, config}
 current directory     (boundary)        │              │
 standard input                          │              ├─► interview (questions ──► standard error)
                                         │              ├─► files     (filesystem: walk, read, create)
                                         │              ├─► manifest  (domain: parse, validate, render)
                                         │              ├─► detect    (domain: markers, layout rule)
                                         │              ├─► discover  (domain: repository findings)
                                         │              ├─► doctor    (domain: the doctor's checks)
                                         │              └─► report    (text and JSON) ──► standard output
                                         ▼
                              error::Status ──► process exit code; diagnostics ──► standard error
```

| File | Layer | Responsibility |
|---|---|---|
| `src/main.rs` | Boundary | Passes the arguments, the current directory, standard output, standard error, and the function that opens the interview's streams (`files::interview_streams`) to `cli::run`, and converts the returned `Status` into an exit code. Contains no logic. |
| `src/cli.rs` | Interface | The command-line definition (clap), dispatch, and escaping of arguments in diagnostics. Writes to the writers it receives, so tests can run it in memory. |
| `src/project.rs` | Application | `init`, `init_interactive`, `show`, `doctor`, and `config`: coordinate the manifest, detection, the checks, the report, and the filesystem. |
| `src/manifest.rs` | Domain | The manifest: parsing, validation, rendering, and the changes `config` makes. No I/O. |
| `src/detect.rs` | Domain | The marker table, components, workspace declarations, and the layout rule. No I/O. |
| `src/discover.rs` | Domain | The discovery markers, the head of `.git/HEAD`, and the repository's findings ([ADR-006](adr/006-discovery-reads-names.md)). No I/O. |
| `src/doctor.rs` | Domain | The checks of `vegapunk doctor`: from the manifest's state, detection, discovery's findings, and the temporary file's presence, to statuses with advice. No I/O. |
| `src/interview.rs` | Interface | The interview of `vegapunk init --interactive`: writes questions, reads bounded answers, and parses each one ([ADR-007](adr/007-questions-only-when-asked.md)). Reads and writes only the streams it receives. |
| `src/report.rs` | Interface | The report as text and JSON, the undecided-layout message, and writing requested output. |
| `src/files.rs` | Infrastructure | The only module that touches the filesystem: the bounded walk, reading the manifest, creating it, and replacing it safely. For `init --interactive` only, it also opens standard input and standard error through duplicates of their descriptors, so that their failures are reported ([ADR-007](adr/007-questions-only-when-asked.md)). |
| `src/text.rs` | Interface | Escaping of untrusted text. |
| `src/error.rs` | Interface | `Error`, the typed error enum, and `Status`, the only definition of exit codes. |
| `src/lib.rs` | | Library root. Everything except the process boundary is in the library so tests can call it directly. |

### Properties

- **Bounded input:** standard input is read only by `vegapunk init --interactive`, in lines of at most 4,096 bytes, at most three answers per question ([ADR-007](adr/007-questions-only-when-asked.md)).
- **Bounded side effects:** file access only inside the current directory. `vegapunk project` and `vegapunk doctor` change nothing; `vegapunk init` creates `.vegapunk/project.toml` and nothing else; `vegapunk config` replaces that file and nothing else ([security.md](security.md#the-managed-repository-boundary)). No network access, no child processes, and no environment variables read.
- **Deterministic:** the same tree gives the same report and the same manifest bytes, whatever order the filesystem lists entries in. Detection never guesses: when the files do not settle the layout, Vegapunk says so.
- **No panics on input:** property-based tests run the binary with arbitrary argument vectors, including invalid UTF-8, and with arbitrary manifest bytes.
- **Plain-text output:** clap's color support is disabled, diagnostics are rendered as plain text, and every control character from arguments or the repository is escaped.
- **Four runtime dependencies:** `clap`, justified in [Spec 000 plan D-02](../specs/000-foundation/plan.md#d-02--argument-parsing-with-clap-builder-api), and `serde`, `toml`, and `serde_json`, justified in [Spec 001 plan D-01](../specs/001-project-manifest/plan.md#d-01--dependencies).
- **Supply-chain policy:** `deny.toml` enforces a license allow-list, rejects known vulnerabilities and unmaintained crates, allows only crates.io as a source (path dependencies are rejected by `tests/supply_chain.rs`), and bans networking and async-runtime crates. `clippy.toml` forbids the standard library's network sockets, name resolution, and `std::process::Command`, and its file functions outside `src/files.rs`; review covers file access the lint does not list.

### Quality gates

`scripts/check` runs formatting, clippy with warnings as errors, tests, a release build, and the dependency policy. The CI workflow (`.github/workflows/ci.yml`) runs the same script on Linux x86_64 and macOS arm64, then installs the binary and runs it with an empty environment.

## 2. Architecture decisions

These decisions shape the architecture. ADR-001 to ADR-005 are accepted; ADR-006 and ADR-007 are proposed. Under the [ADR lifecycle](adr/README.md#lifecycle), a later proposed ADR may be relied on only by the specification that introduces it, until it is accepted.

| Decision | Status | Summary |
|---|---|---|
| [ADR-001](adr/001-deterministic-core.md) | Accepted | The core never calls models. Model reasoning is delegated to external agents, and the core validates their output deterministically. |
| [ADR-002](adr/002-extensions-as-external-processes.md) | Accepted | Checks, trackers, agents, and other integrations run as external processes that speak versioned protocols. There is no provider-specific code in the core. |
| [ADR-003](adr/003-exit-code-contract.md) | Accepted | Exit codes separate negative outcomes (1), usage errors (2), and runtime errors (3). Introduced and implemented by Spec 000. |
| [ADR-004](adr/004-project-manifest.md) | Accepted | `.vegapunk/project.toml`, a schema-versioned TOML manifest, records a project's decisions and only its decisions. Introduced and implemented by Spec 001. |
| [ADR-005](adr/005-manifest-updates.md) | Accepted | Vegapunk changes a manifest only through an explicit command, and only when the file is canonical. Introduced and implemented by Spec 002; amends ADR-004 rule 6 for schemas not yet released. |
| [ADR-006](adr/006-discovery-reads-names.md) | Proposed | Detection and discovery learn from names, read a file only when a specification names it and its use, and never run anything; of Git's metadata, only `.git/HEAD` is read. Introduced and implemented by Spec 003. |
| [ADR-007](adr/007-questions-only-when-asked.md) | Proposed | Vegapunk asks questions only when an option requests it, on standard error, with bounded answers validated as options are; an interview ends by running its equivalent command. Introduced and implemented by Spec 004. |

Decisions not yet made. Each will be settled by the increment that first needs it:

| Open decision | Needed by | Depends on |
|---|---|---|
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
