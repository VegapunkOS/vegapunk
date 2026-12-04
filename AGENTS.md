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
| `src/cli.rs` | Argument parsing and dispatch |
| `src/error.rs` | `Error` and `Status`, the only place exit codes are defined |
| `clippy.toml`, `deny.toml` | Lint configuration, forbidden types, and dependency policy |
| `tests/cli.rs` | Black-box tests of the binary |
| `tests/supply_chain.rs` | Dependency checks that `cargo-deny` does not make |
| `specs/NNN-slug/` | One increment: `spec.md` (what), `plan.md` (how), `tasks.md`, `review.md` |
| `docs/` | [Constitution](docs/constitution.md), [architecture](docs/architecture.md), [roadmap](docs/roadmap.md), [security](docs/security.md), [CLI contract](docs/cli.md), [ADRs](docs/adr/README.md) |

## Working rules

1. **Spec first.** Work belongs to a specification under `specs/`. Do not add behavior that no requirement asks for, and do not start the next increment unprompted.
2. **Test the requirement.** Test names start with the requirement ID they verify, for example `cli_04_...` for 000-CLI-04. Test observable behavior, not implementation details.
3. **No new dependency without a justification** in the spec's plan or an ADR. The dependency policy (`deny.toml`) is enforced in CI.
4. **No `unsafe`, and no `unwrap`, `expect`, `panic!`, `unreachable!`, indexing that can panic, or `process::exit` outside tests.** The lints enforce this.
5. **Hard-to-reverse decisions need an ADR:** public contracts, file formats, protocols, and trust boundaries. See [docs/adr/README.md](docs/adr/README.md).
6. **Respect the security rules** in [docs/security.md](docs/security.md). Vegapunk does not read files, use the network, or start processes until a specification allows it.
7. **Report honestly.** Never claim that unverified or unimplemented work is done. Cite the command and its output as evidence.
8. **Write everything in English:** code, comments, documentation, and commit messages.
