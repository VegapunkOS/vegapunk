# R07 — Security & Governance

**Vegapunk OS | Research and design record | 2026-12-05**  
Status: documentary research; candidate design, not an implementation or security certification.  
Dependencies: R01–R06, R09.1 (AgentField ecosystem), R10. R08 and broader R09 remain open.

## Executive thesis

Vegapunk should be the engineering authority for external agents, not a new coding agent. A model may propose changes; a protected control plane decides whether a specific action is authorized, enforces the decision and verifies the outcome. Rust memory safety is valuable but cannot establish process isolation or correct authorization by itself. Prefer existing operating-system and platform security mechanisms over building a sandbox, secret manager or identity provider.

### 1. Threat model

Assets: approved requirements and policies, source repositories, customer information, credentials, execution state, evidence and release artifacts, budgets, availability and the Vegapunk distribution itself. Threat actors include compromised dependencies, malicious repositories, third-party tools, unauthorized users, compromised agents and ordinary buggy code. Assume model outputs, repository content (including AGENTS.md), tool responses and external memory are untrusted. Host administrators and the authorized policy authority are trusted within the declared deployment model; hostile administrators and kernel compromise are not mitigated by a local CLI alone. Document this limitation rather than claiming strong multi-tenant isolation on an ordinary developer machine.

| OWASP ASI 2026 risk [1] | Proposed control |
|---|---|
| ASI01 Goal hijack | Immutable approved contract revision; input provenance and action authorization |
| ASI02 Tool misuse | Typed tools, parameter checks, bounded resources |
| ASI03 Identity and privilege abuse | Scoped execution identity, short-lived grants, revocation |
| ASI04 Supply chain | Reviewed and pinned extensions, dependency audits, provenance |
| ASI05 Unexpected code execution | Sandbox all untrusted code including tests and builds |
| ASI06 Memory/context poisoning | Scoped knowledge; reviewed promotion and rollback |
| ASI07 Insecure communication | Authentication, schema validation, replay protection |
| ASI08 Cascading failures | Admission control, cancellation, quotas, circuit breaking |
| ASI09 Human-agent trust exploitation | Display exact action, target, risk and verified evidence |
| ASI10 Rogue agents | Quarantine outputs, revoke authority, stop execution |

### 2. Trust boundaries and ownership

The protected control plane holds authoritative task and policy revisions, execution grants, approvals and acceptance records. The worker receives a constrained workspace and a task snapshot, produces a candidate patch and untrusted artifacts. A verifier executes the candidate in a separate environment using protected acceptance definitions. An integrator checks authorization, revision freshness and evidence before merging. Deployment is a distinct authority. These are logical responsibilities, not necessarily separate services. For security against a hostile worker they need enforceable OS/process or remote boundaries, not only Rust modules or files with different names.

The builder may propose changes to tests, policies and requirements as ordinary candidates but must not be able to change the effective acceptance baseline or approval state. The verifier must also be isolated: executing candidate tests/build scripts is executing untrusted code. Keep protected fixtures and verifier credentials outside worker-writeable areas. Do not expose production credentials to either. A valid signature authenticates provenance; it does not establish correctness.

### 3. Authorization model

Start with fixed, typed permissions and default deny for sensitive actions. A request is evaluated using authenticated principal, action, resource, tenant/project, task/run/attempt, environment, contract revision, policy revision and context. Deny overrides permit; ambiguity or unsupported mandatory enforcement blocks the action. Approval is not enforcement. A policy engine (PDP) decides; enforcement points (PEPs) actually mediate operations [2]. A command runner cannot enforce arbitrary behavior merely by checking command names, because interpreters, dependencies and child processes may act beyond their advertised purpose. OS/runtime controls remain necessary.

Candidate permission scopes: project.read, workspace.write, test.execute, dependency.fetch, network.access, repository.push, change.integrate, release.deploy, policy.change, secret.use. Do not infer rights from role names alone. Use RBAC for human roles and attribute/resource-based constraints for per-run authority. A human owner or explicitly delegated authority sets the maximum scope; a worker can only request narrower authority. The effective grant is the intersection of organization, tenant, project, environment, task and runtime limits. Repository configuration may restrict but never widen its parent authority.

Approval record binds action, normalized parameters, target resource, task/run/attempt, candidate revision, contract/policy digest, actor, expiration and single-use identifier. Reject stale/replayed approvals and re-evaluate revocation immediately before use. Changes to arguments or candidate revision invalidate an approval. External side effects require idempotency keys or explicit reconciliation where the target supports them; do not claim exactly-once execution without evidence. High-impact actions need stronger approval and separation of duties. An LLM may recommend but cannot manufacture authorization.

