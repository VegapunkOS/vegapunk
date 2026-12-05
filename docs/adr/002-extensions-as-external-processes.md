# ADR-002: Extensions run as external processes that speak a versioned protocol

- **Status:** Accepted (2026-12-04)
- **Date:** 2026-12-03
- **Deciders:** Vegapunk maintainers
- **Related:** [Spec 000](../../specs/000-foundation/spec.md), [ADR-001](001-deterministic-core.md), roadmap items STD-06 (Check Interface), SPC-09 (Tracker Interface), EXE-01 (Agent Interface), ECO-01–03, research tracks R07 (Security & Governance) and R09 (State of the Market)

## Context

Vegapunk must work with software it does not control:

- **Checks:** linters, test runners, auditors, accessibility and SEO scanners (Phase 02).
- **Trackers:** Linear, Jira, GitHub Issues (Phase 03).
- **Coding agents:** Claude Code, Codex, OpenCode, and others (Phase 04).
- **Deployment targets:** later phases.

The roadmap's ecosystem goal is that third parties can add integrations without modifying the Rust core. The first integration point arrives early: the check interface of the Engineering Checks increment (see [docs/roadmap.md](../roadmap.md)). Without an early decision, the first integrations will be compiled into the core and will have to be extracted later.

The constraints come from the principles:

- **Agnosticism:** extension authors can use any language.
- **Security by design:** extensions are untrusted code.
- **Local first and simplicity.**
- **Memory safety:** no `unsafe` code without justification.

Rust also has no stable ABI.

## Considered options

1. **Compiled-in adapters:** Rust traits implemented inside the core crate.
2. **Dynamic libraries** loaded at runtime through a C ABI.
3. **WebAssembly components** run in an embedded runtime.
4. **External processes** that speak a versioned protocol over standard input and output, plus exit codes.
5. **MCP** as the universal extension protocol.

| Criterion | 1. Compiled-in | 2. Dynamic libs | 3. WebAssembly | 4. Processes | 5. MCP |
|---|---|---|---|---|---|
| Authors can use any language | No, Rust only | Partly, through a C ABI | Yes | Yes | Yes |
| No core change per integration | No | Yes | Yes | Yes | Yes |
| Isolation from the core | None, same process | None, same process | Strong sandbox | OS process boundary | OS process boundary |
| Can run host tools such as `npm` or `pytest` | Yes | Yes | No, WASI cannot spawn processes | Yes | Yes |
| Existing tools work without a wrapper | No | No | No | Yes, at the exit-code level | No |
| Cost to the core | Low | Requires `unsafe`, platform-specific | Heavy runtime dependency | Low | Session protocol designed for model–tool interaction |

MCP standardizes how a model calls tools, but it does not define what a check result or a tracker issue is. Vegapunk would still need a mapping for every MCP server. MCP can be used inside an adapter, or offered later as a bridge, but it is not the right core contract.

## Decision

**Option 4: every extension runs as an external process that speaks an explicitly versioned protocol.**

The decision implies these rules:

1. The core contains no provider-specific code. Checks, trackers, agents, and future extension kinds are integrated only through external processes.
2. Adapters shipped with Vegapunk use the same protocol as third-party adapters, with no privileged internal path. The same conformance tests cover both (ECO-03).
3. Where an open and widely adopted protocol already exists for an extension kind, Vegapunk adopts it instead of inventing one. Candidates are the Agent Client Protocol (ACP) for coding agents, and SARIF and JUnit XML as result formats for checks. Each adoption is confirmed by R09 and recorded in the spec that introduces the extension kind.
4. The minimum conformance level for a check is a command and its exit code, so existing tools work without wrappers. Richer levels add structured results. The specification that introduces checks defines the levels.
5. Every protocol carries an explicit version. Vegapunk rejects unsupported versions with an actionable error and never guesses compatibility.
6. Extensions are declared explicitly in project configuration. Vegapunk never discovers and executes binaries on its own, for example by scanning `PATH` for `vegapunk-*`.
7. Extension output is untrusted input. It is bounded in size and time and validated before use. Extensions get least privilege by default: only the environment, files, and credentials they are explicitly granted. R07 defines the exact execution policy, and Vegapunk does not execute extensions or project commands before that policy exists.

## Consequences

### What gets easier

- Extensions can be written in any language and added without recompiling Vegapunk.
- The core stays small and provider-neutral.
- Existing tools integrate immediately at the exit-code level.
- The OS process boundary allows real isolation through OS sandboxing mechanisms, as defined by R07.
- One conformance suite verifies built-in and third-party adapters alike, which turns "agnostic" into something testable.

### What gets harder

- Each invocation starts a process. This is acceptable for checks and agents that run for seconds or longer, but fine-grained calls may need batching.
- Protocol design, versioning, and conformance testing become a core responsibility.
- Cross-platform process management (timeouts, killing process trees, signal handling) is not trivial, especially on Windows.
- Distributing extensions is initially left to users. A registry is a later concern (ECO-02).
- Errors crossing the process boundary need care: capturing stderr, bounding it, and redacting secrets before logging it.

## Confidence

**High** that the OS process is the right extension boundary. Tools with long-lived ecosystems have converged on it: Git and Cargo subcommands, the Language Server Protocol, Terraform providers, MCP, and ACP.

**Medium** on protocol details, such as JSON Lines versus JSON-RPC and how messages are framed. Those are decided per extension kind in the specifications that introduce them: checks, trackers, and agents, in roadmap order.

Revisit this decision with a new ADR if:

- Measured per-invocation overhead dominates a real workflow.
- WebAssembly gains process and sandbox capabilities that make it clearly better for some extension kind. It would be added alongside processes, not instead of them.
