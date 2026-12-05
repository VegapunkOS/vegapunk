# ADR-004: A schema-versioned TOML manifest records a project's decisions, and only its decisions

- **Status:** Accepted (2026-12-04)
- **Date:** 2026-12-04
- **Deciders:** Vegapunk maintainers
- **Amended by:** [ADR-005](005-manifest-updates.md) rule 7 (proposed), which applies rule 6 to released schemas only
- **Related:** [Spec 001](../../specs/001-project-manifest/spec.md), research R10 (decisions R10-04 and R10-05), principle [P13](../constitution.md#p13--the-repository-is-the-source-of-truth), [ADR-001](001-deterministic-core.md) rule 5

## Context

Spec 001 introduces Vegapunk's first persisted contract: a file in the managed repository that marks it as a Vegapunk project. Once users commit that file, changing its location, format, or meaning breaks their repositories, so these choices must be made deliberately and once.

`docs/architecture.md` lists two open decisions that the Project Manifest increment needs: what Vegapunk stores in the managed repository and in which formats, and the manifest's format, versioning, and compatibility policy. Research R10 settles most of them:

- TOML for declarative configuration, JSON for exchange between tools, Markdown for prose (R10-04).
- Three kinds of information with different needs: declarative state (configuration, specifications, decisions), operational state (runs, attempts, budgets), and artifacts and evidence. Only declarative state belongs in versioned files (R10-05).
- A managed project keeps Vegapunk's versioned files under `.vegapunk/`, starting with `.vegapunk/project.toml`. Later increments add `policies/`, `profiles/`, and `specs/` there.

Spec 001 also detects technologies and layout from the repository's files. That raises a question R10 does not answer: should what Vegapunk detects be written into the manifest?

## Considered options

**Location**

1. `.vegapunk/project.toml`, in a directory that later increments extend.
2. `vegapunk.toml` at the repository root. Easier to find, but every later kind of file (policies, profiles, specifications) would add another root entry or move into a directory anyway.

**Format**

1. TOML. Comments, readable diffs, easy to edit by hand, and widely used for tool configuration (`Cargo.toml`, `pyproject.toml`).
2. YAML. Also readable, but implicit typing and indentation rules make hand edits error-prone.
3. JSON. Best for tools, but no comments and awkward to edit by hand.

**Content**

1. Decisions only. Anything Vegapunk can observe in the repository is recomputed when needed.
2. Decisions and observations. Detected technologies are cached in the manifest.

## Decision

**`.vegapunk/project.toml`, in TOML, recording decisions only.**

1. **Location.** The manifest is `.vegapunk/project.toml` at the project root. Every file Vegapunk keeps under version control in a managed repository lives under `.vegapunk/`.
2. **Formats.** Files that people edit are TOML. Output meant for other tools is JSON, carrying its own format version. Prose is Markdown.
3. **Decisions, not observations.** The manifest records what a person, or an agent acting for one, decided. What Vegapunk can detect from the repository is recomputed every time and never stored, so it cannot go stale and there is a single source for each fact. Who changed a decision, and when, is recorded by the repository's history.
4. **Nothing else.** The manifest and everything under `.vegapunk/` never contain secrets, credentials, operational state, logs, or evidence. Those live outside the repository, in a place chosen by the increment that first needs one.
5. **Schema version.** The manifest has a top-level integer `schema`.
6. **Strict reading.** An unknown key or table is an error, so typos are caught, and a new key always means a new schema. ADR-005 rule 7 limits this to schemas that have been released.
7. **No silent rewrites.** Vegapunk never overwrites or migrates a manifest as a side effect. Spec 001 has no command that changes an existing manifest.

### Compatibility policy

- **Schema 0 is unstable.** Any 0.x release may change it, and release notes explain how to update existing manifests. A Vegapunk version reads only the exact schema it implements and rejects any other with a message that names both.
- **From schema 1, compatibility is guaranteed.** Schema 1 is declared when the format is stable, no later than v1.0. From then on:
  - A Vegapunk release reads every schema from 1 up to its own.
  - A manifest with a newer schema is rejected with a message that asks to upgrade Vegapunk. It is never partially read.
  - Moving a manifest to a newer schema takes an explicit command. It never happens as a side effect.
  - Dropping support for a schema requires a new ADR.
- **The JSON report follows the same policy,** with its own version number.

## Consequences

### What gets easier

- Diffs of the manifest are short and reviewable, and people can edit it by hand.
- Detected facts never go stale, and nothing needs to keep the manifest in sync with the repository.
- Agents get a stable JSON report without parsing text.
- Later increments have a place for their files without new root entries.

### What gets harder

- Detection runs on every read. Its cost must stay bounded, which Spec 001 does with limits on the number of entries examined and on file size.
- Strict reading means every new key needs a new schema. During 0.x this costs only release notes.
- Two formats to maintain: TOML for files and JSON for reports.
- A hidden directory is less visible than a root file. `vegapunk init` names it in its output.

## Confidence

**High** for the location, the formats, and keeping secrets and operational state out of the repository: they follow R10 and common practice in tools such as Cargo, npm, and pre-commit.

**Medium** for "decisions only". It is simple and avoids stale data, but some later capability may need a recorded snapshot of what was detected, for example as evidence of the state a decision was made in.

Revisit this decision with a new ADR if:

- Detection becomes too slow to recompute on every command. A cache would then live outside the repository, not in the manifest.
- Automated edits to manifests become necessary and must preserve people's comments and formatting.
- A capability needs a recorded snapshot of observations.