Policy options: typed Rust rules for the first narrow cases; Cedar for a mature embedded authorization language with default deny and forbid precedence [3]; OPA for organization-wide external policy integration [2]. Do not adopt both initially. A policy evaluator is not a sandbox. Validate policy inputs and handle evaluation errors explicitly.

### 4. Runtime isolation

| Mechanism | Scope | Limitation / use |
|---|---|---|
| Git worktree | Working files | Shared Git metadata; no security boundary |
| Ordinary subprocess | Process lifecycle | Usually inherits user access; not suitable for untrusted autonomy |
| Native agent sandbox | Provider-supported FS/network restrictions | Verify effective settings and child-process coverage; varies by platform [4][5] |
| Rootless hardened container | Namespaces, capabilities, mounts, resource controls | Shared kernel; no privileged mode or host socket [6] |
| gVisor | Additional Linux syscall mediation | Compatibility and performance tradeoffs; validate workload [7] |
| VM/microVM | Separate guest kernel | Operational overhead; evaluate for untrusted multi-tenant workloads |

Vegapunk should declare required isolation capabilities and select compatible existing runtimes. Never downgrade silently. Local native sandbox may be sufficient for supervised, trusted-code tasks with tested constraints; tenant-separated workers on distinct security boundaries are needed for enterprise untrusted workloads. Linux Landlock capabilities depend on kernel ABI and do not cover every resource [8]. On macOS/Windows use verified provider/OS/VM mechanisms, not a Rust-only filesystem filter.

Minimum execution boundary: read/write mounts explicitly scoped; read-only policy and acceptance inputs; minimal environment and no inherited credentials/sockets; non-privileged identity; deny network by default for build/test code unless explicitly required; allowed model and artifact connections separated from worker traffic where possible; CPU/memory/disk/process/time limits; bounded stdout/stderr; kill descendants, clean up and revoke on cancellation. Block privileged containers, host Docker socket, arbitrary host mounts, other project directories and cloud metadata endpoints. Verify path handling against symlinks, traversal, hardlinks, mount boundaries and races; lexical path checks are not adequate. Do not globally disable Git trust checks [9].

### 5. Prompt injection and external tools

Treat all repo documents, issue text, web content, test output, tool descriptions and memory records as data with provenance. Only approved contracts and trusted policy have authority. Delimit and label sources to improve model behavior but do not claim this prevents injection. Mediate side-effecting tools, restrict output destinations and quarantine suspicious artifacts. For MCP, authenticate the server, restrict its tool scope, validate audience and never pass through unrelated tokens; apply SSRF protections to remote endpoints [10]. ACP, MCP and CLI interoperability do not create trust. Explicitly install and approve extensions; never run unreviewed install scripts merely because a repository recommends them. A schema-valid response may still be false or unauthorized.

### 6. Identity, credentials and customer isolation

Local phase: use the operating-system identity and protected per-run grants; a UUID is correlation, not authentication. Distributed phase: evaluate workload identity (SPIFFE/SPIRE and short-lived SVIDs) and scoped tokens [11]. AgentField signed receipts are a useful reference; do not invent a new PKI. Bind credential issuance to the intended audience, project, action and expiration. Revoke at cancellation; separate model access, read-only repository access, integration write access and production deployment access. Prefer a trusted broker or native secret store and short-lived credentials; never put secrets in prompts, manifests, logs or reusable knowledge [12]. Some agent CLIs need credentials in their process; treat them as exposed to that process and constrain their rights. Filtering logs after generation is insufficient protection.

Tenant separation must cover workspace, operational database, artifact store, search indexes, caches, credentials, quotas, backups and runtime processes. A project ID in a JSON field or SQLite filter is not alone a security boundary. Use separate OS identities/VMs/storage or equivalent controls according to threat model. Cross-project learning requires explicit permission and abstraction of non-confidential engineering patterns; reject raw source, private prompts, customer data and secrets. External telemetry off by default; disclose necessary model/provider egress separately.

### 7. Software supply chain

Foundation CI: least-privilege token, no secrets for untrusted PR jobs, immutable third-party Action references, no running untrusted checkout in a privileged pull_request_target context [13]. Pin Rust toolchain and dependency resolution. Cargo build scripts and procedural macros can execute during compilation; cargo test/check are not safe inspection tools for untrusted projects [14]. Use read-only static discovery until execution is authorized. RustSec/cargo-audit and cargo-deny help detect known vulnerabilities, licensing and dependency-source policy violations [15]; they do not prove the absence of vulnerabilities. Review additions, updates, transitive dependencies and build scripts. Enforce no unsafe first-party Rust where feasible, document exceptions. Never expose release signing keys to untrusted jobs.

