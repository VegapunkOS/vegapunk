# Spec 000 — Technical Plan

This plan describes how to meet [spec.md](spec.md). It records only the decisions this spec needs. Decisions that are hard to reverse live in [ADRs](../../docs/adr/README.md).

## 1. Prerequisites

- Install Rust through `rustup`. The pinned toolchain is installed automatically from `rust-toolchain.toml`.
- Install `cargo-deny` at the version CI uses, to run the dependency policy gate locally: `cargo install --locked cargo-deny@0.22.3`.

## 2. Repository layout after Spec 000

```
vegapunk/
├── Cargo.toml              # package, lints, dependencies
├── Cargo.lock              # committed
├── rust-toolchain.toml     # pinned toolchain + rustfmt, clippy
├── clippy.toml             # test-only lint relaxations
├── deny.toml               # dependency policy (cargo-deny)
├── README.md
├── LICENSE                 # Apache-2.0 (already present)
├── SECURITY.md
├── CONTRIBUTING.md
├── AGENTS.md
├── CLAUDE.md               # one line: delegates to AGENTS.md
├── scripts/
│   └── check               # the single quality-gate command
├── src/
│   ├── main.rs             # process boundary only
│   ├── lib.rs
│   ├── cli.rs              # clap definition and dispatch
│   └── error.rs            # typed errors and the exit-code contract
├── tests/
│   └── cli.rs              # black-box CLI tests
├── docs/
│   ├── constitution.md
│   ├── architecture.md     # current vs. proposed vs. future
│   ├── roadmap.md
│   ├── security.md
│   ├── cli.md              # exit-code contract
│   └── adr/
├── specs/
│   └── 000-foundation/
│       ├── spec.md
│       ├── plan.md
│       ├── tasks.md
│       └── review.md       # written at close-out
└── .github/
    └── workflows/
        └── ci.yml
```

`docs/architecture.md` is required by Goal 001. To avoid speculation, it labels every statement as current implementation, proposed architecture, or future capability. There is no `docs/research/`, because the research record lives outside the repository.

## 3. Technical decisions

### D-01 · One package with a library and a binary

- **Choice:** a single Cargo package. `src/main.rs` contains only the process boundary. Everything else lives in the library so tests can call it directly. *(000-ENG-01)*
- **Rejected:** a Cargo workspace. There is no second crate with an independent consumer yet.
- **Revisit when:** a component needs to be published or consumed separately, for example an SDK for extension authors under ADR-002.

### D-02 · Argument parsing with `clap` (builder API)

- **Choice:** `clap` with its builder API and these features only: `std`, `help`, `usage`, and `suggestions`, which also enables `error-context`. It provides help and version output, error messages that name the offending input and suggest corrections, and invalid UTF-8 handling. *(000-CLI-01 to 000-CLI-04)*
- **No color:** the `color` feature is disabled, and diagnostics are rendered to plain strings before they are written. Control characters echoed from user input are escaped (`escape_controls` in `src/error.rs`). Output therefore never contains ANSI escape sequences, even when `CLICOLOR_FORCE` is set. The escaping is what the tests pin: the property test feeds ESC bytes and asserts that no ESC reaches either stream. *(000-CLI-06)*
- **Builder, not derive:** with no commands yet, the builder needs five lines. The derive API would add `syn` and other procedural-macro crates to the build. Revisit when the first command with arguments arrives.
- **Rejected:** `lexopt` and `pico-args`. They are smaller, but help text and suggestions would have to be written and maintained by hand.
- **Rejected:** `argh`. Its conventions differ from common Unix CLI practice.
- **Accepted cost:** about 5 runtime crates (`clap`, `clap_builder`, `clap_lex`, `anstyle`, `strsim`).

### D-03 · Error model and exit codes

- **Exit codes:** `src/error.rs` defines `enum Status`, which maps to `std::process::ExitCode`. It is the only place where exit codes are defined. *(000-CLI-05, [ADR-003](../../docs/adr/003-exit-code-contract.md))*
- **Errors:** `vegapunk::Error` has two variants. `Usage` wraps a clap parse error. `Output` wraps the I/O error from writing requested output. Each variant maps to a `Status`. `Display` renders the complete diagnostic, and `source()` exposes the underlying error. *(000-CLI-04, 000-CLI-07)*
- **Output failures:** a broken pipe means the reader stopped reading, so it ends with `Success` and no message. Any other write or flush failure ends with `Runtime` and `error: could not write output: <cause>` on standard error. If standard error itself cannot be written, the exit code is the only report left. *(000-CLI-07, 000-ROB-02)*
- **Deferred:** `thiserror` and `miette`, which pay off once configuration diagnostics exist.

