# ADR-003: Exit codes separate negative outcomes, usage errors, and runtime errors

- **Status:** Accepted (2026-12-04)
- **Date:** 2026-12-04
- **Deciders:** Vegapunk maintainers
- **Related:** [Spec 000](../../specs/000-foundation/spec.md) (000-CLI-05, 000-CLI-07), [docs/cli.md](../cli.md), [ADR-001](001-deterministic-core.md) rule 5

## Context

Under ADR-001, the CLI is the interface that agents, scripts, and CI pipelines use to drive Vegapunk. Those callers decide what to do next from the exit code before they read any output. Once callers depend on exit codes, changing their meaning breaks them silently, so the contract has to be fixed before the first command exists.

Callers need to tell three situations apart:

- The project has a problem, for example a check failed. The caller should fix the project.
- The caller invoked Vegapunk wrongly. The caller should change the invocation.
- Vegapunk could not run, for example because of an I/O error. The caller may retry.

## Considered options

1. **Only 0 and 1.** Simple, but callers cannot tell the three situations apart without parsing text.
2. **BSD `sysexits.h` codes (64–78).** Fine-grained, but rarely used by modern CLIs. Most of its distinctions, such as `EX_NOHOST` or `EX_PROTOCOL`, do not apply to Vegapunk.
3. **0 success, 1 negative outcome, 2 usage error, 3 runtime error,** with every other code reserved. Linters such as ESLint and Ruff already separate 1 ("problems found") from 2 ("could not run": invalid options, configuration, or internal errors). This option splits their 2 into a usage error (2, the code clap and most Unix tools use) and a runtime error (3), so callers can tell "fix the invocation" apart from "retrying may help".

## Decision

**Option 3.**

1. The codes are those in [docs/cli.md](../cli.md): 0 success, 1 negative outcome, 2 usage error, 3 runtime error. 101 is Rust's panic code and always indicates a defect.
2. Codes 4–63 are reserved. Giving one a meaning requires a new ADR and an update to `docs/cli.md`.
3. The codes are defined in exactly one place in the code (`Status` in `src/error.rs`). Unit tests assert each numeric value.
4. A reader that closes the output pipe early is not an error. Vegapunk exits with 0 without a message.

## Consequences

### What gets easier

- Automations and agents can branch on the exit code alone.
- CI can treat "the project has problems" (1) differently from "the pipeline is misconfigured" (2).

### What gets harder

- Every new command must classify its failures into these categories. A command that cannot do so needs a new ADR.
- Code 1 means "the project has a problem" and nothing else. Vegapunk can never use it as a generic failure code.

## Confidence

**High** for 0, 1, and 2, which follow widespread practice. **Medium** for 3: separating runtime errors from usage errors is less common, and the value of the split will show once commands can fail at runtime. The reservation rule leaves room to extend the contract.

Revisit this decision with a new ADR if a command needs to report several outcomes that callers must tell apart without parsing output.