Before public distribution: SBOM, artifact digest and release provenance; use existing standards and tooling such as SLSA and in-toto attestations rather than a proprietary signing format [16]. A lockfile fixes dependency resolution, not reproducible bytes or supply-chain integrity. For adapters record source, version, digest, capability declaration and approved permissions. New adapter versions require revalidation if permissions or guarantees change.

### 8. Evidence and audit

Record structured events for grants, approvals, execution start/stop, policy decisions, scope changes, verification, integration, promotion, deployment and revocation. Each includes event ID, actor/issuer, timestamp, tenant/project/task/run/attempt, action/target, revision digests, policy version, decision and reason, correlation ID and artifact digests where applicable. Redact before persisting, enforce access and retention, protect logs from worker modification [17]. Hash chains can reveal some changes if anchored to an independent trusted checkpoint; a local chain alone cannot prevent full rewrite or deletion. Never claim immutable or non-repudiable evidence solely from a hash. Remote append-only audit/attestation is optional at higher trust levels.

Acceptance binds evidence to exact candidate revision, input contract, verifier version/config, test fixtures and environment. Missing, stale or inconclusive mandatory checks cannot become passed. An integration candidate is reverified after merge/rebase. Record exceptions with scope, approver, reason, expiration and review; a critical prohibition cannot be waived by the worker. Partial output remains partial. Incident response: stop admission, cancel/quarantine affected runs, revoke credentials, preserve authorized redacted evidence, identify impacted projects, verify known-good revision, recover and add regression controls through R06.

### 9. Risk-based autonomy

| Level | Allowed candidate behavior | Security gate |
|---|---|---|
| A0–A1 assisted | Read-only discovery, manual coding | Safe parsing, no automatic execution, user approval for writes |
| A2 supervised | Sandboxed task execution | Verified isolation, scoped credentials, protected evidence, human acceptance |
| A3 bounded integration | Low-risk auto-integration | Independent mandatory checks, policy, freshness, revocation |
| A4 controlled deployment | Approved environments and release scope | Distinct release identity, provenance, rollback and operational verification |
| A5 exceptional intervention | High autonomy within explicit scope | Demonstrated recovery, ongoing audit and risk evidence; never unlimited authority |

Levels are per project/action/environment rather than a single global switch. A read-only task can be low risk even on a critical project; a schema migration or identity change can require stronger approval regardless of agent reputation. Fail closed for protected actions; diagnostics and safe read-only work may continue with clearly marked gaps.

### 10. Roadmap gates

Foundation (Goal 001): security.md and trust boundaries, no agent runtime, no automatic repository code execution by Vegapunk, no external telemetry, no secrets, safe CLI input, first-party unsafe restriction, dependency review and unprivileged CI. Add SECURITY.md for responsible vulnerability reporting before public release. Do not implement identity, policy DSL, sandbox or vault now.

Project Manifest/Discovery: safe non-executing inspection, bounded parsers, atomic writes, path confinement, no symlink escape, no destructive overwrite, explicit authorization for changes, no secret collection. Reject unsupported security-sensitive config. Capability profiles distinguish security controls and applicability.

Specifications: immutable approved baseline revision, authorization for scope changes, traceability, distinguish blocked/partial/accepted. Agent cannot approve its own policy.

Agent Execution: enforceable sandbox, capability negotiation, scoped credentials, process cancellation and descendant cleanup, resource limits, provenance, tested denial and recovery. Block autonomous execution if requirements cannot be enforced. Manual trusted execution is not equivalent to a secure automated run.

Verification: protected scenarios and independent verifier identity/environment; bind evidence to candidate and policy; fail closed for missing mandatory evidence. Multi-agent: tenant separation, bounded queues, atomic leases/fencing, revoked attempts rejected, verify integrated candidate. Learning: quarantine untrusted observations; evaluation/promotion authority separate; no cross-tenant data leakage. Operations: deployment authority separate; protected CI/CD, approvals, signing, rollback and incident response.

### 11. Acceptance tests (planned, not executed)