Exit-code contract, documented in `docs/cli.md`:

| Code | Name | Meaning | Emitted in Spec 000 |
|---|---|---|---|
| 0 | Success | The command did what was asked. | Yes |
| 1 | Negative outcome | The command ran correctly but the result is negative, for example a check failed. | No, reserved |
| 2 | Usage error | Invalid command, flag, or argument. The caller must change the invocation, so retrying will not help. | Yes |
| 3 | Runtime error | Vegapunk could not complete the operation: I/O, invalid configuration, or environment. Retrying may help. | Yes, when output cannot be written |
| 101 | Panic | Rust's default exit code for a panic. Always a defect, never part of normal operation. | Must never happen |

Codes 4–63 are reserved for future meanings, which must be documented before they are used.

**Rationale:** splitting codes 1, 2, and 3 lets automations tell "the project has problems" apart from "you called Vegapunk wrongly" and "Vegapunk could not run". ESLint and Ruff separate 1 from 2 but put usage and runtime failures together under 2. Code 2 is clap's default for usage errors. See [ADR-003](../../docs/adr/003-exit-code-contract.md).

**Process boundary.** `main` locks standard output and standard error and passes them, with the arguments, to `cli::run`. Because the library receives writers instead of using global streams, unit tests can run it in memory and simulate write failures.

```rust
// src/main.rs
fn main() -> std::process::ExitCode {
    let mut stdout = std::io::stdout().lock();
    let mut stderr = std::io::stderr().lock();
    vegapunk::cli::run(std::env::args_os(), &mut stdout, &mut stderr).into()
}
```

`cli::run` calls `try_get_matches_from` and maps the clap error kinds:

- For `DisplayHelp` and `DisplayVersion`, it writes the rendered text to standard output and returns `Success`.
- Every other kind becomes `Error::Usage`, which `run` writes to standard error before returning `Usage`.

The CLI sets `arg_required_else_help(true)` and a fixed binary name, `vegapunk`, so output does not depend on how the binary was invoked. A successful parse cannot happen while no commands exist. Mutation testing confirmed it: `vegapunk --` is rejected by clap itself. That branch still returns a usage error, so a future change cannot turn it into a silent success. *(000-CLI-03)*

### D-04 · Lints

`Cargo.toml` configures lints so the constitution's rules are enforced by the compiler: *(000-ENG-03)*

```toml
[lints.rust]
unsafe_code = "forbid"

[lints.clippy]
unwrap_used = "deny"
expect_used = "deny"
panic = "deny"
panic_in_result_fn = "deny"
todo = "deny"
unimplemented = "deny"
unreachable = "deny"
indexing_slicing = "deny"
exit = "deny"
dbg_macro = "deny"
```

`panic_in_result_fn`, `unreachable`, `indexing_slicing`, and `exit` were added after the independent review, which used lint probes to show these gaps. Some checks remain review-only:

- `assert!` outside functions that return `Result`,
- constructing `ExitCode` outside `src/error.rs`,
- file access through `std::fs`.

`clippy.toml` sets `allow-unwrap-in-tests = true` and `allow-expect-in-tests = true`. It also lists:

- `disallowed-types`: `std::net::TcpListener`, `TcpStream`, and `UdpSocket`; the Unix-domain sockets in `std::os::unix::net`; and `std::process::Command`.
- `disallowed-methods`: `std::process::abort` and `std::net::ToSocketAddrs::to_socket_addrs` (name resolution).

Together they catch the direct uses of the standard library's networking and process APIs. They are a guard, not a proof: an indirect path that no lint names would still need review. The black-box tests opt out of the `Command` ban, because they start the binary under test. In CI, `-D warnings` turns every other warning into an error.

### D-05 · Testing

