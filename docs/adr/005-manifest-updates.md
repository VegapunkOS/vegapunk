# ADR-005: Vegapunk changes a manifest only through an explicit command, and only when the file is canonical

- **Status:** Proposed
- **Date:** 2026-12-04
- **Deciders:** Vegapunk maintainers (decided by Claude under the maintainer's delegation; ratified when merged)
- **Related:** [Spec 002](../../specs/002-project-configuration/spec.md), [ADR-004](004-project-manifest.md) rules 6 and 7, [ADR-001](001-deterministic-core.md) rule 5
- **Amends:** [ADR-004](004-project-manifest.md) rule 6, for schemas not yet released (rule 7 below)

## Context

ADR-004 makes `.vegapunk/project.toml` the record of a project's decisions, and its rule 7 says Vegapunk never rewrites a manifest as a side effect. Until Spec 002, the only way to change a decision after `vegapunk init` was to edit the file by hand.

Agents drive Vegapunk through its command line (ADR-001, rule 5), and the adaptive interview of goal 005 will record its answers in the manifest. Both need a way to change a decision that validates it, writes the file safely, and never destroys what a person wrote by hand. This is the first time Vegapunk replaces a file that already exists in a managed repository, so the rule is a trust-boundary decision.

Spec 002 also adds a key, `detection.exclude`. ADR-004 rule 6 says a new key always means a new schema, but schema 0 has never been released: Spec 001 and Spec 002 both ship in v0.1, and schema 1 is reserved for the stable format.

## Considered options

1. **No command.** People and agents keep editing the TOML by hand. Nothing validates an edit until the next command reads the file, and every agent must know the format.
2. **Rewrite the manifest from its decisions, but only when the file is canonical:** byte for byte what Vegapunk would write for those decisions. Otherwise refuse and show the edit to make by hand.
3. **Edit the file in place, keeping comments and formatting,** with a format-preserving TOML library such as `toml_edit`. Edits always succeed, at the cost of a new dependency and a much larger surface for subtle formatting bugs.

## Decision

**Option 2: an explicit command rewrites a manifest only when the file is canonical.**

1. **Explicit.** Vegapunk changes an existing manifest only when a person or an agent runs a command whose purpose is that change. Never as a side effect.
2. **Canonical only.** A change already in effect writes nothing and succeeds, whatever the file looks like. Any other change parses the manifest, renders it again from its decisions, and compares the bytes. If they differ, Vegapunk writes nothing and shows the change to make by hand, worded by table and key so that it applies to any valid TOML form. It does not claim to know why the file differs.
3. **Never partial.** The new manifest goes through a new temporary file in `.vegapunk`, flushed to disk, and a rename, then `.vegapunk` is flushed. Vegapunk never writes a manifest larger than it reads (64 KiB).
4. **Same metadata or no change.** The new manifest keeps the old one's permission bits, set on the temporary file before any byte is written, so a private manifest is never briefly readable by others. Vegapunk refuses to replace a manifest that has other hard links, or whose owner or group differs from that of a file it creates, because a rename would silently change them. Access control lists, extended attributes, and file flags are not preserved.
5. **Honest outcomes.** A failure before the rename leaves the manifest as it was. A failure after it says that the change was made, and whether it may not survive a crash. Every change is idempotent, so running the same command again after any failure is safe.
6. **Nothing else.** The manifest is the only existing file Vegapunk replaces. Anything found at the temporary file's path is left alone and reported. Every other file is still never removed or replaced (001-FS-04). Vegapunk takes no lock: like every filesystem guarantee since Spec 001, these rules assume that no other process changes the project directory while a command runs, including a second Vegapunk command.
7. **Amendment to ADR-004 rule 6.** A new key means a new schema once that schema has been released. Before its first release, a schema may gain keys under the same number; the release notes of the first release describe the schema as released. Schema 0 is first released with v0.1 and includes `detection.exclude`. A development build that predates a key reports it as unknown, which is acceptable for builds that were never released.

## Consequences

### What gets easier

- Agents and the future interview record decisions with one validated command, and never need to write TOML.
- People keep full control: a manifest that differs from the canonical form is never overwritten.
- No new dependency; the canonical form already exists (001-MAN-06), so the rule reuses it.
- Callers have a simple recovery rule: after any failure, run the same command again.

### What gets harder

- A manifest with comments cannot be changed through the command. Its users edit it by hand, guided by the message.
- Any change to the canonical form, such as a new header comment, makes older manifests non-canonical. Schema 0 is unstable before v1.0, and release notes must say so.
- Exit code 3 no longer always means "nothing changed": the message says which.
- Two overlapping commands can lose one change. Nothing detects it.

## Confidence

**Medium.** The rule is simple and safe, but people may want comments in their manifest and the command at the same time. Revisit with a new ADR, for example adopting option 3, if that need appears, or adding a lock if concurrent commands become a real use, such as several agents in one repository.
