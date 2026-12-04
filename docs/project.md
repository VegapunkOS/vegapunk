# Vegapunk projects

A Vegapunk project is a directory that contains the file `.vegapunk/project.toml`, the manifest. `vegapunk init` creates it, and `vegapunk project` reads it ([docs/cli.md](cli.md)). This document defines the manifest format and the rules Vegapunk uses to detect what a project is made of.

The decisions behind this format are recorded in [ADR-004](adr/004-project-manifest.md).

## Manifest

### Location and format

- The manifest is the file `.vegapunk/project.toml` in the project directory.
- It is UTF-8 [TOML](https://toml.io/en/v1.1.0) of at most 64 KiB.
- Everything Vegapunk keeps under version control in a project lives under `.vegapunk/`.

`vegapunk init` writes this file for a project named `acme`:

```toml
# Vegapunk project manifest. Format: docs/project.md in the Vegapunk repository.
schema = 0

[project]
name = "acme"
```

### Keys

| Key | Required | Value |
|---|---|---|
| `schema` | Yes | The integer `0`. See [compatibility](#compatibility). |
| `project.name` | Yes | The project name: 1 to 100 characters, no control characters, no leading or trailing whitespace. |
| `project.layout` | No | `"single"` (one project) or `"monorepo"` (several projects in one repository). Present only when someone decided it. |

Any other key or table, at any level, makes the manifest invalid. A typo is reported instead of being ignored, and a new key always means a new schema.

### Decisions only

The manifest records what a person, or an agent acting for one, decided: the name, and the layout when it was decided. What Vegapunk can detect from the repository, such as technologies, components, and a detected layout, is recomputed by every command and never written to the manifest, so it cannot go stale.

The manifest and everything under `.vegapunk/` never contain secrets, credentials, operational state, logs, or evidence.

Vegapunk never rewrites a manifest as a side effect. No command changes an existing manifest yet; edit it by hand. For example, to record a layout that detection cannot decide, add `layout = "monorepo"` or `layout = "single"` under `[project]`.

The same decisions always produce the same bytes, so `vegapunk init` is reproducible.

### Errors

An invalid manifest is reported with its path, the line and column when they are known, and the problem. Vegapunk checks `schema` before any other key, so a manifest written by a newer Vegapunk is reported as such:

```
error: invalid manifest .vegapunk/project.toml:1:10: schema 1 is not supported; this version reads schema 0
```

Messages never reproduce lines of the manifest. Keys and values quoted in a message have control characters escaped and are cut to 100 characters.

### Compatibility

- **Schema 0 is unstable.** Any 0.x release of Vegapunk may change it, and its release notes explain how to update existing manifests. A Vegapunk version reads only the exact schema it implements and rejects any other with a message that names both.
- **From schema 1, compatibility is guaranteed.** Schema 1 is declared when the format is stable, no later than Vegapunk 1.0. From then on, a release reads every schema from 1 up to its own, rejects newer ones with a message that asks to upgrade Vegapunk, and never moves a manifest to a newer schema except through an explicit command. Dropping support for a schema requires a new ADR.
- **The JSON report** of `vegapunk project --json` follows the same policy, with its own version number.