| Layer | Tool | Covers |
|---|---|---|
| Black-box CLI | `std::process::Command` with `CARGO_BIN_EXE_vegapunk` | 000-CLI-01 to 000-CLI-07, 000-ROB-01, 000-ROB-02, 000-ROB-04 |
| Property-based | `proptest` (dev) | 000-ROB-01, 000-ROB-03, 000-CLI-05: 256 arbitrary argument vectors, including invalid UTF-8 on Unix. Each run asserts exit code 0 or 2, no panic message, and an unchanged working directory. |
| Working-directory isolation | `tempfile` (dev) | Each property-test case runs the binary in a fresh temporary directory and checks that it is still empty afterwards. |
| Library units | `#[test]` | `Status` values, `Error` mapping and messages, and output failures simulated with failing writers |

Every black-box test runs with an empty environment (`env_clear`). `assert_cmd` and `predicates` were considered and dropped: the standard library and Cargo's `CARGO_BIN_EXE_<name>` variable are enough.

The write-failure test against `/dev/full` runs on Linux only, because macOS has no `/dev/full`. On macOS, the unit tests with failing writers cover the same path.

**Traceability:** every test name contains the ID of the requirement it covers, for example `cli_01_help_prints_usage_and_exits_zero`. This makes it easy to find which tests cover which requirement now, and automates traceability later (SPC-10).

**Closed-pipe test:** spawns the binary with a piped standard output and closes the reading end at once. It asserts exit code 0 and an empty standard error. Whether the write happens before or after the reader closes varies between runs, but both orderings must pass, so the test cannot fail spuriously. A unit test covers the broken-pipe path deterministically.

### D-06 · One quality-gate command

- **Choice:** `scripts/check` (POSIX `sh`, `set -eu`) runs, in order:
  1. `cargo fmt --all -- --check`
  2. `cargo clippy --all-targets --all-features --locked -- -D warnings`
  3. `cargo test --all-features --locked`
  4. `cargo build --release --locked`
  5. `cargo deny --locked check`
- **CI:** CI runs `scripts/check` with the same pinned toolchain and `cargo-deny` version, so local runs and CI runs check the same things. CI then adds an installation check (D-07). *(000-ENG-04)*
- **Rejected:** `just` and `make`. They add a tool contributors must install.
- **Rejected:** `cargo xtask`. It requires a workspace (see D-01).
- **Offline use:** `scripts/check --offline` sets `CARGO_NET_OFFLINE=true` for every cargo command and runs `cargo deny --offline`, which uses the cached advisory database. This keeps the local-first principle; CI always fetches.
- **Fail closed:** if `cargo-deny` is not installed, the script fails with an actionable message instead of skipping the gate.
- **Relation to Goal 001:** Goal 001 lists four mandatory gates: fmt, clippy, test, and release build. The dependency policy is a fifth gate, kept from this spec because it enforces 000-ENG-05.

### D-07 · CI

- GitHub Actions, triggered on pull requests and pushes to `main`.
- Matrix: `ubuntu-latest` (x86_64) and `macos-latest` (arm64) (Q4).
- `permissions: contents: read`, and checkout with `persist-credentials: false`. Every third-party action is pinned to a full commit SHA, with a version comment. *(000-ENG-06)*
  - `actions/checkout` v7.0.1, `3d3c42e5aac5ba805825da76410c181273ba90b1`
  - `taiki-e/install-action` v2.90.13, `b581dad4aab2de49d9f6c9a8dfadeeef765c8960`, which installs `cargo-deny` 0.22.3 from a checksummed prebuilt binary.
- `rustup toolchain install` installs the version pinned in `rust-toolchain.toml`. The runners already have rustup.
- After `scripts/check`, the same job runs `cargo install --locked --path .` into a temporary root, then runs the installed binary under `env -i` with `--version` and `--help`. This verifies AC-009 and AC-006 against the installed binary.
- No dependency caching yet. The build takes seconds.
- **Repository settings (manual, by a maintainer):** branch protection on `main` requiring CI, secret scanning with push protection, and private vulnerability reporting.

### D-08 · Dependency policy (`deny.toml`)

*(000-ENG-05)*

