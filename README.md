# Vegapunk OS

**An engineering control plane for agentic software development.** Open source, local first, and vendor agnostic.

[![CI](https://github.com/VegapunkOS/vegapunk/actions/workflows/ci.yml/badge.svg)](https://github.com/VegapunkOS/vegapunk/actions/workflows/ci.yml)

> **Status: pre-alpha.** Today the `vegapunk` binary records a project, detects its technologies and layout, discovers what the repository has around its code, and changes the decisions it records, on top of the engineering rules the rest will be built on. The capabilities in [What Vegapunk is](#what-vegapunk-is) are the goal, not yet the product. Nothing has been released, and commands and the manifest format may still change. See the [roadmap](docs/roadmap.md).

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

## What works today

| Command | What it does |
|---|---|
| `vegapunk init` | Records the project in `.vegapunk/project.toml` and shows what Vegapunk detects; with `--interactive`, first asks what the files leave open |
| `vegapunk project` | Shows the project and its repository again; `--json` prints it as one JSON object for tools and agents |
| `vegapunk doctor` | Checks whether Vegapunk can work with the project and what is worth looking at; exit code 1 when something must be fixed |
| `vegapunk config` | Changes a recorded decision: the layout, or the directories detection skips |

Vegapunk detects about 30 technologies, and whether a repository is one project or a monorepo, from file names and workspace declarations. It also discovers what the repository has around its code: version control and the current branch, CI, test configuration, code-quality tools, instructions for coding agents, and documents such as the README, the license, and architecture decision records. When the files do not settle a question, it never guesses: it writes nothing and prints the exact commands that answer it.

```console
$ vegapunk init
error: cannot tell whether this directory is one project or a monorepo
Projects were found in more than one directory, and no workspace file declares them:
  .                       Node.js   package.json
  tests/fixtures/legacy   Rust      tests/fixtures/legacy/Cargo.toml
Answer with one of:
  vegapunk init --layout monorepo
  vegapunk init --layout single
Or exclude directories that are not part of the project, such as test fixtures:
  vegapunk init --exclude <directory>
By their names, these may be examples or test fixtures: tests/fixtures/legacy
Or answer one question at a time:
  vegapunk init --interactive

$ vegapunk init --exclude tests/fixtures
Created .vegapunk/project.toml

Project:   acme
Manifest:  .vegapunk/project.toml (schema 0)
Layout:    single, detected from package.json
Excluded:  "tests/fixtures"

Components:
  .   Node.js   package.json

Repository:
  Version control      Git, branch main   .git
  CI                   GitHub Actions     .github/workflows/ci.yml
  Documents            License            LICENSE
                       README             README.md
  Not found:           test configuration, code quality, agent instructions

Detection: complete
```

The manifest records decisions only, never what Vegapunk can detect again, so it stays small and reviewable:

```toml
# Vegapunk project manifest. Format: docs/project.md in the Vegapunk repository.
schema = 0

[project]
name = "acme"

[detection]
exclude = ["tests/fixtures"]
```

Later, `vegapunk config` changes a decision without editing TOML, for example `vegapunk config set layout single` or `vegapunk config add exclude examples`. Running the same command again is safe:

```console
$ vegapunk config set layout single
Updated .vegapunk/project.toml: layout = "single"
$ vegapunk config set layout single
No change: layout is already "single"
```

Then `vegapunk doctor` says whether Vegapunk can work with the project as it is, and what is worth looking at. Its exit code is 1 only when something must be fixed, so CI can run it:

```console
$ vegapunk doctor
Project:   acme

Checks:
  ok        Manifest               valid, schema 0
  ok        Manifest form          in the form vegapunk writes
  ok        Temporary file         nothing at .vegapunk/project.toml.tmp
  ok        Layout                 single, detected from package.json
  ok        Recorded layout        no layout is recorded
  ok        Detection              complete
  ok        Excluded directories   1 excluded, with an effect
  ok        Version control        Git, branch main: .git
  ok        README                 README: README.md
  ok        License                License: LICENSE
  ok        CI                     GitHub Actions: .github/workflows/ci.yml
  warning   Agent instructions     none found in the project's directories, .claude, .cursor, or .github
                                   Add an AGENTS.md that tells coding agents how to build, test, and change the project, unless no coding agent works on it. The Vegapunk Agent Skill, skills/vegapunk/SKILL.md in the Vegapunk repository, teaches them to use Vegapunk.
                                   Detection does not look in excluded directories: "tests/fixtures". Put the file where it looks, or stop excluding the directory.

Result: 1 warning
```

### Answer one question at a time

`vegapunk init --interactive` asks only what the files leave open, adapting each question to the answer before it, and then runs the equivalent command, which it prints so that you can repeat it in a script. Without `--interactive`, Vegapunk never asks: agents and scripts are never left waiting for an answer.

```console
$ vegapunk init --interactive
Project name [acme]: acme
Projects were found in more than one directory, and no workspace file declares them:
     .                       Node.js   package.json
  1  tests/fixtures/legacy   Rust      tests/fixtures/legacy/Cargo.toml
Which of these directories are not part of the project, such as examples or test fixtures?
Suggested by their names: 1
Numbers separated by spaces, or nothing for none: 1
Same as: vegapunk init --name='acme' --exclude='tests/fixtures/legacy'
Created .vegapunk/project.toml
```

### Let your coding agent do it

[`skills/vegapunk/SKILL.md`](skills/vegapunk/SKILL.md) is an [Agent Skill](https://agentskills.io) that teaches a coding agent to adopt a repository with Vegapunk on your behalf: it reads the directories Vegapunk lists, proposes what to exclude and the layout with its reasons, and records only what you choose, through the same commands. Copy the `skills/vegapunk` directory into the skills directory your agent reads, such as `.claude/skills/` for Claude Code, or point your `AGENTS.md` at the file.

### What Vegapunk promises

- **It stays in the current directory.** It reads and writes nothing outside it, and never follows a symbolic link out of it.
- **It runs nothing.** It never executes code from your repository, Git included, opens no network connection, and reads no credentials.
- **It reads names, not contents.** Besides its own manifest, it reads only the root `Cargo.toml` and `package.json`, for workspaces, and `.git/HEAD`, for the branch. Agent instructions, CI configuration, documents, and Git's configuration are never read ([ADR-006](docs/adr/006-discovery-reads-names.md)).
- **It writes one file.** `init` creates `.vegapunk/project.toml`, and `config` replaces that file and no other, both through a temporary file and an atomic rename.
- **It never overwrites your edits.** If you edited the manifest by hand, `config` changes nothing and shows the edit to make yourself.
- **It is deterministic.** The same files always give the same report and the same manifest bytes.
- **Its exit codes mean something:** 0 for success, 2 for a usage error, 3 for a runtime error ([ADR-003](docs/adr/003-exit-code-contract.md)). Agents can rely on them.

[docs/cli.md](docs/cli.md) is the full command contract, and [docs/project.md](docs/project.md) has the manifest format and the detection rules.

## Build from source

Requirements: [rustup](https://rustup.rs). The pinned toolchain installs itself from `rust-toolchain.toml`.

```sh
git clone https://github.com/VegapunkOS/vegapunk.git
cd vegapunk
cargo install --locked --path .
vegapunk --version
```

`cargo install` puts the binary in `~/.cargo/bin`, which must be on your `PATH`.

Tier 1 platforms: Linux x86_64 and macOS arm64. The CI workflow tests both. Other Unix-like systems are untested, and Windows is not supported yet.

```console
$ vegapunk --help
Vegapunk OS
Engineering control plane for agentic software development

Usage: vegapunk [COMMAND]

Commands:
  init     Make the current directory a Vegapunk project
  project  Show the project in the current directory and what Vegapunk detects
  doctor   Check whether Vegapunk can work with the project, and what to look at
  config   Change a decision recorded in the project's manifest

Options:
  -h, --help     Print help
  -V, --version  Print version
```

## How Vegapunk is built

Vegapunk is built the way it will ask agents to work:

- **Specification first.** Every increment starts as a specification under [specs/](specs/), with requirements, acceptance criteria, a plan, and tasks. Every requirement has a test named after its ID.
- **Evidence over claims.** Each increment's `review.md` records the acceptance evidence, mutation testing, coverage, and reviews by a second model. A claim without evidence does not count.
- **Decisions on record.** Hard-to-reverse choices are [architecture decision records](docs/adr/README.md), and the [constitution](docs/constitution.md) lists the principles and how each one is checked.
- **Quality gates.** `scripts/check` runs formatting, Clippy with warnings as errors, every test, a release build, and a dependency policy. CI runs the same script on both tier-1 platforms. There is no `unsafe` code.
- **Security by design.** The [security baseline](docs/security.md) describes the threat model and the rules each new capability must follow.

## Roadmap

Built in small increments, each one a specification with its evidence:

| Goal | Increment | Status |
|---|---|---|
| 001 | Foundation: CLI, quality gates, security baseline, decision records | Done |
| 002 | Project Manifest, with technology and layout detection | Done |
| 003 | Project Configuration: excluded directories and `vegapunk config` | Done |
| 004 | Repository Discovery: version control, CI, tooling, agent instructions, and documents | In review ([#4](https://github.com/VegapunkOS/vegapunk/pull/4)) |
| 005 | Adaptive Project Inception: `vegapunk init --interactive`, suggested exclusions, and an Agent Skill | In review ([#5](https://github.com/VegapunkOS/vegapunk/pull/5)) |
| 006 | Project Doctor: `vegapunk doctor` | In review ([#6](https://github.com/VegapunkOS/vegapunk/pull/6)) |

Engineering standards, specifications and tasks, agent execution, and independent verification follow. The [roadmap](docs/roadmap.md) has every phase and the open research.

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
| [AGENTS.md](AGENTS.md) | Commands, repository map, and rules for coding agents working on Vegapunk |

## Contributing

See [CONTRIBUTING.md](CONTRIBUTING.md). To report a vulnerability, see [SECURITY.md](SECURITY.md).

## License

[Apache License 2.0](LICENSE).
