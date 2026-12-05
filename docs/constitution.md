# Vegapunk Constitution

These principles govern how Vegapunk is built. Each one states a **rule**, how it is **verified**, and the phase it **applies from**. A principle that cannot be verified does not belong here.

- **Automated** verification runs in the quality gates (`scripts/check`) on every change.
- **Review** verification is a question the reviewer of a change must answer explicitly.

## Approved principles

These principles were approved with Goal 001 (Foundation), except P12 to P14, approved on 2026-12-04. Those three restate product decisions the maintainer had already made: traceability is core to Vegapunk, the repository is where every tool reads its state, and acceptance criteria are never relaxed (decision D-026). Claude moved them here under the maintainer's standing delegation to decide what it can; the maintainer ratifies the change by merging it.

### P1 · Simplicity first

- **Rule:** implement the smallest solution that satisfies the requirements. Every module, file, and document has an owning requirement; anything without one stays out.
- **Verification:** review: "Which requirement needs this? Is there a smaller change that meets it?"
- **Applies from:** Phase 00.

### P2 · Rust native

- **Rule:** functionality that Vegapunk owns is implemented in Rust. First-party code contains no `unsafe` blocks. Non-test code never calls `unwrap`, `expect`, `panic!`, `unreachable!`, `todo!`, `unimplemented!`, `dbg!`, or `std::process::exit`, never indexes in a way that can panic, and never panics in a function that returns `Result`.
- **Verification:** automated: `unsafe_code = "forbid"` and the clippy lints in `Cargo.toml`, enforced by the clippy gate. Review: what no lint catches: `assert!` outside functions that return `Result`, and constructing `ExitCode` outside `src/error.rs`.
- **Applies from:** Phase 00.

### P3 · Vendor agnostic

- **Rule:** Vegapunk never requires a specific AI model, provider, coding agent, programming language, framework, database, infrastructure provider, or task tracker. Agnosticism is operational: no provider is a mandatory dependency, and from Phase 04 on, conformance tests show that at least two providers of each kind work through the same contract.
- **Verification:** automated: tests run with an empty environment, so no provider credentials or tools are present. Review: "Does this change make any provider mandatory?"
- **Applies from:** Phase 00. Conformance tests from Phase 04.

### P4 · Local first

- **Rule:** core functionality works without any cloud service. Vegapunk sends no telemetry and transmits no project information anywhere unless the user explicitly configures it.
- **Verification:** automated: `deny.toml` bans networking crates and `clippy.toml` forbids the standard library's sockets and name resolution, until an ADR allows them. Review: "Does this change send data anywhere?"
- **Applies from:** Phase 00.

### P5 · Deterministic core

- **Rule:** prefer deterministic mechanisms over probabilistic decisions wherever practical. Given the same inputs, the core produces the same results. [ADR-001](adr/001-deterministic-core.md) makes this stricter: the core never calls models.
- **Verification:** automated: tests assert exact output, for example the version line. Review: "Does this introduce non-determinism into the core? If so, is it recorded as evidence?"
- **Applies from:** Phase 00.

### P6 · Evidence over claims

- **Rule:** work is complete only when reproducible verification supports it. Every requirement ID appears in the name of a test that verifies it, or in the review evidence. A report never presents unimplemented or unverified work as done.
- **Verification:** automated: the test suite. Review: "Does every acceptance criterion cite a command, its output, or a CI run?"
- **Applies from:** Phase 00.

### P7 · Security by design

- **Rule:** external inputs, managed repositories, extensions, and agent outputs are untrusted. Invalid input never causes a panic. Vegapunk does not execute untrusted code until the execution policy of research track R07 exists. See [security.md](security.md).
- **Verification:** automated: property-based tests over arbitrary arguments, and the dependency policy in `deny.toml`. Review: "Which trust boundary does this change cross?"
- **Applies from:** Phase 00.

### P8 · Build vs. reuse

- **Rule:** investigate existing solutions before implementing significant infrastructure. Every direct dependency has a written justification.
- **Verification:** review: "Is every new dependency justified in a plan or ADR? For new infrastructure, which existing solutions were evaluated?"
- **Applies from:** Phase 00.

### P9 · Progressive autonomy

- **Rule:** autonomy increases only when evidence supports it. Every autonomy level, from assisted to autonomous, is a configuration, not a fixed product mode.
- **Verification:** review: "Does this change grant autonomy without the evidence the trust policy requires?"
- **Applies from:** Phase 04 (agent execution). Before then, Vegapunk executes nothing autonomously.

### P10 · No speculative abstractions

- **Rule:** introduce an abstraction, module, or extension point only when a concrete requirement needs it. Do not create empty modules or placeholders for future capabilities.
- **Verification:** review: "Is anything here unused by the current requirements?"
- **Applies from:** Phase 00.

### P11 · Dogfooding

- **Rule:** Vegapunk is developed with the methodology it will enforce: specifications with requirement IDs, acceptance criteria with evidence, decisions as ADRs, and an independent review before a specification closes.
- **Verification:** review: "Does this specification have a `review.md` written by someone other than the implementer?"
- **Applies from:** Phase 00. As capabilities ship, Vegapunk is used to build Vegapunk.

### P12 · Traceability

- **Rule:** for every item of work, Vegapunk can answer who did what (a person, an agent, or a policy) and what state it is in.
- **Verification:** review, from the first increment that records work items.
- **Applies from:** the Project Manifest increment.

### P13 · The repository is the source of truth

- **Rule:** Vegapunk state lives in the managed repository, in versioned, documented formats. External trackers are mirrors. Secrets and live execution state stay out of the repository.
- **Verification:** review, once an ADR fixes the storage model.
- **Applies from:** the Project Manifest increment.

### P14 · Acceptance criteria are never relaxed

- **Rule:** an executor may change its strategy but never relax approved acceptance criteria. Partial delivery is labeled partial, never accepted.
- **Verification:** review, then automated once Vegapunk verifies agent work (Phase 05).
- **Applies from:** Phase 03.

## Proportionality

The full methodology applies to each goal and to any high-risk change: one that touches a trust boundary, a public contract, or a dependency. It runs through inspection, requirements, specification review, design, task breakdown, incremental implementation, testing, adversarial review, acceptance verification, and documentation sync.

Low-risk changes, such as a typo fix or a test-only refactor, take a lighter path: a pull request that passes `scripts/check` and gets one review.

## Amendments

The constitution changes through a pull request approved by a maintainer. A change that affects code or a public contract also needs an ADR. Approving a proposed principle means moving it to the approved list in the same way.
