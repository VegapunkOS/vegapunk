# Security Baseline v0

This is Vegapunk's initial threat model. It describes the system as implemented today and sets the rules that later capabilities must follow. Research track R07 (Security & Governance) will replace the provisional parts. Until then, anything that depends on R07 stays unimplemented.

To report a vulnerability, see [SECURITY.md](../SECURITY.md).

## 1. What Vegapunk can do today

The `vegapunk` binary reads its command-line arguments and writes to standard output and standard error. Since [Spec 001](../specs/001-project-manifest/spec.md), it also works with files inside the current directory, and only there:

- `vegapunk project` and `vegapunk init` list the names of the entries below the current directory, without following symbolic links, and read at most three files: `.vegapunk/project.toml`, and the root `Cargo.toml` and `package.json`.
- `vegapunk init` creates the directory `.vegapunk` and the file `.vegapunk/project.toml`, and nothing else.
- Since [Spec 002](../specs/002-project-configuration/spec.md), `vegapunk config` replaces `.vegapunk/project.toml`, and no other file, through a temporary file `.vegapunk/project.toml.tmp` that it creates and renames. It reads the manifest but no other file.

It does not:

- read or write files outside the current directory,
- open network connections,
- start processes,
- read environment variables or credentials.

Tests check that commands leave the directory unchanged, except for what `init` creates and the manifest `config` replaces. Clippy rejects the standard library's network sockets, name resolution, and `std::process::Command`, and the standard library's file access everywhere except `src/files.rs`. The dependency policy blocks networking and async-runtime crates. The lint covers the file-access entry points listed in `clippy.toml`; review covers the rest.

## 2. Assets

| Asset | Why it matters |
|---|---|
| The user's source code and repositories | Vegapunk will read and change them. Corruption or leakage is the main harm. |
| Credentials: API keys, tracker tokens, SSH keys, cloud credentials | Agents and tools need them. Vegapunk should never hold model credentials ([ADR-001](adr/001-deterministic-core.md)). |
| Vegapunk's records: specifications, decisions, evidence | They are the basis for accepting work. Tampering makes the evidence worthless. |
| The user's machine and CI runners | Running untrusted code there can compromise everything else. |
| Vegapunk's own supply chain: source, dependencies, CI | A compromised dependency or workflow runs with the user's permissions. |

## 3. Actors

| Actor | Trust |
|---|---|
| The user running Vegapunk | Trusted. Vegapunk acts on their behalf and with their permissions. |
| Maintainers and contributors | Trusted for merged code, after review and quality gates. Contributions are untrusted until then. |
| External coding agents | Untrusted. They produce probabilistic output and may be manipulated through prompt injection. |
| Extensions: checks, tracker adapters, agent adapters | Untrusted code, even when shipped with Vegapunk ([ADR-002](adr/002-extensions-as-external-processes.md)). |
| Managed repositories | Untrusted content. A repository may contain malicious files, scripts, or instructions aimed at agents. |
| Network services: trackers, registries, model providers | Untrusted responses. Availability is not guaranteed. |
| Dependency authors | Partially trusted, limited by the dependency policy (section 7). |

## 4. Trust boundaries

