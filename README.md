# Vegapunk OS

**An engineering control plane for agentic software development.** Open source, local first, and vendor agnostic.

> **Status: pre-alpha.** Only the foundation exists: a `vegapunk` binary with `--help` and `--version`, plus the engineering rules the rest will be built on. None of the capabilities described below is implemented yet. See the [roadmap](docs/roadmap.md).

## What Vegapunk is

AI coding agents can write code, but nothing makes them respect your requirements, architecture, standards, or security policies, and nothing checks their claims independently. Vegapunk is the engineering infrastructure that does that, for the agents you already use:

- **Requirements and specifications** that turn intent into tasks with explicit acceptance criteria.
- **Engineering standards and capability profiles** that catch what agents usually forget.
- **Independent verification:** work is accepted on reproducible evidence, not on the agent's word.
- **Traceability:** who did what (a person, an agent, or a policy) and what state each item is in.
- **Progressive autonomy,** from assisted to autonomous, increased only when evidence supports it.

It runs locally, requires no specific model, agent, language, framework, or tracker, and sends no telemetry.

## What Vegapunk is not

- **Not a coding agent.** It does not write code. It works with existing agents such as Claude Code, Codex, or OpenCode.
- **Not an LLM framework.** Its core never calls a model ([ADR-001](docs/adr/001-deterministic-core.md), proposed).
- **Not a project management platform.** It can mirror work to trackers such as Linear, Jira, or GitHub Issues, but does not replace them.
- **Not a general-purpose agent orchestrator.** It coordinates software engineering work, not arbitrary agent workflows.

## Build from source

Requirements: [rustup](https://rustup.rs). The pinned toolchain installs itself from `rust-toolchain.toml`.

```sh
git clone https://github.com/VegapunkOS/vegapunk.git
cd vegapunk
cargo install --locked --path .
vegapunk --version
```

Tier 1 platforms: Linux x86_64 and macOS arm64. The CI workflow tests both. Other platforms are untested.

## Usage

```console
$ vegapunk --help
Vegapunk OS
Engineering control plane for agentic software development

Usage: vegapunk

Options:
  -h, --help     Print help
  -V, --version  Print version
```

Exit codes and output behavior are a documented contract: see [docs/cli.md](docs/cli.md).

## Documentation

| Document | Contents |
|---|---|
| [Constitution](docs/constitution.md) | The engineering principles, and how each one is verified |
| [Architecture](docs/architecture.md) | What is implemented, what is proposed, and what is planned |
| [Roadmap](docs/roadmap.md) | Increments, phases, and open research |
| [Security](docs/security.md) | Threat model, trust boundaries, and rules for future capabilities |
| [Decisions](docs/adr/README.md) | Architecture decision records |
| [Specifications](specs/) | One directory per increment: spec, plan, tasks, and review |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). To report a vulnerability, see [SECURITY.md](SECURITY.md).

## License

[Apache License 2.0](LICENSE).
