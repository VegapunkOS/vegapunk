# Vegapunk OS

**An engineering control plane for agentic software development.** Open source, local first, and vendor agnostic.

> **Status: pre-alpha.** A `vegapunk` binary can mark a directory as a Vegapunk project and detect its technologies and layout, on top of the engineering rules the rest will be built on. None of the capabilities described below is implemented yet. See the [roadmap](docs/roadmap.md).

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
- **Not an LLM framework.** Its core never calls a model ([ADR-001](docs/adr/001-deterministic-core.md)).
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

Usage: vegapunk [COMMAND]

Commands:
  init     Make the current directory a Vegapunk project
  project  Show the project in the current directory and what Vegapunk detects
  config   Change a decision recorded in the project's manifest

Options:
  -h, --help     Print help
  -V, --version  Print version
```

In a repository, `vegapunk init` records the project in `.vegapunk/project.toml` and shows what Vegapunk detects. `vegapunk project` shows it again later, and `--json` prints it for tools:

```console
$ vegapunk init
Created .vegapunk/project.toml

Project:   vegapunk
Manifest:  .vegapunk/project.toml (schema 0)
Layout:    single, detected from Cargo.toml

Components:
  .   Rust   Cargo.toml

Detection: complete
```

When the files do not settle whether a repository is one project or a monorepo, `init` writes nothing and prints the exact command that answers the question. `vegapunk config` changes a recorded decision later, for example `vegapunk config add exclude tests/fixtures` to keep test fixtures out of detection, or `vegapunk config set layout monorepo`. See [docs/project.md](docs/project.md) for the manifest and the detection rules, and [docs/cli.md](docs/cli.md) for the commands, exit codes, and output contract.

## Documentation

| Document | Contents |
|---|---|
| [Constitution](docs/constitution.md) | The engineering principles, and how each one is verified |
| [Architecture](docs/architecture.md) | What is implemented, what is proposed, and what is planned |
| [Roadmap](docs/roadmap.md) | Increments, phases, and open research |
| [Security](docs/security.md) | Threat model, trust boundaries, and rules for future capabilities |
| [Command line](docs/cli.md) | Commands, options, reports, and exit codes |
| [Projects](docs/project.md) | The manifest format, excluded directories, and the detection rules |
| [Decisions](docs/adr/README.md) | Architecture decision records |
| [Research](docs/research/README.md) | Research reports kept as inputs to decisions |
| [Specifications](specs/) | One directory per increment: spec, plan, tasks, and review |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). To report a vulnerability, see [SECURITY.md](SECURITY.md).

## License

[Apache License 2.0](LICENSE).
