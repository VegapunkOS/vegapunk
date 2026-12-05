# Command-line interface

This document describes the behavior of the `vegapunk` binary as it is implemented today. It is a public contract: scripts and agents may rely on everything stated here.

## Commands

| Command | Effect |
|---|---|
| `vegapunk init` | Makes the current directory a Vegapunk project: creates `.vegapunk/project.toml` and prints the project report. |
| `vegapunk project` | Shows the project in the current directory: its manifest and what Vegapunk detects. Changes nothing. |

Both commands work in the current directory only. Neither looks for a project in parent directories. The manifest and the detection rules are described in [docs/project.md](project.md).

Before a command, Vegapunk accepts two options:

| Option | Effect |
|---|---|
| `-h`, `--help` | Prints usage to standard output and exits with code 0. `vegapunk <command> --help` describes a command's options. |
| `-V`, `--version` | Prints `vegapunk <version>` to standard output and exits with code 0. It is accepted only before a command. |

There is no `help` command: use `--help`.

Arguments are read from left to right. `-h`/`--help` and `-V`/`--version` take effect as soon as they are read, and any arguments after them are ignored: `vegapunk --help deploy` prints help and exits with 0. Arguments before them are still checked: `vegapunk deploy --help` is a usage error. Option values are checked by the command when it runs, so `vegapunk init --name ' x' --help` prints help.

A group of short options is read one letter at a time, so `-hx` means `-h -x`: help takes effect at `h`, and the rest of the group is ignored, whatever it contains, including anything after `=` (`-h=1`). A letter before `h` is still checked: `vegapunk -xh` is a usage error. A long option is a single token, so `--help=1` is a usage error.

Any other invocation is a usage error:

- **No arguments:** usage is printed to standard error, with exit code 2. `vegapunk --` with nothing after the separator behaves the same way.
- **Unknown argument or command:** standard error gets a message that names the offending input, suggests a correction when a similar option exists, and points to `--help`. Exit code 2. Nothing is written to standard output.

### `vegapunk init`

```
Usage: vegapunk init [OPTIONS]

Options:
      --name <NAME>      The project name [default: the directory's name]
      --layout <LAYOUT>  Record the layout instead of detecting it [possible values: single, monorepo]
      --exclude <PATH>   Do not detect inside this directory (repeatable)
      --json             Print the report as one JSON object
  -h, --help             Print help
```

`init` checks, in this order, and stops at the first problem:

