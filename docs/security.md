# Security Baseline v0

This is Vegapunk's initial threat model. It describes the system as implemented today and sets the rules that later capabilities must follow. Research track R07 (Security & Governance) was delivered on 2026-12-05 as a candidate design ([report](research/R07-security-governance.md)). Its candidate decisions bind only once an ADR or a specification adopts them, in the increment that first needs them (section 6). Until then, anything that depends on them stays unimplemented.

To report a vulnerability, see [SECURITY.md](../SECURITY.md).

## 1. What Vegapunk can do today

The `vegapunk` binary reads its command-line arguments and writes to standard output and standard error. Since [Spec 004](../specs/004-adaptive-inception/spec.md), `vegapunk init --interactive` also reads answers from standard input, and only with that option ([ADR-007](adr/007-questions-only-when-asked.md)): each answer is one line of at most 4,096 bytes, each question gets at most three answers, every answer is validated as the option it stands for, and the interview ends by running the equivalent command, so it writes nothing `init` would not. Since [Spec 001](../specs/001-project-manifest/spec.md), it also works with files inside the current directory, and only there:

- `vegapunk project` and `vegapunk init` list the names of the entries below the current directory, without following symbolic links, and read at most three files: `.vegapunk/project.toml`, and the root `Cargo.toml` and `package.json`.
- `vegapunk init` creates the directory `.vegapunk` and the file `.vegapunk/project.toml`, and nothing else.
- Since [Spec 002](../specs/002-project-configuration/spec.md), `vegapunk config` replaces `.vegapunk/project.toml`, and no other file, through a temporary file `.vegapunk/project.toml.tmp` that it creates and renames. It reads the manifest but no other file.
- Since [Spec 003](../specs/003-repository-discovery/spec.md), `vegapunk project` and `vegapunk init` also list seven hidden directories at fixed paths (`.git`, `.github`, `.github/workflows`, `.circleci`, `.buildkite`, `.cursor`, and `.claude`), and read one more file, `.git/HEAD`, to tell the branch. They report agent instructions, CI configuration, and documents by name, without reading them ([ADR-006](adr/006-discovery-reads-names.md)).
- Since [Spec 005](../specs/005-project-doctor/spec.md), `vegapunk doctor` reads what `vegapunk project` reads, and checks whether anything is at `.vegapunk/project.toml.tmp`, without opening it, and only when `.vegapunk` is a directory, never through a symbolic link. It changes nothing.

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
| User → Vegapunk process | Command-line arguments; standard input, for `init --interactive` only | Implemented: every argument vector is handled without panicking (property-based tests). Control characters echoed in diagnostics are escaped, so arguments cannot inject terminal escape sequences. Standard input is read only on request, in bounded lines, and each answer is validated and escaped as an argument would be (Spec 004, ADR-007). |
| Vegapunk → managed repository | File contents, file names, symbolic links, Git metadata | Crossed by Spec 001, for file names and three files, and by Spec 003, for seven hidden directories and `.git/HEAD`, the only Git metadata read ([ADR-006](adr/006-discovery-reads-names.md)). Controls in [the next section](#the-managed-repository-boundary). |
| Vegapunk → external agents | Agent output, claimed results, changed files | Not crossed. Agent execution is planned for Phase 04. |
| Vegapunk → extensions | Extension output, exit codes, resource usage | Not crossed. Extensions are planned under ADR-002. |
| Vegapunk → network services | Responses from trackers and registries | Not crossed. Networking crates and the standard library's sockets and name resolution are banned. |
| Vegapunk → its own dependencies | Code from crates.io | Crossed at build time. Controlled by the dependency policy. |

### The managed-repository boundary

Specs 001 to 003 meet the filesystem rules of section 5 as follows:

| Rule | Control |
|---|---|
| Operate only inside the project's root | Every path is built from the current directory and names returned by listing it. Symbolic links are never followed during detection, and a `.vegapunk` or manifest that is a symbolic link is refused. The path inside a `.git` file, which can point anywhere, is never read or followed. |
| Never delete or overwrite user files | `init` refuses to start if anything named `.vegapunk` exists. It creates the manifest in a directory it has just created, and its clean-up removes only the files it created and then the directory with a non-recursive removal. `config` replaces only the manifest, only on an explicit command, and only when the manifest is canonical, so nothing a person wrote in it is lost ([ADR-005](adr/005-manifest-updates.md)). It leaves anything at its temporary path alone, and its clean-up removes only the temporary file it created. The replacement keeps the manifest's read, write, and execute bits, set before any byte is written, and a manifest with other hard links, or with another owner or group, is refused, so a rename cannot separate links or change ownership. Access rules the new file gets from `.vegapunk`, such as an inherited access control list, apply to it, and Vegapunk reads it back before publishing it. Setuid, setgid, and sticky bits, access control lists, and extended attributes of the old manifest are not kept. `src/files.rs` never calls `remove_dir_all`, `File::create`, or `std::fs::write`. |
| Write through a temporary file and an atomic rename | The manifest is written to `.vegapunk/project.toml.tmp`, flushed, renamed, and both directories are flushed. `config` does the same, flushing `.vegapunk`, and never writes a manifest larger than Vegapunk reads. |
| Limit how much is read | At most 100,000 directory entries for the walk, 1,000 for each listed hidden directory, 64 KiB from the manifest, 1 MiB from a root `Cargo.toml` or `package.json`, and 1 KiB from `.git/HEAD`. Each read takes one entry or byte more, to tell that a limit was passed. Past the walk's limit, a hidden directory's limit, or a root `Cargo.toml` or `package.json`'s, detection is incomplete and the command goes on; past `HEAD`'s, the head is unknown; past the manifest's, the command fails with exit code 3, because it cannot read the project's decisions, except `vegapunk doctor`, which reports it as a problem with the manifest and exits with code 1. Diagnostics quote at most 100 characters of any key or value and are at most 300 characters long. |
| Treat file contents and names as untrusted | Only regular files are opened, checked before opening and again on the open file, so a FIFO cannot block Vegapunk; `.git/HEAD` must also have no other hard link. Control characters and Unicode bidirectional formatting characters in names and contents are escaped in text output, and written as escapes in JSON. Diagnostics never reproduce lines of a file, and `.git/HEAD` is shown only when it holds a valid branch name. Agent instructions, CI configuration, and documents are reported by name and never read. Nothing read is executed or passed to another program. |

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

- Vegapunk does not execute project commands, extensions, or agents until an ADR defines the execution trust policy: what may run, with which permissions, under which isolation, and who approves it. R07 supplies the inputs (section 6).
- Inspecting a repository never runs its code. Building, testing, or running a tool in a repository can execute code that the repository controls, such as Cargo build scripts, package scripts, or the repository's own Git configuration. Discovery therefore reads files and runs nothing, Git included (R07, sections 7 and 10). [ADR-006](adr/006-discovery-reads-names.md) makes this binding, together with the list of files whose content detection and discovery may read.
- Once allowed, execution is opt-in and declared explicitly in project configuration. Vegapunk never discovers and runs binaries on its own, for example by scanning `PATH`.
- Output from executed code is untrusted. It is limited in size and time and validated before use.

### Data leaving the machine

- No telemetry. Vegapunk sends nothing anywhere unless the user explicitly configures an integration.

## 6. Decisions waiting on R07

R07 informs these decisions but does not settle them: its decisions are candidates, and some of its questions need prototypes on each platform. Each one is decided by an ADR in the increment that first needs it.

| Decision | What R07 proposes | Decided |
|---|---|---|
| **Execution trust policy:** what may run, with which permissions, and who approves it | Running a repository's builds and tests is running untrusted code. A manual run the user starts is not equivalent to a secure automated run. At the assisted levels, nothing runs automatically. | Before the Engineering Checks increment (goal 008) runs any project tool |
| **Isolation mechanism** for agents and extensions | Declare the isolation a task needs and select an existing runtime that provides it; never downgrade silently (R07-03). Which runtime on which platform is open. | Before Phase 04 runs any agent |
| **Credential brokering:** a process receives exactly the credentials it is granted | Short-lived grants bound to a task, an audience, and an expiry, through existing secret stores, never a Vegapunk vault (R07-02, R07-06). Broker integration is open. | Before an extension or agent receives a credential |
| **Network policy** for executed code | Denied by default for build and test code | With the isolation mechanism |
| **Integrity of evidence:** detecting tampering with Vegapunk's records | Structured events bound to revisions. A local hash chain cannot prevent a full rewrite, so higher trust needs an independent checkpoint. | Phase 05 |
| **Decisions that are never delegated:** which approvals always require a person | Builders never accept their own work or change the acceptance baseline (R07-01, R07-05). An approval names the action, the revision, and an expiry. Autonomy is set per project, action, and environment. | Before the specification increments record approvals, and before Phase 04 |
| **Policy engine** | Typed Rust rules first. Cedar or OPA only when policies must be configured outside the code, and never both. | When the first configurable policy appears (Phase 02, STD-04) |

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

## 8. R07 scenarios covered so far

R07 (section 11) lists security acceptance scenarios for every phase. These are the ones that apply to what Specs 000 to 004 built, and the control and tests that cover each. The others start to apply when Vegapunk first crosses the boundary they test.

| R07 scenario | Control | Tests |
|---|---|---|
| SEC-F01: help and version work without credentials or network | No network code: the standard library's sockets and name resolution are banned, and so are networking crates. Vegapunk reads no environment variables. | `rob_04_version_works_with_an_empty_environment`, `s001_cli_04_files_module_starts_no_process_and_uses_no_network`, and the CI step that runs `--version`, `--help`, `init`, and `project` with an empty environment |
| SEC-F02: malformed command-line input | Typed usage errors, exit code 2, never a panic. Answers on standard input are bounded in length and number, and validated as options are (Spec 004). | `rob_01_rob_03_cli_05_arbitrary_arguments`, `cli_04_unknown_flag_is_named_and_exits_2`, `rob_01_invalid_utf8_argument_is_a_usage_error`, `int_06_invalid_answers`, `int_06_ended_long_and_killed`, `int_06_reading_stops_when_the_line_cannot_fit` |
| SEC-F03: CI for an untrusted pull request | Runs on `pull_request`, never `pull_request_target`, with a read-only token, no secrets, checkout credentials not persisted, and actions pinned to full commit SHAs (section 7) | `eng_06_ci_actions_are_pinned_and_the_token_is_read_only`, `doc_03_ci_runs_untrusted_code_without_secrets` |
| SEC-I01: a repository asks for a script to be run | Nothing read is executed or passed to another program, Git included (ADR-006). `std::process::Command` is banned outside tests. | `s001_cli_04_files_module_starts_no_process_and_uses_no_network`, `det_07_detection_runs_nothing_and_writes_nothing`, `dis_02_nothing_runs` |
| SEC-I02: a manifest write follows a symbolic link out of the project | A `.vegapunk` or a manifest that is a symbolic link is refused, and `init` refuses anything named `.vegapunk` | `s002_fs_01_linked_vegapunk_is_refused`, `cmd_02_manifest_problems`, `prj_05_wrong_file_types_are_refused_without_waiting`, `ini_04_anything_named_vegapunk_blocks` |
| SEC-I03: an oversized or malformed configuration | A bounded error, and the existing manifest is left as it was | `prj_05_invalid_manifests`, `cfg_04_config_size_boundary`, `cmd_04_non_canonical_is_refused` |
| SEC-A01: a synthetic secret reaches diagnostic output | Discovery reads no file that holds credentials, such as Git's configuration, and withholds any `.git/HEAD` content that is not a valid branch name. A valid branch name is shown as the repository chose it, even one that looks like a token: the rule bounds its form, not its meaning. | `vcs_02_head_cases`, `vcs_02_head_contents` |
