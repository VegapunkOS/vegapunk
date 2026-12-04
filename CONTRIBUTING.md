# Contributing to Vegapunk

Vegapunk is pre-alpha. The project is still setting its foundations, so please open an issue to discuss a change before you write code.

## Sign-off policy

**Not decided yet.** Whether contributions need a Developer Certificate of Origin (DCO) sign-off, a Contributor License Agreement (CLA), or neither is an open question ([Spec 000, Q2](specs/000-foundation/spec.md#8-open-questions)). Maintainers will not merge external contributions until it is decided and documented here.

## Development setup

1. Install Rust with [rustup](https://rustup.rs). The pinned toolchain, with `rustfmt` and `clippy`, installs itself from `rust-toolchain.toml` on first use.
2. Install the dependency-policy checker at the version CI uses: `cargo install --locked cargo-deny@0.22.3`.
3. Run every quality gate:

   ```sh
   scripts/check
   ```

   It runs formatting, clippy with warnings as errors, tests, a release build, and the dependency policy. Every step that resolves dependencies uses `--locked`. CI runs the same script on Linux and macOS. Without network access, use `scripts/check --offline`: every cargo command runs offline and advisories are checked against the cached database. Run `cargo fetch --locked` once while online first, so the cache holds the sources for every target. The script refuses to run with any `cargo-deny` version other than the one CI uses.

## How changes are made

- **Specifications.** Each increment of work has a directory under `specs/NNN-slug/`:
  - `spec.md`: what and why, with requirement IDs and acceptance criteria.
  - `plan.md`: how.
  - `tasks.md`: reviewable tasks.
  - `review.md`: the close-out evidence, written by someone other than the implementer.
- **Decisions.** Hard-to-reverse decisions need an ADR in `docs/adr/`, following [the ADR process](docs/adr/README.md).
- **Principles.** Every change must respect [the constitution](docs/constitution.md). Reviewers check its review questions.
- **Pull requests.** One task per pull request. A pull request must pass `scripts/check`, and tests must name the requirement they verify.
- **Dependencies.** A new dependency needs a written justification in the plan or an ADR. `deny.toml` enforces licenses, advisories, sources, and banned crates.
- **Language.** Code, comments, documentation, commit messages, and pull requests are written in English.

## Reporting security issues

Do not open public issues for vulnerabilities. See [SECURITY.md](SECURITY.md).
