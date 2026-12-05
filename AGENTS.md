# AGENTS.md

Instructions for coding agents working on Vegapunk. This file is an entry point. The linked documents are the source of truth.

## Commands

| Task | Command |
|---|---|
| Build | `cargo build --locked` |
| Test | `cargo test --locked` |
| Every quality gate (run before finishing) | `scripts/check` |
| Quality gates without network access | `scripts/check --offline` |

`scripts/check` needs `cargo-deny` at the version CI uses: `cargo install --locked cargo-deny@0.22.3`. Never weaken or skip a gate to make a change pass.

## Repository map

| Path | Contents |
|---|---|
| `src/main.rs` | Process boundary only. Put no logic here. |
| `src/lib.rs` | Library root: declares the modules |
| `src/cli.rs` | Argument parsing and dispatch |
| `src/project.rs` | What `vegapunk init`, `vegapunk project`, and `vegapunk config` do |
| `src/manifest.rs`, `src/detect.rs`, `src/discover.rs`, `src/doctor.rs` | The manifest, the detection rules, repository discovery, and the doctor's checks. No I/O. |
| `src/files.rs` | The only module that touches the filesystem. `clippy.toml` bans the standard library's file functions elsewhere, and a test keeps processes and networking out of this module. |
| `src/interview.rs` | The questions and bounded answers of `vegapunk init --interactive` ([ADR-007](docs/adr/007-questions-only-when-asked.md)). Reads and writes only the streams it is given. |
| `src/report.rs`, `src/text.rs` | The text and JSON reports, and escaping of untrusted text |
| `src/error.rs` | `Error` and `Status`, the only place exit codes are defined |
| `clippy.toml`, `deny.toml` | Lint configuration, forbidden types, and dependency policy |
| `tests/cli.rs` | Black-box tests of the binary's arguments and output |
| `tests/project.rs` | Black-box tests of `init`, `project`, and `config` in temporary directories |
| `tests/discovery.rs` | Black-box tests of repository discovery in temporary directories |
| `tests/doctor.rs` | Black-box tests of `vegapunk doctor` in temporary directories |
| `tests/interview.rs` | Black-box tests of `vegapunk init --interactive` and the suggested exclusions, with answers on standard input |
| `tests/docs.rs` | Checks that the documents match the code and the binary they describe |
| `tests/supply_chain.rs` | Dependency checks that `cargo-deny` does not make |
| `skills/vegapunk/SKILL.md` | The Agent Skill that teaches coding agents to drive Vegapunk in a managed repository. Every command in it must parse (`agt_01_skill_front_matter_and_commands`). |
| `specs/NNN-slug/` | One increment: `spec.md` (what), `plan.md` (how), `tasks.md`, `review.md` |
| `docs/` | [Constitution](docs/constitution.md), [architecture](docs/architecture.md), [roadmap](docs/roadmap.md), [security](docs/security.md), [CLI contract](docs/cli.md), [projects and detection](docs/project.md), [ADRs](docs/adr/README.md), [research reports](docs/research/README.md) (inputs, not decisions) |

## Working rules

1. **Spec first.** Work belongs to a specification under `specs/`. Do not add behavior that no requirement asks for, and do not start the next increment unprompted.
2. **Test the requirement.** Test names start with the requirement ID they verify, for example `cli_04_...` for 000-CLI-04. Test observable behavior, not implementation details.
3. **No new dependency without a justification** in the spec's plan or an ADR. The dependency policy (`deny.toml`) is enforced in CI.
4. **No `unsafe`, and no `unwrap`, `expect`, `panic!`, `unreachable!`, indexing that can panic, or `process::exit` outside tests.** The lints enforce this.
5. **Hard-to-reverse decisions need an ADR:** public contracts, file formats, protocols, and trust boundaries. See [docs/adr/README.md](docs/adr/README.md).
6. **Respect the security rules** in [docs/security.md](docs/security.md). Vegapunk touches files only through `src/files.rs` and only inside the current directory, and it does not use the network or start processes until a specification allows it. Detection and discovery read only what [ADR-006](docs/adr/006-discovery-reads-names.md) allows. Vegapunk reads standard input and asks questions only when an option such as `--interactive` requests it ([ADR-007](docs/adr/007-questions-only-when-asked.md)).
7. **Report honestly.** Never claim that unverified or unimplemented work is done. Cite the command and its output as evidence.
8. **Write everything in English:** code, comments, documentation, and commit messages.
