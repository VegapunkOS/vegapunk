# Command-line interface

This document describes the behavior of the `vegapunk` binary as it is implemented today. It is a public contract: scripts and agents may rely on everything stated here.

## Commands

Vegapunk has no commands yet. It accepts two options:

| Option | Effect |
|---|---|
| `-h`, `--help` | Prints usage to standard output and exits with code 0. |
| `-V`, `--version` | Prints `vegapunk <version>` to standard output and exits with code 0. |

Arguments are read from left to right. `-h`/`--help` and `-V`/`--version` take effect as soon as they are read, and any arguments after them are ignored: `vegapunk --help deploy` prints help and exits with 0. Arguments before them are still checked: `vegapunk deploy --help` is a usage error.

A group of short options is read one letter at a time, so `-hx` means `-h -x`: help takes effect at `h`, and the rest of the group is ignored, whatever it contains, including anything after `=` (`-h=1`). A letter before `h` is still checked: `vegapunk -xh` is a usage error. A long option is a single token, so `--help=1` is a usage error.

Any other invocation is a usage error:

- **No arguments:** usage is printed to standard error, with exit code 2. `vegapunk --` with nothing after the separator behaves the same way.
- **Unknown argument or command:** standard error gets a message that names the offending input, suggests a correction when a similar option exists, and points to `--help`. Exit code 2. Nothing is written to standard output.

## Output

- Requested output (help, version) goes to standard output. Diagnostics go to standard error.
- Output never contains ANSI escape sequences, whatever the terminal or environment variables such as `CLICOLOR_FORCE`. When a diagnostic repeats user input, control characters other than newline and tab are shown escaped, for example `\u{1b}`.
- If the reader closes standard output early, for example `vegapunk --help | head -1`, Vegapunk stops writing and exits with code 0 without printing anything.
- If writing to standard output fails for any other reason, such as a full disk, Vegapunk prints `error: could not write output: <cause>` to standard error and exits with code 3.
- **Known limitation:** if standard output is not open for writing, because it is closed (`vegapunk --help >&-`) or opened read-only (`vegapunk --help 1</dev/null`), the output is lost and Vegapunk exits with 0 without a message. The Rust standard library treats a closed standard output as a discarded stream.
- **Known limitation:** newlines and tabs in echoed user input are not escaped, so an argument that contains a newline can add lines to a diagnostic, for example `vegapunk "$(printf -- '--help=\nerror: forged')"`. Do not rely on this: a later version may escape them. It will be revisited when the first option that takes a value is added.

## Environment

Vegapunk reads no environment variables. It needs no API keys, tokens, `HOME`, or `PATH`, and it runs with an empty environment.

It does not read or write files, open network connections, or start processes.

## Exit codes

Decided in [ADR-003](adr/003-exit-code-contract.md). Defined in one place in the code: `vegapunk::Status` in `src/error.rs`.

| Code | Name | Meaning | Emitted today |
|---|---|---|---|
| 0 | Success | The command did what was asked. | Yes |
| 1 | Negative outcome | The command ran correctly but its result is negative, for example a check failed. | No, reserved |
| 2 | Usage error | The invocation is invalid. Retrying it unchanged will not help. | Yes |
| 3 | Runtime error | Vegapunk could not complete the operation, for example because of an I/O error. Retrying may help. | Yes |
| 101 | Panic | A defect in Vegapunk. Never part of normal operation; please report it. | Must never happen |

Codes 4–63 are reserved. A new meaning must be documented here, through an ADR, before any release emits it. Vegapunk exits with no codes other than those listed above.
