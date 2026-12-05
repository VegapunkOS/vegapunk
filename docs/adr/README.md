# Architecture Decision Records

This directory records the decisions that shape Vegapunk and that would be expensive to change later.

## When to write an ADR

Write an ADR when a decision meets at least one of these conditions:

- It is hard to reverse once code or users depend on it.
- It defines or changes a public contract: CLI behavior, exit codes, file formats, or extension protocols.
- It constrains what future specifications can do.
- It adds a dependency that crosses a trust boundary, such as network access, process execution, or credentials.

Decisions that are cheap to reverse belong in the technical plan of the spec that needs them (`specs/NNN-slug/plan.md`), not here.

## Lifecycle

| Status | Meaning |
|---|---|
| `Proposed` | Drafted and open for review. Only the specification that introduces it may depend on it. That specification cannot close until the ADR is accepted, or rejected and the specification updated so that it no longer depends on it. |
| `Accepted` | Approved by a maintainer. Code and specs may rely on it. |
| `Rejected` | Considered and declined. Kept so that the discussion is not repeated. |
| `Superseded by ADR-NNN` | Replaced by a later decision. Never edited further. |

Once an ADR is `Accepted`, only its status line changes. A changed decision gets a new ADR that supersedes the old one.

## File naming

`NNN-short-slug.md`, numbered sequentially and never reused.

## Template

```markdown
# ADR-NNN: Title stated as the decision

- **Status:** Proposed
- **Date:** YYYY-MM-DD
- **Deciders:** Vegapunk maintainers
- **Related:** specs, research tracks, or other ADRs

## Context

The problem, the forces at play, and why a decision is needed now.

## Considered options

1. Option A
2. Option B

## Decision

The chosen option, stated in one or two sentences, followed by the rules it implies.

## Consequences

What becomes easier, what becomes harder, and what new work this creates.

## Confidence

High, medium, or low, with the evidence behind it and the conditions that would make us revisit the decision.
```

## Index

| ADR | Title | Status |
|---|---|---|
| [001](001-deterministic-core.md) | The core is deterministic and delegates model work to external agents | Accepted |
| [002](002-extensions-as-external-processes.md) | Extensions run as external processes that speak a versioned protocol | Accepted |
| [003](003-exit-code-contract.md) | Exit codes separate negative outcomes, usage errors, and runtime errors | Accepted |
| [004](004-project-manifest.md) | A schema-versioned TOML manifest records a project's decisions, and only its decisions | Accepted |
| [005](005-manifest-updates.md) | Vegapunk changes a manifest only through an explicit command, and only when the file is canonical | Accepted |
| [006](006-discovery-reads-names.md) | Discovery learns from names, reads only named files, and never runs anything | Proposed |
| [007](007-questions-only-when-asked.md) | Vegapunk asks questions only when asked to, and an interview ends as its equivalent command | Proposed |
