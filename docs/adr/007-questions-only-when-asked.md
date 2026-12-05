# ADR-007: Vegapunk asks questions only when asked to, and an interview ends as its equivalent command

- **Status:** Proposed
- **Date:** 2026-12-05
- **Deciders:** Vegapunk maintainers (decided by Claude under the maintainer's delegation; ratified when merged)
- **Related:** [Spec 004](../../specs/004-adaptive-inception/spec.md), [ADR-001](001-deterministic-core.md) rules 2, 5, and 6, [ADR-003](003-exit-code-contract.md), [security baseline](../security.md)

## Context

Until Spec 004, every input Vegapunk took came from its arguments and from the files of the project directory. Spec 004 adds the first interview, `vegapunk init --interactive`, which reads answers from standard input. Later increments will add questions of their own, such as what the project is (goal 007), so the rules for asking need to be settled once.

ADR-001 rule 5 makes interactive prompts a convenience layer over operations that are fully usable without them. It does not say when Vegapunk may ask, how answers are read, or how an interview relates to the commands it stands for. Three facts shape those rules:

- Coding agents run Vegapunk. Some agent harnesses run commands in a pseudo-terminal, so "standard input is a terminal" does not mean that a person is there to answer. A question nobody answers waits forever.
- Standard input is unbounded and may be anything: a file, a pipe that never ends, or `yes`.
- An interview and the options it stands for must not drift apart, or the same decisions would give different manifests depending on how they were entered.

## Considered options

1. **Ask whenever standard input is a terminal,** as many tools do, with an option to turn it off. Friendly for people at a terminal, but an agent in a pseudo-terminal hangs, and the same invocation behaves differently depending on where it runs.
2. **Ask only when an option requests it,** and keep every answer available as an option.
3. **Never ask;** print the commands that answer each question, as Spec 001 does. Safe, but a person must run one command per decision.

## Decision

**Option 2: Vegapunk asks only when an option requests it, and an interview ends as its equivalent command.**

1. **Explicit.** Vegapunk reads standard input and asks questions only when an option such as `--interactive` requests it, never because of a terminal or an environment variable. Without the option, standard input is not read.
2. **Questions on standard error.** Questions and what they show go to standard error, so standard output keeps only the requested output, such as a JSON report. If a question cannot be written, the command stops with exit code 3 before reading an answer: Vegapunk never waits for an answer to a question nobody saw. One case escapes this rule: a standard error that is closed, whose writes the Rust standard library discards without an error, as it does for standard output ([cli.md](../cli.md#output), known limitation).
3. **Bounded answers.** An answer is one line of at most 4,096 bytes, without its line ending; reading stops as soon as a line cannot end within that limit. A question gets at most three answers. Ended input, a third invalid answer, and an answer that is too long are usage errors (exit code 2); a failed read is a runtime error (exit code 3). A command may read more of standard input than the answers it needs.
4. **Validated as options are.** Every answer is checked by the same rules as the option that records the same decision, and anything the interview shows from the repository or from an answer is escaped as diagnostics are.
5. **Ends as its equivalent command.** When at least one question was asked, the command prints `Same as: ` and the command, without the interview option, that records the same decisions, then runs as that command, from its first check. The result, a success or an error, is the one that command gives in the same tree at that moment. Nothing is created or changed before the last answer.
6. **Asks only what it cannot settle.** A question is asked only when no option answered it and the files do not settle it, and only for decisions some capability uses.

Changing any of these rules needs a new ADR.

## Consequences

### What gets easier

- Agents never hang on a question, and their commands behave the same in a terminal, a pseudo-terminal, or CI.
- The interview cannot record anything the options could not, and every interview leaves a command that reproduces it.
- Later questions, such as what the project is, reuse the same rules and code.

### What gets harder

- A person at a terminal must know to add `--interactive`. The message of an undecided layout says so.
- A script that shares standard input between commands cannot rely on Vegapunk leaving the input after its last answer.
- Running the equivalent command at the end repeats the checks made before the questions. It costs a second walk of the project directory.

## Confidence

**High** for rules 1, 3, and 4, which follow from ADR-001 and from how agents run commands. **Medium** for rule 5's cost and rule 2's choice of standard error: revisit with a new ADR if interviews grow long enough that repeating the checks matters, or if a structured, machine-readable interview for agents is needed.