| Boundary | Untrusted input crossing it | Status today |
|---|---|---|
| User → Vegapunk process | Command-line arguments | Implemented: every argument vector is handled without panicking (property-based tests). Control characters echoed in diagnostics are escaped, so arguments cannot inject terminal escape sequences. |
| Vegapunk → managed repository | File contents, file names, symbolic links, Git metadata | Crossed by Spec 001, for file names and three files; Git metadata is not read. Controls in [the next section](#the-managed-repository-boundary). |
| Vegapunk → external agents | Agent output, claimed results, changed files | Not crossed. Agent execution is planned for Phase 04. |
| Vegapunk → extensions | Extension output, exit codes, resource usage | Not crossed. Extensions are planned under ADR-002. |
| Vegapunk → network services | Responses from trackers and registries | Not crossed. Networking crates and the standard library's sockets and name resolution are banned. |
| Vegapunk → its own dependencies | Code from crates.io | Crossed at build time. Controlled by the dependency policy. |

### The managed-repository boundary

Specs 001 and 002 meet the filesystem rules of section 5 as follows:

| Rule | Control |
|---|---|
| Operate only inside the project's root | Every path is built from the current directory and names returned by listing it. Symbolic links are never followed during detection, and a `.vegapunk` or manifest that is a symbolic link is refused. |
| Never delete or overwrite user files | `init` refuses to start if anything named `.vegapunk` exists. It creates the manifest in a directory it has just created, and its clean-up removes only the files it created and then the directory with a non-recursive removal. `config` replaces only the manifest, only on an explicit command, and only when the manifest is canonical, so nothing a person wrote in it is lost ([ADR-005](adr/005-manifest-updates.md)). It leaves anything at its temporary path alone, and its clean-up removes only the temporary file it created. The replacement keeps the manifest's read, write, and execute bits, set before any byte is written, and a manifest with other hard links, or with another owner or group, is refused, so a rename cannot separate links or change ownership. Access rules the new file gets from `.vegapunk`, such as an inherited access control list, apply to it, and Vegapunk reads it back before publishing it. Setuid, setgid, and sticky bits, access control lists, and extended attributes of the old manifest are not kept. `src/files.rs` never calls `remove_dir_all`, `File::create`, or `std::fs::write`. |
| Write through a temporary file and an atomic rename | The manifest is written to `.vegapunk/project.toml.tmp`, flushed, renamed, and both directories are flushed. `config` does the same, flushing `.vegapunk`, and never writes a manifest larger than Vegapunk reads. |
| Limit how much is read | At most 100,000 directory entries, 64 KiB from the manifest, and 1 MiB from a root `Cargo.toml` or `package.json`. Each read takes one entry or byte more, to tell that a limit was passed. A limit makes detection incomplete; it never fails a command. Diagnostics quote at most 100 characters of any key or value and are at most 300 characters long. |
| Treat file contents and names as untrusted | Only regular files are opened, checked before opening and again on the open file, so a FIFO cannot block Vegapunk. Control characters in names and contents are escaped in text output, and diagnostics never reproduce lines of a file. Nothing read is executed or passed to another program. |

**Assumption: no concurrent changes.** These controls assume that no other process changes the project directory while a command runs, including a second Vegapunk command: two `config` commands that overlap can lose one change. Vegapunk runs with the user's permissions in the user's repository, so a process that can change the directory in between Vegapunk's checks and its operations can already change the repository directly. Vegapunk still checks file types on the files it opens and never removes recursively, which limits the worst case to the two entries `init` names and the manifest `config` replaces. Defending against such a process would take anchored, no-follow operations through a dependency such as `rustix`; revisit this if Vegapunk ever runs on directories that other users can write.

## 5. Rules for future capabilities

These rules bind every specification that crosses a boundary for the first time. The specification must show how it meets them, and its review must check them.

### Filesystem safety

- Operate only inside the managed project's root directory. Resolve paths before using them, and refuse any path that escapes the root, including through `..` or symbolic links.
- Never delete or overwrite user files without explicit authorization. Write through a temporary file and an atomic rename, so an interrupted write never leaves a half-written file.
- Treat file contents and file names as untrusted input. Limit how much is read, and never execute or interpolate them into commands.

### Secrets

- Never hardcode credentials in code, tests, fixtures, or documentation.
- Never store secrets in the managed repository or in Vegapunk's records.
- Never write secrets to logs, evidence, or error messages. Redact captured output before storing it.
- The core never reads, stores, or forwards model credentials (ADR-001). Extensions receive only the credentials they are explicitly granted (ADR-002).

### Executing code

- Vegapunk does not execute project commands, extensions, or agents until R07 defines the execution trust policy: what may run, with which permissions, under which isolation, and who approves it.
- Once allowed, execution is opt-in and declared explicitly in project configuration. Vegapunk never discovers and runs binaries on its own, for example by scanning `PATH`.
- Output from executed code is untrusted. It is limited in size and time and validated before use.

### Data leaving the machine

- No telemetry. Vegapunk sends nothing anywhere unless the user explicitly configures an integration.

## 6. Decisions waiting on R07

- **Execution trust policy.** The Engineering Checks increment needs it before running any project tool.
- **Isolation mechanism** for agents and extensions: OS sandboxing, containers, or virtual machines, and what is supported on each platform.
- **Credential brokering:** how an extension or agent receives exactly the credentials it is granted, and nothing else.
- **Network policy** for executed code.
- **Integrity of evidence:** how to detect tampering with Vegapunk's records.
- **Decisions that are never delegated:** which approvals always require a person.

## 7. Supply chain

- **Few dependencies.** Four runtime dependencies today: `clap`, `serde`, `toml`, and `serde_json`. Every direct dependency is justified in a plan or an ADR.
- **Pinned inputs.** `Cargo.lock` is committed, every step that resolves dependencies runs with `--locked`, and the toolchain is pinned in `rust-toolchain.toml`. Bit-for-bit reproducibility of the binary has not been verified.
- **Dependency policy (`deny.toml`).** It enforces:
  - a license allow-list,
  - rejection of crates with known vulnerabilities, unsound crates, unmaintained crates, and yanked versions,
  - crates.io as the only source: no other registries, no Git dependencies, and no path dependencies (the last checked by `tests/supply_chain.rs`),
  - a ban on networking and async-runtime crates.

  Changing a rule needs an ADR.
- **CI hardening.** Third-party actions are pinned to full commit SHAs. The workflow token is read-only, and checkout does not persist credentials.
- **Repository settings,** enabled by the maintainer on 2026-12-04:
  - branch protection on `main`: both CI jobs must pass on a branch that is up to date with `main`, and force pushes and deletion are blocked. Administrators can still bypass it in an emergency;
  - secret scanning with push protection;
  - private vulnerability reporting ([SECURITY.md](../SECURITY.md)).
