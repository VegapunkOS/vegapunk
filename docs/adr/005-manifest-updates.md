# ADR-005: Vegapunk changes a manifest only through an explicit command, and only when the file is canonical

- **Status:** Proposed
- **Date:** 2026-12-04
- **Deciders:** Vegapunk maintainers (decided by Claude under the maintainer's delegation; ratified when merged)
- **Related:** [Spec 002](../../specs/002-project-configuration/spec.md), [ADR-004](004-project-manifest.md) rule 7, [ADR-001](001-deterministic-core.md) rule 5

## Context

ADR-004 makes `.vegapunk/project.toml` the record of a project's decisions, and its rule 7 says Vegapunk never rewrites a manifest as a side effect. Until Spec 002, the only way to change a decision after `vegapunk init` was to edit the file by hand.

Agents drive Vegapunk through its command line (ADR-001, rule 5), and the adaptive interview of goal 005 will record its answers in the manifest. Both need a way to change a decision that validates it, writes the file safely, and never destroys what a person wrote by hand. This is the first time Vegapunk replaces a file that already exists in a managed repository, so the rule is a trust-boundary decision.

## Considered options

1. **No command.** People and agents keep editing the TOML by hand. Nothing validates an edit until the next command reads the file, and every agent must know the format.
2. **Rewrite the manifest from its decisions, but only when the file is canonical:** byte for byte what Vegapunk would write for those decisions. If someone added comments or changed the formatting, refuse and show the edit to make by hand.
3. **Edit the file in place, keeping comments and formatting,** with a format-preserving TOML library such as `toml_edit`. Edits always succeed, at the cost of a new dependency and a much larger surface for subtle formatting bugs.

## Decision

**Option 2: an explicit command rewrites a manifest only when the file is canonical.**

1. Vegapunk changes an existing manifest only when a person or an agent runs a command whose purpose is that change. Never as a side effect.
2. Before writing, it parses the manifest, renders it again from its decisions, and compares the bytes. If they differ, the file was edited by hand: Vegapunk writes nothing, says so, and shows the exact change to make by hand.
3. The new manifest goes through a temporary file in `.vegapunk` and a rename, flushed to disk, so it is never partially written.
4. A change that would not change the decisions writes nothing.
5. The manifest is the only existing file Vegapunk replaces. Every other file is still never removed or replaced (001-FS-04).

## Consequences

### What gets easier

- Agents and the future interview record decisions with one validated command, and never need to write TOML.
- People keep full control: a manifest they edited by hand is never overwritten.
- No new dependency; the canonical form already exists (001-MAN-06), so the rule reuses it.

### What gets harder

- A manifest with comments cannot be changed through the command. Its users edit it by hand, guided by the message.
- Any change to the canonical form, such as a new header comment, makes older manifests non-canonical. Schema 0 is unstable, and release notes must say so.

## Confidence

**Medium.** The rule is simple and safe, but people may want comments in their manifest and the command at the same time. Revisit with a new ADR, for example adopting option 3, if that need appears.