1. **The project name**, from `--name` or else the name of the current directory. It must follow the [name rules](project.md#keys). A name that breaks them, or a directory name that is not valid UTF-8, is a usage error (exit code 2) whose message suggests `--name`. Use `--name=-x` for a name that starts with `-`.
2. **Nothing named `.vegapunk` exists** in the current directory: no directory, file, or symbolic link. Otherwise `init` changes nothing and exits with code 3.
3. **The current directory can be listed.** Otherwise exit code 3.
4. **The layout is settled.** `--layout single` or `--layout monorepo` is a decision, and the manifest records it. Without it, detection decides when the files settle the question, and that observation is not recorded. When there are no projects yet, as in an empty directory, there is nothing to decide, and the manifest has no layout. Otherwise `init` writes nothing, explains on standard error what it found, and exits with code 2, as for a missing required argument:

```
error: cannot tell whether this directory is one project or a monorepo
Projects were found in more than one directory, and no workspace file declares them:
  .          Python    pyproject.toml
  frontend   Node.js   frontend/package.json
Answer with one of:
  vegapunk init --layout monorepo
  vegapunk init --layout single
```

The suggested commands repeat `--name` and `--json` when they were given. The other reasons are a workspace file with projects in fewer than two directories, and an incomplete detection, which lists its gaps.

Then `init` creates the directory `.vegapunk` and the file `.vegapunk/project.toml`, and nothing else. It writes the manifest to a temporary file and renames it, so `project.toml` is never partially written, and it flushes the file and both directories to disk before it reports success. It prints `Created .vegapunk/project.toml`, an empty line, and the [text report](#text-report); with `--json`, it prints only the [JSON report](#json-report).

`init` is all or nothing:

- If any step fails after `.vegapunk` was created, including writing the report, `init` removes what it created, reports the cause, and exits with code 3. If the removal fails too, the message names what was left. Standard output may already hold part of the report, so check the exit code before using it.
- If `init` is killed, `.vegapunk` may remain without a manifest, with a temporary file, or with a complete manifest, but never with a partial one. The next `init` refuses and says to remove `.vegapunk`.
- A reader that closes standard output early is not a failure: the manifest stays, and `init` exits with code 0.

### `vegapunk project`

```
Usage: vegapunk project [OPTIONS]

Options:
      --json  Print the report as one JSON object
  -h, --help  Print help
```

`project` reads and validates the manifest, runs detection, prints the [text report](#text-report) or, with `--json`, the [JSON report](#json-report), and exits with code 0. It creates, changes, and deletes nothing.

It fails with exit code 3 when:

- there is no manifest. The message suggests `vegapunk init`.
- `.vegapunk` is not a directory, or `.vegapunk/project.toml` is not a regular file. Symbolic links, FIFOs, and devices are refused without being opened.
- the manifest is invalid. The message names the file, the line and column when they are known, and the problem, and never reproduces a line of the manifest:

```
error: invalid manifest .vegapunk/project.toml:1:10: schema 1 is not supported; this version reads schema 0
```

## Reports

Both commands print the same report. Detection is described in [docs/project.md](project.md#detection).

### Text report

```
Project:   acme-platform
Manifest:  .vegapunk/project.toml (schema 0)
Layout:    monorepo, detected from pnpm-workspace.yaml

Components:
  .              Node.js      package.json
                 pnpm         pnpm-workspace.yaml
  apps/web       Node.js      apps/web/package.json
                 TypeScript   apps/web/tsconfig.json
  infra          Terraform    infra/main.tf (+3 more)
  services/api   Rust         services/api/Cargo.toml

Detection: complete
```

- **Layout** is one of: a layout `recorded in .vegapunk/project.toml`; a layout `detected from` its evidence; `undecided: no projects found yet, nothing to decide`; or `undecided:` with the reason, followed by how to record a decision in the manifest.
- **Components** lists each component with its technologies and the files that prove them. Files matched by a pattern, such as `*.tf`, are shortened to the first with the count of the others. Without markers, the line reads `Components: none detected`.
- **Detection** is `complete`, or `incomplete` followed by one line per gap: `stopped at 100,000 entries in: <directory>`, `could not read: <path>`, `too large to read: <file>`, or `could not parse: <file>`.

### JSON report

One JSON object, indented with two spaces, followed by a newline. Every key is always present, in this order:

| Key | Value |
|---|---|
| `version` | The report format version: `0`. It follows the [compatibility policy](project.md#compatibility) of the manifest, with its own number. |
| `project.name` | The project name. |
| `project.manifest` | `".vegapunk/project.toml"`. |
| `project.schema` | The manifest schema: `0`. |
| `layout.value` | `"single"`, `"monorepo"`, or `null` when undecided. |
| `layout.source` | `"manifest"` for a recorded decision, `"detection"`, or `null`. |
| `layout.evidence` | The files that prove a detected layout: the workspace declarations of a monorepo, or the project markers of a single project. Empty for a decision. |
| `layout.undecided` | `null` when there is a layout. Otherwise `"no_projects"`, `"several_projects"`, `"declared_without_projects"`, or `"incomplete"`. |
| `components` | Each component as `{ "path", "technologies": [{ "name", "evidence": [...] }] }`. |
| `detection.complete` | `true` exactly when `detection.gaps` is empty. |
| `detection.gaps` | Each gap as `{ "kind", "path" }`, where `kind` is `"entry_limit"`, `"unreadable"`, `"too_large"`, or `"unparsable"`. |

Components are sorted by path, with `.` first, and every other list is sorted too, so the same tree always gives the same report. Paths are relative to the current directory and use `/`. Names that are not valid UTF-8 are shown with U+FFFD.

## Output

- Requested output (help, version, reports) goes to standard output. Diagnostics go to standard error. `--json` changes standard output only; diagnostics stay plain text.
- Output never contains ANSI escape sequences, whatever the terminal or environment variables such as `CLICOLOR_FORCE`. Control characters from arguments or from the repository, newline and tab included, are shown escaped in text, for example `\n` or `\u{1b}`, so an argument such as `"$(printf -- '--help=\nerror: forged')"` cannot add a line to a diagnostic. JSON escapes them as JSON requires.
- If the reader closes standard output early, for example `vegapunk --help | head -1`, Vegapunk stops writing and exits with code 0 without printing anything.
- If writing to standard output fails for any other reason, such as a full disk, Vegapunk prints `error: could not write output: <cause>` to standard error and exits with code 3. `init` then removes what it created.
- **Known limitation:** if standard output is not open for writing, because it is closed (`vegapunk --help >&-`) or opened read-only (`vegapunk --help 1</dev/null`), the output is lost and Vegapunk exits with 0 without a message. The Rust standard library treats a closed standard output as a discarded stream. For `init`, the manifest is still created.

## Environment

Vegapunk reads no environment variables. It needs no API keys, tokens, `HOME`, or `PATH`, and it runs with an empty environment.

It reads and writes files only inside the current directory, as described in [docs/project.md](project.md) and [docs/security.md](security.md). It opens no network connections and starts no processes.

## Exit codes

Decided in [ADR-003](adr/003-exit-code-contract.md). Defined in one place in the code: `vegapunk::Status` in `src/error.rs`.

| Code | Name | Meaning | Emitted today |
|---|---|---|---|
| 0 | Success | The command did what was asked. | Yes |
| 1 | Negative outcome | The command ran correctly but its result is negative, for example a check failed. | No, reserved |
| 2 | Usage error | The invocation is invalid. Retrying it unchanged will not help. | Yes: an unknown or invalid argument, an invalid project name given by `--name` or taken from the directory, and a layout `init` cannot decide. |
| 3 | Runtime error | Vegapunk could not complete the operation. Retrying may help once the cause is fixed. | Yes: an existing `.vegapunk` during `init`; a missing or invalid manifest, an invalid name inside it included; a `.vegapunk` or manifest of the wrong file type; a current directory that cannot be read or listed; and failed reads or writes. |
| 101 | Panic | A defect in Vegapunk. Never part of normal operation; please report it. | Must never happen |

Codes 4–63 are reserved. A new meaning must be documented here, through an ADR, before any release emits it. Vegapunk exits with no codes other than those listed above.
