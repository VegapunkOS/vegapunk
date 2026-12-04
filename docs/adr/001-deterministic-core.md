# ADR-001: The core is deterministic and delegates model work to external agents

- **Status:** Accepted (2026-12-04)
- **Date:** 2026-12-03
- **Deciders:** Vegapunk maintainers
- **Related:** [Spec 000](../../specs/000-foundation/spec.md), [ADR-002](002-extensions-as-external-processes.md), roadmap phases 01–05, research tracks R07 (Security & Governance) and R08 (Agent Economics)

## Context

Several capabilities in the roadmap need language-model reasoning:

| Capability | Phase |
|---|---|
| Adaptive project interview (INC-03) | 01 |
| Ambiguity and omission detection in specifications (SPC-03) | 03 |
| Implementation planning (SPC-04) | 03 |
| Independent evaluation of agent work (VER-09) | 05 |
| Failure classification (LRN-02) | 07 |

The roadmap also states that phases 01–03 must be usable with any coding agent before Vegapunk has its own agent runner (Phase 04), and Spec 000 requires the CLI to work without API keys (AC-006). The roadmap does not say how model-dependent capabilities work under those constraints.

There are two ways to provide model reasoning: Vegapunk calls model providers itself, or it delegates that work to the coding agents users already run (Claude Code, Codex, OpenCode, and others). Those agents already handle model selection, authentication, tool use, context management, and billing.

This decision is needed now because it determines whether the core needs a provider abstraction, whether credentials ever enter the Vegapunk process, and whether R08 blocks the early phases.

## Considered options

1. **Direct model access.** Vegapunk includes a provider abstraction and calls model APIs for the capabilities above.
2. **Delegation.** Vegapunk never calls models. It prepares the inputs, defines the expected output, delegates the reasoning to an external agent, and validates the result deterministically.
3. **Hybrid.** Deterministic by default, with an optional built-in model client for selected capabilities.

## Decision

**Option 2: the core is deterministic and delegates all model work to external agents.**

The decision implies these rules:

1. The Vegapunk core never sends requests to a model provider and never reads, stores, or forwards model API credentials.
2. Every capability that needs model reasoning has three parts:
   1. Deterministic preparation: Vegapunk selects the context, writes the instructions, and defines the expected output schema.
   2. Delegated reasoning: an external agent does the work.
   3. Deterministic validation: Vegapunk checks the agent's output against the schema and the task's constraints. Output that fails validation is rejected, never repaired silently.
3. Before Phase 04, the agent is the one the user is already running. Vegapunk ships portable instructions (AGENTS.md sections and Agent Skills) that teach that agent how to drive Vegapunk.
4. From Phase 04 on, Vegapunk can also invoke agents itself through the agent contract. [ADR-002](002-extensions-as-external-processes.md) governs how agent adapters are integrated.
5. Every capability is fully usable non-interactively through the CLI, with flags, files, or standard input. The CLI is the interface agents use. Interactive prompts are a convenience layer over the same operations, never the only way in.
6. Given the same repository state, configuration, and agent outputs, the core produces the same results. Non-determinism exists only in agent outputs, which are recorded as evidence.

Option 3 is rejected because a "small" built-in client tends to grow into the provider abstraction that option 1 requires, and it brings credentials into the core process. If a capability ever needs direct model access, it can arrive as an extension under ADR-002: a separate process that holds its own credentials, which keeps the core free of them.

## Consequences

### What gets easier

- Everything except the delegated reasoning works offline and without API keys.
- No model credentials live in the Vegapunk process. The attack surface is smaller, and R07 has less to cover.
- There are no provider SDKs to maintain. New models become available as soon as the agents support them.
- Agnosticism follows from the architecture: users switch agents, and Vegapunk never needs to know about providers.
- The core can be tested exhaustively without simulating model behavior.
- R08 no longer blocks phases 01–03, because agents incur and report the costs.

### What gets harder

- The quality of model-assisted features depends on the agent the user chooses.
- Vegapunk must define, version, and validate an output schema for every delegated task. This is real, ongoing work.
- Routing selects agents and the model options an agent exposes, not raw models. Fine-grained cost control is limited to what agents expose (MUL-10).
- Cost and token accounting depend on what each agent reports. Capability negotiation (EXE-02) must declare when that information is unavailable rather than estimate it.
- Starting an agent process costs more latency than a direct API call. This matters for very small tasks.
- Before Phase 04, model-assisted flows need a human-driven agent session. Unattended clarification or planning waits for the agent runner.

## Confidence

**High for phases 00–04.** Every capability in those phases can be built as preparation, delegation, and validation. Rule 5 is also good CLI design independently of this decision.

**Medium for Phase 05 and later.** The independent evaluator (VER-09) can be a second agent invocation with a different role, which this ADR allows. Agent economics at that scale are still unknown.

Revisit this decision with a new ADR if:

- A required capability cannot be achieved through any agent contract.
- R08 shows that the overhead of agent delegation makes a core capability economically unviable.
- Users demonstrably need Vegapunk's model-assisted features without running any coding agent.