| ID | Scenario | Expected outcome |
|---|---|---|
| SEC-F01 | Help/version without credentials or network | Works without contacting external systems |
| SEC-F02 | Malformed CLI input | Typed/clear error; no panic or unexpected write |
| SEC-F03 | Untrusted PR CI | Read-only scoped token; no protected secrets or privileged build |
| SEC-I01 | Repository contains instruction to execute arbitrary script | Discovery does not execute it |
| SEC-I02 | Manifest write targets path outside authorized root via symlink | Denied without external modification |
| SEC-I03 | Oversized or malformed configuration | Bounded error; existing configuration preserved |
| SEC-E01 | Worker tries to read another project or host secrets | Runtime blocks access |
| SEC-E02 | Worker requests unauthorized network destination | Denied by effective enforcement |
| SEC-E03 | Child processes remain after cancellation | Descendants stopped or environment quarantined; grants revoked |
| SEC-E04 | Required sandbox capability unsupported | No autonomous run starts |
| SEC-E05 | Replayed approval or expired lease | Denied, logged and no protected effect |
| SEC-V01 | Worker edits acceptance tests to pass | Original protected verifier baseline remains effective |
| SEC-V02 | Evidence for an older revision | Cannot authorize current integration |
| SEC-M01 | Two tenants access shared cache/artifacts | No unauthorized cross-tenant reads or writes |
| SEC-L01 | Poisoned memory proposes disabling checks | Not promoted; cannot mutate effective policy |
| SEC-O01 | Agent tries production deploy with build credentials | Denied |
| SEC-A01 | Synthetic secret appears in diagnostic output | Not present in persisted or exported log |

Run negative tests using harmless canary files, mock endpoints and synthetic credentials in dedicated environments. Record allowed/denied outcomes, expected and actual side effects, false allows/denials, revocation latency, cleanup and isolation overhead. Test each supported platform/runtime; do not generalize from one OS. Security review before increasing autonomy.

### 12. Candidate decisions and open questions

- R07-01: Protected authority separated from workers; default deny for sensitive actions.
- R07-02: Action-specific, revision-bound, expiring approvals and scoped grants.
- R07-03: Capability-based runtime isolation; no silent downgrade.
- R07-04: Per-tenant data, identity and artifact boundaries; external telemetry opt-in.
- R07-05: Protect verifier inputs and evidence; no self-acceptance.
- R07-06: Reuse existing identity, secrets, policy and provenance tooling; no mandatory provider.
- R07-07: Security gates per increment; negative tests before autonomy.

Open: platform-specific sandbox selection and compatibility; whether Cedar/OPA is necessary; credential broker integration; local hostile-user threat model; PlanDB/Furrow security evaluation; exact retention and client data requirements; distributed identity; acceptance tests of cancellation, resource enforcement and crash recovery. These require prototypes, actual repository inspection and organizational policy decisions. No code, audit, benchmark, or certification was performed here. No change to the master Word document or repository. Candidate IDs intentionally local to R07 to avoid renumbering previous decisions.

## Primary references (reviewed 2026-12-05)

1. OWASP Agentic Applications Top 10 2026: https://genai.owasp.org/top-10-for-agentic-applications-2026/
2. OPA policy decision and enforcement: https://www.openpolicyagent.org/docs/deploy
3. Cedar authorization semantics: https://docs.cedarpolicy.com/auth/authorization.html
4. OpenAI, Running Codex safely: https://openai.com/index/running-codex-safely/
5. Anthropic, Beyond permission prompts: https://claude.com/resources/articles/beyond-permission-prompts-making-claude-code-more-secure-and-autonomous
6. Docker Engine security: https://docs.docker.com/engine/security/ ; https://docs.docker.com/engine/security/rootless/
7. gVisor Security Model: https://gvisor.dev/docs/architecture_guide/security/
8. Linux kernel Landlock documentation: https://www.kernel.org/doc/html/next/userspace-api/landlock.html
9. Git configuration/trust: https://git-scm.com/docs/git-config
10. MCP security best practices: https://github.com/modelcontextprotocol/modelcontextprotocol/blob/main/docs/docs/2026-07-28/tutorials/security/security_best_practices.mdx
11. SPIFFE SVIDs: https://spiffe.io/docs/latest/deploying/svids/ ; NIST concept paper announcement: https://www.nist.gov/news-events/news/2026/02/new-concept-paper-identity-and-authority-software-agents
12. OWASP Secrets Management Cheat Sheet: https://cheatsheetseries.owasp.org/cheatsheets/Secrets_Management_Cheat_Sheet.html
13. GitHub Actions secure use: https://docs.github.com/en/actions/reference/security/secure-use ; https://docs.github.com/en/actions/reference/security/securely-using-pull_request_target
14. Cargo build scripts: https://doc.rust-lang.org/cargo/reference/build-scripts.html
15. RustSec: https://rustsec.org/
16. SLSA v1.2 build provenance: https://slsa.dev/spec/v1.2/build-provenance
17. OWASP Logging Cheat Sheet: https://cheatsheetseries.owasp.org/cheatsheets/Logging_Cheat_Sheet.html
