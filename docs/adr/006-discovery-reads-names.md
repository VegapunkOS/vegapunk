# ADR-006: Discovery learns from names, reads only named files, and never runs anything

- **Status:** Proposed
- **Date:** 2026-12-05
- **Deciders:** Vegapunk maintainers (decided by Claude under the maintainer's delegation; ratified when merged)
- **Related:** [Spec 003](../../specs/003-repository-discovery/spec.md), [Spec 001](../../specs/001-project-manifest/spec.md), [security baseline](../security.md) sections 4 and 5, research [R07](../research/R07-security-governance.md) sections 7 and 10, [ADR-001](001-deterministic-core.md)

## Context

Detection (Spec 001) and discovery (Spec 003) cross the boundary between Vegapunk and the managed repository, whose content is untrusted ([docs/security.md](../security.md), section 3). Spec 003 is the first to look at Git metadata, which that boundary listed as not read, and to report files written for coding agents.

Three facts shape the decision:

- Running a tool in a repository can run code the repository controls. Git applies the repository's own configuration, and some settings run programs; builds and package managers run scripts.
- Git's configuration can hold credentials, for example in remote URLs.
- Instructions for agents, and most documents, are text aimed at people or agents. Reading them to report on them would put untrusted instructions into Vegapunk's output for no gain.

Later specs, such as the project doctor and capability profiles, will want more facts. Without a rule, each could widen what Vegapunk reads one file at a time.

## Considered options

1. **Run `git` and other tools** to ask for facts. Accurate, but it runs repository-controlled configuration and code, which the security baseline forbids until an execution trust policy exists, and it adds a dependency on tools being installed.
2. **Read configuration files freely,** such as `.git/config` or CI files, to report richer facts. It exposes credentials and untrusted text, and each new file widens the boundary.
3. **Learn from names, and read a file only when a specification names it and its exact use.** Fewer facts, but the boundary stays small and auditable.

## Decision

**Option 3: detection and discovery learn from entry names, types, and places, and read a file only when a specification names the file and what is taken from it.**

1. **Names first.** A fact is proven by an entry with a given name, of a given type, in a given place. The tables in [docs/project.md](../project.md) list every such marker.
2. **Named reads only.** Vegapunk reads a file's content only where a specification names the file and the use: today the root `Cargo.toml` and `package.json`, for workspace declarations (Spec 001), and `.git/HEAD`, for the branch (Spec 003). Every read is bounded, of a regular file checked on the open handle.
3. **Nothing runs.** Detection and discovery never run a program, Git included, and never load configuration that the repository controls.
4. **Git through `HEAD` only.** Of Git's metadata, Vegapunk reads `.git/HEAD` and nothing else: never `.git/config`, remote URLs, references, objects, hooks, or logs. The content of a `.git` file is never read or followed.
5. **Reported files stay unread.** Vegapunk reports that agent instructions, documents, and CI or tool configuration exist; it does not read them.
6. **Validated before shown.** A value taken from a file is shown only when it matches a strict grammar, such as a valid branch name. Anything else is reported as unknown and never echoed.
7. **Hidden directories at fixed paths.** Vegapunk lists a hidden directory only at a path a specification names, looks there only for the names its tables give, and bounds the listing with a limit of its own, so that a hidden directory cannot change what the rest of detection finds.

Changing any of these rules needs a new ADR.

## Consequences

### What gets easier

- The repository boundary stays auditable: one list of markers and one list of files whose content is read.
- Discovery never reads the files that hold credentials, such as Git's configuration, and the only value it shows from a file is a valid branch name. A branch name is still text the repository chose: the rule bounds its form, not its meaning.
- Discovery works on any machine, with or without Git installed, and gives the same result on the same tree.

### What gets harder

- Some facts need contents: tools configured inside `pyproject.toml` or `package.json`, the remote's host, the default branch. Each needs a specification that names the file and the use, under rule 2, or a new ADR.
- Name-based facts can be wrong: a `.git` file need not belong to Git, and an empty `ci.yml` is still CI. Reports call them observations, and goal 006 judges them.

## Confidence

**High** for rules 3 to 6, which follow from the security baseline and research R07. **Medium** for rule 2's limit to named files: revisit with a new ADR if later increments need contents often enough to justify a general, sandboxed reader.
