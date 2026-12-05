# Roadmap

Vegapunk is built in small vertical increments. Each increment must end with working software, acceptance tests, documentation, and a reproducible demonstration. An increment is not finished because its files exist. It is finished when its acceptance criteria pass with evidence.

Research continues in parallel with engineering. A capability that depends on an open research question waits for that answer. Nothing else does.

Version numbers and ordering are provisional. They are not dates or release commitments.

## 1. Increments

Each goal produces one specification under `specs/`. Spec numbers start at 000, so goal *N* implements spec *N − 1*.

| Goal | Spec | Increment | Status |
|---|---|---|---|
| 001 | [000](../specs/000-foundation/spec.md) | Foundation | Done ([#1](https://github.com/VegapunkOS/vegapunk/pull/1)) |
| 002 | [001](../specs/001-project-manifest/spec.md) | Project Manifest, with technology and layout detection | Done ([#2](https://github.com/VegapunkOS/vegapunk/pull/2)) |
| 003 | [002](../specs/002-project-configuration/spec.md) | Project Configuration: excluded directories and `vegapunk config` | Done ([#3](https://github.com/VegapunkOS/vegapunk/pull/3)) |
| 004 | [003](../specs/003-repository-discovery/spec.md) | Repository Discovery | In review ([#4](https://github.com/VegapunkOS/vegapunk/pull/4)) |
| 005 | [004](../specs/004-adaptive-inception/spec.md) | Adaptive Project Inception | In review ([#5](https://github.com/VegapunkOS/vegapunk/pull/5)) |
| 006 | [005](../specs/005-project-doctor/spec.md) | Project Doctor | In review ([#6](https://github.com/VegapunkOS/vegapunk/pull/6)) |
| 007 | 006 | Capability Profiles | Planned |
| 008 | 007 | Engineering Checks | Planned |
| 009 | 008 | Requirement & Specification Engine | Planned |
| 010 | 009 | Task Contracts & Dependency Graph | Planned |

External agent integration is evaluated after goal 010.

## 2. Phases

Phases group the increments by capability. Component IDs, such as INC-01, are referenced by specifications and ADRs.

### Phase 00 · Foundation

- **Goal:** establish the conditions under which Vegapunk is developed.
- **Components:**
  - product definition,
  - constitution,
  - Rust bootstrap,
  - CLI foundation,
  - typed errors and exit codes,
  - quality gates,
  - security baseline,
  - decision registry.
- **Definition of done:** the project compiles, runs from a clean installation, passes its quality gates, and documents its security boundaries. It does not connect to any AI model.
- **Moved out:** the compatibility policy and the release pipeline moved to the Project Manifest increment. Neither means anything until the first persisted contract exists. Until then, installing from source is enough. Spec 001 defines the compatibility policy ([ADR-004](adr/004-project-manifest.md)) and moves the release pipeline again, to the increment before the v0.1 release.
- **Decisions that shape every later phase:** [ADR-001](adr/001-deterministic-core.md) (deterministic core), [ADR-002](adr/002-extensions-as-external-processes.md) (extensions as external processes), and [ADR-003](adr/003-exit-code-contract.md) (exit codes). All three are accepted.

### Phase 01 · Project Inception

- **Goal:** let Vegapunk understand and configure a new or existing project.
- **Components:**
  - INC-01 project manifest,
  - INC-02 project discovery,
  - INC-03 adaptive interview,
  - INC-04 non-interactive initialization,
  - INC-05 architecture decisions,
  - INC-06 repository integration,
  - INC-07 capability detection,
  - INC-08 project doctor,
  - INC-09 safe updates,
  - INC-10 legacy adoption.
- **Definition of done:** Vegapunk can initialize an empty project and adopt an existing one. It identifies what it knows and what it does not, preserves the user's decisions, and does not modify source code without authorization.
- **Scope of goal 002 (maintainer, 2026-12-04):** the Project Manifest increment also detects the technologies and the layout of an existing repository, from file names and workspace declarations, which is the first slice of INC-02 and INC-07. When the files do not settle the layout, Vegapunk asks through the exact command that answers it, never through an interactive prompt. Goal 004 (Repository Discovery) keeps the deeper discovery: CI, tests, conventions, and architecture.
- **Scope of goal 003 (decided under the maintainer's delegation, 2026-12-04):** the Project Configuration increment records the decisions detection cannot make: directories excluded from detection, in the manifest's `detection.exclude`, and a `vegapunk config` command that changes the layout and the exclusions safely ([ADR-005](adr/005-manifest-updates.md)). Profiles, policies, and per-user settings stay with later goals.
- **Security gate for goal 004 (R07):** discovery reads files and runs nothing, Git included, and records no secrets ([security baseline](security.md), section 5).
- **Scope of goal 004 (decided under the maintainer's delegation, 2026-12-05):** the Repository Discovery increment reports, beside the components, the repository's version control with its branch, CI, test configuration, code-quality tools, agent instructions, and documents, learned from names and from `.git/HEAD` alone ([ADR-006](adr/006-discovery-reads-names.md)). Judging those findings is goal 006's; tools configured inside other files, frameworks, and databases stay with later goals.
- **Scope of goal 005 (decided under the maintainer's delegation, 2026-12-05):** the Adaptive Project Inception increment adds `vegapunk init --interactive`, which asks only what the options and the files leave open (the name, directories to exclude, and the layout) and ends by running its equivalent command ([ADR-007](adr/007-questions-only-when-asked.md)); suggests exclusions by directory name; and ships an Agent Skill, `skills/vegapunk/SKILL.md`, so that a coding agent can run the same adoption with a person (ADR-001, rule 3). Asking what the project is waits for goal 007 and research R03, which define the answers; the task tracker and the coding agent wait for phases 03 and 04.
- **Scope of goal 006 (decided under the maintainer's delegation, 2026-12-05):** the Project Doctor increment adds `vegapunk doctor`, whose exit code 0 certifies that the manifest is valid, the layout decided, and nothing left behind by an interrupted command, and whose other checks are advice: the form of the manifest, a recorded layout that disagrees with detection, incomplete detection, exclusions without effect, and whether discovery saw version control, a README, a license, CI, and agent instructions ([Spec 005](../specs/005-project-doctor/spec.md)). Whether a project must have those, and everything that depends on what it is, such as tests or a 404 page, waits for capability profiles (goal 007) and research R03.

### Phase 02 · Engineering Standards

- **Goal:** catch the requirements that agents usually omit, through capability profiles.
- **Components:**
  - STD-01 capability registry,
  - STD-02 applicability,
  - STD-03 requirement catalog,
  - STD-04 project policies,
  - STD-05 checklist resolution,
  - STD-06 check interface,
  - STD-07 exceptions,
  - STD-08 standards report,
  - STD-09 profile versioning.

  The first profiles are Core, Public Web, and SEO.
- **Definition of done:** a project automatically identifies the requirements that apply to it and runs them when a checker exists. It distinguishes violations from pending verifications and from controls that do not apply.

### Phase 03 · Specification & Task Engineering

- **Goal:** turn human intent into executable, verifiable units of work.
- **Components:**
  - SPC-01 requirement model,
  - SPC-02 specification,
  - SPC-03 clarification,
  - SPC-04 planning,
  - SPC-05 task contracts,
  - SPC-06 dependency graph,
  - SPC-07 task lifecycle,
  - SPC-08 repository tracker,
  - SPC-09 tracker interface,
  - SPC-10 traceability,
  - SPC-11 context resolver,
  - SPC-12 change management.

  Methodologies such as EARS are supported, never required.
- **Definition of done:** a user can define a feature, split it into tasks, set dependencies, identify acceptance criteria, and give an agent the context it needs, even if they still run the agent by hand.

### Phase 04 · Single Agent Execution

- **Goal:** execute one task reliably with any compatible agent.
- **Components:**
  - EXE-01 agent interface,
  - EXE-02 capability negotiation,
  - EXE-03 process supervisor,
  - EXE-04 execution workspace,
  - EXE-05 execution state,
  - EXE-06 task runner,
  - EXE-07 event stream,
  - EXE-08 cancellation,
  - EXE-09 recovery,
  - EXE-10 resource limits,
  - EXE-11 first agent adapter,
  - EXE-12 second agent adapter.
- **Precondition:** file, secret, permission, and network boundaries are defined and tested (R07) before any agent runs with access to code or tools.
- **Definition of done:** a task can be executed, cancelled, interrupted, and recovered. A second agent receives the same contract without changes to the Vegapunk core.

### Phase 05 · Verification & Trust

- **Goal:** show that what an agent produced satisfies the original intent.
- **Components:**
  - VER-01 evidence contract,
  - VER-02 evidence registry,
  - VER-03 verification runner,
  - VER-04 acceptance scenarios,
  - VER-05 quality gates,
  - VER-06 architecture checks,
  - VER-07 feature map,
  - VER-08 runtime verification,
  - VER-09 independent evaluator,
  - VER-10 regression detection,
  - VER-11 evidence report,
  - VER-12 trust policy.
- **Definition of done:** Vegapunk can complete a real task end to end. It rejects the result if the agent delivers incorrect code, insufficient evidence, or an unauthorized change.

This phase is the first MVP of Vegapunk as an agentic software factory. Earlier phases are useful products on their own.

### Phase 06 · Multi-Agent Execution

- **Goal:** parallelize work without losing reliability.
- **Components:**
  - MUL-01 scheduler,
  - MUL-02 concurrent execution,
  - MUL-03 resource ownership,
  - MUL-04 leases and recovery,
  - MUL-05 workspace isolation,
  - MUL-06 conflict detection,
  - MUL-07 integration queue,
  - MUL-08 combined verification,
  - MUL-09 adaptive concurrency,
  - MUL-10 agent routing.

  Concurrency grows progressively, gated on quality, recovery, and cost.
- **Definition of done:** several agents can implement independent tasks, recover interrupted work, and detect incompatibilities before their changes are integrated.

### Phase 07 · Continuous Learning

- **Goal:** turn recurring failures into permanent improvements.
- **Components:**
  - LRN-01 failure registry,
  - LRN-02 failure classification,
  - LRN-03 knowledge registry,
  - LRN-04 skill registry,
  - LRN-05 eval scenarios,
  - LRN-06 baseline comparison,
  - LRN-07 promotion gates,
  - LRN-08 rollback,
  - LRN-09 garbage collection,
  - LRN-10 knowledge transfer.
- **Definition of done:** a reproducible failure can produce an improvement proposal. The proposal is evaluated against previous behavior and promoted only if it meets the agreed criteria without weakening critical controls.

### Phase 08 · Production Operations

- **Goal:** extend Vegapunk from development into operating software.
- **Components:**
  - OPS-01 release policies,
  - OPS-02 environment management,
  - OPS-03 deployment adapters,
  - OPS-04 operational verification,
  - OPS-05 incident management,
  - OPS-06 rollback and recovery,
  - OPS-07 operational observability,
  - OPS-08 maintenance tasks.

  Automatic deployment to real environments needs its own authorization and security boundary.
- **Definition of done:** a verified change is released under a declared release policy, deployed to a declared environment through an adapter that needs explicit authorization for that environment, confirmed by operational verification, and rolled back on request or on failure. Incidents and maintenance tasks enter the same task lifecycle as development work, with evidence.

### Phase 09 · Ecosystem & Scale

- **Goal:** broaden adoption without compromising the simplicity of the core.
- **Components:**
  - ECO-01 adapter documentation,
  - ECO-02 community extensions,
  - ECO-03 compatibility testing,
  - ECO-04 multi-platform distribution,
  - ECO-05 remote workers,
  - ECO-06 multi-project management,
  - ECO-07 enterprise integrations,
  - ECO-08 additional interfaces (TUI, API, web).

  Not all of these will necessarily be built. Third parties should be able to add integrations without modifying the Rust core.
- **Definition of done:** a third party builds, tests, and publishes an adapter or extension against the documented protocols, and the compatibility suite shows that it works, without any change to the Rust core. Vegapunk is distributed for every tier-1 platform, and one installation manages several projects.

## 3. Releases

Provisional, and subject to change.

| Version | Name | Content |
|---|---|---|
| v0.1 | Project Foundation | CLI, initialization, configuration, and diagnostics: specs 000–005. The release pipeline is built in the increment before this release. |
| v0.2 | Engineering Standards | Profiles, checklists, policies, and basic verification |
| v0.3 | Specification Engine | Specifications, tasks, dependencies, and traceability |
| v0.4 | Agent Runner | Controlled execution of interchangeable agents |
| v0.5 | Software Factory MVP | End-to-end execution with independent verification |
| v0.6 | Parallel Factory | Multi-agent coordination and controlled integration |
| v0.7 | Learning Factory | Evaluations and continuous improvement |
| v0.8 | Operational Factory | Deployment, maintenance, and operations |
| v0.9 | Extensible Factory | Adapter ecosystem and additional capabilities |
| v1.0 | Vegapunk OS | Stable contracts, with security and reliability demonstrated |

## 4. Open research

The full research record lives outside this repository. Reports delivered in English Markdown are kept in [research](research/README.md) as inputs. Conclusions enter as ADRs and specifications.

| Track | Topic | Blocks |
|---|---|---|
| R07 | Security & Governance | Delivered on 2026-12-05 as a candidate design ([report](research/R07-security-governance.md)). Until an ADR adopts its candidate decisions: running project tools, extensions, or agents; credential access; the decision and autonomy model ([security baseline](security.md#6-decisions-waiting-on-r07), section 6) |
| R08 | Agent Economics | Automatic model or agent selection, retries, and concurrency |
| R09 | State of the Market (build vs. buy) | Each significant component that overlaps with an existing project, including PlanDB, Furrow, AgentField, SWE-AF, and CodeAF. These remain candidates, never mandatory dependencies. |
| R10 | Blueprint & Rust Design | Stable public contracts, persistence, and distributed architecture |

Open product decisions are listed in [architecture.md](architecture.md#2-architecture-decisions).