- **Licenses:** allow-list of MIT, Apache-2.0, Apache-2.0 WITH LLVM-exception, BSD-2-Clause, BSD-3-Clause, ISC, Unicode-3.0, and Zlib. Any other license requires an ADR.
- **Advisories:** known vulnerabilities, unsound crates, unmaintained crates anywhere in the graph, and yanked versions fail the gate.
- **Sources:** crates.io only. `cargo-deny` rejects other registries and Git dependencies. It does not check path dependencies, which can point anywhere on disk, so `tests/supply_chain.rs` asks Cargo for the whole graph (`cargo tree` over every workspace member, all features, and all targets, with normal, build, and dev dependencies) and fails on any package that shows a source other than crates.io, except Vegapunk itself, identified by name, version, and path. Adding a workspace member fails the test until the exemption is extended deliberately. Not covered: source replacement in a `.cargo/config.toml` (see `review.md`, section 9.6).
- **Bans:** networking and async-runtime crates are denied: `tokio`, `async-std`, `smol`, `hyper`, `reqwest`, `ureq`, `isahc`, `curl`. Adding one of these crates becomes a deliberate decision. The standard library's own sockets, name resolution, and `std::process` are covered by `clippy.toml` (D-04), and file access through `std::fs` by review. Lifting a ban requires an ADR. Verified once: adding `ureq` to a scratch copy made `cargo deny check bans` fail.

Dependencies introduced by this spec:

| Crate | Kind | Justification |
|---|---|---|
| `clap` 4.6 (builder; `std`, `help`, `usage`, `error-context`, `suggestions`) | runtime | D-02 |
| `proptest` 1.12 (`std` only) | dev | Robustness against arbitrary input, with shrinking of failing cases (D-05) |
| `tempfile` 3.27 | dev | Fresh, automatically removed working directories for side-effect checks (D-05) |

Dev dependencies are never part of the shipped binary.

### D-09 · Toolchain, MSRV, and edition

- `rust-toolchain.toml` pins 1.100.1, the latest stable release when FND-003 started, with the `rustfmt` and `clippy` components and the minimal profile. *(000-ENG-02)*
- `rust-version` in `Cargo.toml` equals the pinned version. Vegapunk ships a binary, not a library, so supporting older compilers adds nothing before v1.0.
- Edition 2024.
- Toolchain upgrades are ordinary pull requests that must pass the quality gates.

### D-10 · Version number

`0.1.0-dev` until v0.1 (Project Foundation) is released. Goal 001's example output shows `0.1.0`; that number is reserved for the first release, which Foundation alone is not. `--version` prints `vegapunk 0.1.0-dev`. It contains no commit hash or timestamp, so builds stay reproducible.

### D-11 · Platforms

Tier 1 is Linux x86_64 and macOS arm64, both covered by the CI workflow. Everything else is untested. See Q4.

## 4. Requirement coverage

| Requirement | Verified by |
|---|---|
| 000-CLI-01 to 000-CLI-07 | `tests/cli.rs`; unit tests in `src/cli.rs` and `src/error.rs` |
| 000-ROB-01, 000-ROB-03 | `proptest` tests in a temporary directory; `deny.toml` bans; review of `src/` |
| 000-ROB-02 | Closed-pipe black-box test; broken-pipe unit test |
| 000-ROB-04 | Tests run with `env_clear()`; CI install job with `env -i` |
| 000-ENG-01 | Review: `main.rs` contains only the process boundary (three statements, no logic) |
| 000-ENG-02 | Files present; CI clean build with `--locked` |
| 000-ENG-03 | `[lints]` and `clippy.toml`; the clippy gate |
| 000-ENG-04 | `scripts/check`; CI runs it, then an installation check |
| 000-ENG-05 | `cargo deny check`; the dependency table above |
| 000-ENG-06 | Review of `.github/workflows/ci.yml` |
| 000-DOC-01 to 000-DOC-09 | Review against each requirement's checklist in `review.md` |

## 5. Risks

| Risk | Mitigation |
|---|---|
| The constitution becomes decorative | AC-010: every automated verification must exist in the quality gates before the spec closes. |
| Documentation crowds out the code | Every document has an owner requirement. Anything without one stays out. |
| The macOS CI runner is slow or flaky | Run the full suite on Linux. If flakiness appears, run macOS on pushes to `main` only. |
| `cargo-deny` needs network access for advisories | `scripts/check --offline` (D-06). |
| `clap` behavior changes between versions | `Cargo.lock` is committed. Black-box tests pin the observable behavior, not clap internals. |
| Later specs inherit the network and async bans as a blocker | This is intended. Lifting a ban is a deliberate ADR, not a side effect of adding a dependency. |
