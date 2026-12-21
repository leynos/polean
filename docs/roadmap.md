# Polean roadmap

Polean's product goal is to verify independently supplied invariants over
arbitrary pure Rego queries and explicit facts. The
[technical design](technical-design.md) and [ADR 0009][adr-0009] set that
direction. The closed `polean.tenant-write.v0` experiment remains the first
slice described by the [terms of reference](terms-of-reference.md); its six
atoms and five-fact abstraction do not define the product's semantic ceiling.
Polean currently contains bounded ingestion, the closed policy IR with its
verified canonical encoder, and the design fixtures. The tasks below record
delivered work and pending implementation without claiming a working verifier.

The GIST structure maps that goal to testable phase ideas, steps that validate
or falsify each idea, and review-sized tasks with dependencies and observable
success criteria. It promises no dates. Phase 2 completes E0 unchanged. Phase 3
starts E1 by checking generality across different fact domains, then completes
the v0 regression contract. Phase 4 supplies E2 reviewer replay; phase 5
supplies the release review. Existing task numbers remain stable for earlier
plans and decisions; dependencies, rather than numerical order, determine
execution. **After 2.3.3, start 3.3.1 before further release hardening.** The
[bootstrap ADR][adr-0001], [vocabulary](context.md), and
[validation record](../validation/README.md) establish the starting boundary.

Each delivery task includes relevant regression tests, documentation, and
machine-readable contract updates. Keep admission, model proof, trusted source
translation, and tested runtime agreement separate throughout. A passing model
proof neither authenticates request attributes nor certifies application
integration. Failure of a feasibility or acceptance gate requires a recorded
revise-or-stop decision; it does not authorize wider syntax or weaker assurance.

Language coverage and proof automation progress separately. Unimplemented
semantics produce `unsupported`; an admitted query whose invariant the
available proof strategy cannot settle produces `unknown`. Every success names
its language version, fact domain, assumptions, and invariant. Pure evaluation
uses explicit `input` and `data` facts without ambient I/O or nondeterministic
dependencies. User-authored invariants enter as declarative data, never as
submitted Lean, tactics, or executable plug-ins.

## 1. Establish a feasible closed-profile implementation boundary

Idea: if the selected tools expose complete admission and auditable proof
roots, a small pinned implementation can support the first workflow without a
new policy engine or a general-purpose proving platform.

This phase resolves uncertainties before production feature work. Preserve the
existing single Rust package, reserved Lean boundary, and independent design
validation rather than rebuilding the scaffold.

### 1.1. Ratify the assurance and release gates

Can the intended reviewer accept the designed trust boundary? The answer sets
the release claim and identifies decisions that must block later acceptance.
See technical-design.md §§1–2 and 13; terms-of-reference.md §§6–9.

- [x] 1.1.1. Record the first-profile assurance decision in an ADR.
  - See technical-design.md §§1–3 and 9; terms-of-reference.md §§1–5 and 8.2,
    A2–A3;
    context.md.
  - Success: the sponsor and reviewer accept the exact model-proof,
    trusted-frontend, and tested-agreement wording, with attribute provenance
    explicitly outside the theorem, or record a blocking rejection.
- [x] 1.1.2. Allocate owners and closure evidence for the open gates.
  - Requires 1.1.1.
  - See technical-design.md §13; terms-of-reference.md §§8–10, OQ1–OQ7; and
    [ADR 0001][adr-0001].
  - Success: the technical-design §13 prerequisites table names responsible
    roles for toolchain pins, admission, audit, sandbox, budgets,
    distribution, sponsor review, and unresolved provenance, and separates E0
    needs from public-release needs; the existing ISC licence is distinguished
    from the still-open dependency distribution decision.

### 1.2. Demonstrate that the selected tool boundaries are usable

Can a bounded spike enforce the closed grammar and inspect checked declarations
without executing submitted code? Its result either unlocks E0 or requires an
explicit design revision. See technical-design.md §§4–6 and 11–13.

- [x] 1.2.1. Pin a tested Rust, Regorus, Lean, and OPA compatibility tuple.
  - Requires 1.1.2.
  - See technical-design.md §§6 and 11;
    [ADR 0001][adr-0001] and [ADR 0003][adr-0003];
    repository-layout.md §Ownership boundaries.
  - Success: provisioned tools compile a fixed Lean smoke theorem, parse the
    baseline, and evaluate its source; lockfiles, Regorus features, and OPA
    digest are recorded. Regorus 0.13.0 was tested in process and OPA replay
    was observed; ADR-003 records the tuple and its provenance.
- [x] 1.2.2. Produce a complete-module admission feasibility record.
  - Requires 1.2.1.
  - See technical-design.md §§4.1 and 6.1; ../contracts/profile.json;
    [admission-feasibility-record.md](admission-feasibility-record.md) and
    [ADR 0005][adr-0005].
  - Success: fixtures account for package, import, default, every rule and
    expression, metadata, and unknown AST variants. Missing API coverage has a
    demonstrated bounded check or is recorded as an E0 finding that blocks
    2.1.2; unreachable syntax is not ignored.
  - Recorded: the 106-entry corpus matches its manifest in every case, all 46
    AST node kinds are observed, and the recognizer kernel proves with no
    `assume`, `admit`, or `external_body`. The record finds no E0 blocking
    issue. The spike was test-only; 2.1.1 and 2.1.2 have since delivered
    production ingestion and admission.
- [x] 1.2.3. Demonstrate declaration-type and transitive-axiom auditing.
  - Requires 1.2.1.
  - See technical-design.md §§2.1, 5, and 6.2; [ADR 0006][adr-0006].
  - Success: a pinned audit interface accepts an expected proposition and
    approved foundations, rejects `sorryAx`, native-computation trust axioms,
    and undeclared assumptions, and emits machine-readable results. It reports
    kernel replay and exact root coverage, and establishes proof integrity under
    the generated-module input model. Environment integrity is 4.3.2.
  - Recorded: the pinned worker replays non-toolchain modules and emits a
    bounded JSON report without seeing the expected statement. Rust settlement
    decides acceptance, and Verus verifies 64 obligations over it with ten
    negative controls; the recognizer proof still verifies 89 with five. The
    twenty-five-module corpus matches its hand-written manifest in every case,
    including `sorryAx`, native-computation axioms, undeclared assumptions,
    wrong statements, wrong kinds, and both forgery fixtures. `make
    toolchain-smoke` runs it end to end. The demonstration is test-only;
    promotion is 2.2.4 and environment integrity is 4.3.2.
- [x] 1.2.4. Record an enforceable Linux execution-boundary decision.
  - Requires 1.2.1.
  - See technical-design.md §§2 and 11; terms-of-reference.md §8.2, A4–A6.
  - Success: a bounded probe demonstrates offline execution, memory and output
    limits, process-group cancellation, and private storage on the intended
    platform. Unavailable enforcement blocks public acceptance.
  - Complete 2026-11-28. The probe shows all five properties enforced by a
    systemd user scope around bubblewrap on its host, each beside a negative
    control, with pinned OPA and Lean usable inside. The decision is
    [ADR 0007](adrs/adr-0007-enforce-the-execution-boundary-with-a-user-scope-and-bubblewrap.md),
    accepted by the sponsor on 2026-11-28 together with ratification of the
    plan's D20, D25, and D26. It names enforcement prerequisites, not a
    supported platform; 4.3.1 promotes the mechanism and 4.3.3 measures
    budgets.

## 2. Detect a tenant-boundary regression from source through one workflow

Idea: if the baseline and weakened administrator rule pass through one exact
frontend and checked finite model, Polean can explain a real cross-tenant
regression without requiring hand-written proof code per policy.

This is E0, a development demonstration, not a public v0 release. Its one-claim
workflow must not masquerade as successful public `prove` or `verify`, whose
contracts require all six claims and the remaining gates.

### 2.1. Admit source and requests without losing their meaning

Can the production ingress retain every policy distinction and reject data
outside the declared domain? The result supplies trustworthy inputs for the
first source-bound demonstration. See technical-design.md §§4–6.

- [x] 2.1.1. Implement bounded source ingestion and closed policy IR types.
  - Requires 1.2.1 and 1.2.2.
  - See technical-design.md §§4.1, 5, and 7;
    ../contracts/policy.schema.json; repository-layout.md; [ADR 0008][adr-0008].
  - Success: UTF-8 and the 64 KiB source cap are enforced; canonical bytes use
    the specified key order and final LF, preserve rule/atom order, allow zero
    rules, and reject empty bodies, duplicate keys, and unknown fields.
  - Recorded: `polean::source` enforces the 64 KiB cap, valid UTF-8, and the
    NUL refusal, and keeps every other byte, including a BOM and bare carriage
    returns. `polean::ir` holds the closed `Atom`, `Rule`, and `Policy` types
    with the profile's rule and atom bounds. The encoder is verified where it
    ships: `make verus` reports 106 obligations for the canonical entry point,
    covering refinement, injectivity over every atom sequence, and the
    document's byte shape, with eight negative controls for that entry point and
    two concrete
    witnesses. The
    general decoder accepts any JSON layout; the strict reader accepts only the
    canonical bytes and is the only decoder an evidence path may use. There is
    no Rego admission, model theorem, translation, or runtime correspondence in
    this item.
- [x] 2.1.2. Implement complete Regorus admission with diagnostic source maps.
  - Requires 2.1.1.
  - See technical-design.md §§4.1 and 6.1; ../contracts/profile.json.
  - Success: all six comparisons map by parsed identity; unsupported forms,
    metadata, reverse operands, and unknown nodes fail closed with byte spans.
    Diagnostic maps remain separate from the semantic IR.
  - Recorded: `polean::frontend::tenant_write::admit` is the only admission
    path. It decodes the pinned AST under closed tables, walks the module
    against the profile, renders the policy as canonical tokens and layout
    groups, and runs the verified recognizer, with `Admitted` and a `SourceMap`
    derived from the kernel's token offsets. Every rejection is text-free with
    a closed stage, code, disposition, byte span, and span basis; internal
    faults report `internal.inconsistency`. The 114-entry corpus (21 admitted,
    93 rejected) matches its manifest, and `make verus` verifies 107 admission
    obligations with twelve admission controls, thirty-four in total. Admission
    establishes profile membership only; semantics, translation, and runtime
    correspondence remain outside this item.
- [ ] 2.1.3. Implement the strict typed request decoder.
  - Requires 2.1.1.
  - See technical-design.md §4.2; ../contracts/request.schema.json.
  - Success: the exact seven fields, scalar-sequence equality, and byte cap
    are enforced. Duplicate keys, extra fields, coercions, malformed UTF-8,
    nulls, and unpaired surrogates fail; cross-tenant requests remain valid.
- [ ] 2.1.4. Deliver `check` with admission-only text and JSON diagnostics.
  - Requires 2.1.2.
  - See technical-design.md §8; ../contracts/cli.txt; users-guide.md.
  - Success: the baseline is admitted, unsupported and invalid source have
    distinct exits, and neither output format claims an invariant proof. Build
    the application configuration edge on `ortho_config` v0.10.0 as specified
    in technical-design.md §8 and ADR 0004. Test `check` defaults, both TOML
    layers, injected environment, explicit CLI precedence, missing optional files,
    malformed and unreadable files, invalid values and unknown keys;
    configuration errors exit 5. Keep reusable libraries independent of OrthoConfig.

### 2.2. Produce checked tenant-isolation evidence from admitted data

Can finite checking establish a claim over all valid requests and construct a
real violating request? These tasks establish the E0 model obligations rather
than substituting Python enumeration for a universal proof. See
technical-design.md §§3, 5–6, and 10, V1–V5.

- [ ] 2.2.1. Implement Lean policy semantics and exact request abstraction.
  - Requires 2.1.1.
  - See technical-design.md §5 and §10, V1–V2.
  - Success: typed requests, all six atoms, conjunction/disjunction semantics,
    and `abstraction_preserves` compile and are kernel checked; `unlocked`
    is the complement of locked, never an independent sixth fact.
- [ ] 2.2.2. Implement fact coverage and concrete witness construction.
  - Requires 2.2.1 and 2.1.3.
  - See technical-design.md §5 and §10, V3.
  - Success: Lean checks that `allFacts` covers every five-Boolean value and
    `α(γ(f)) = f`; serialized witnesses satisfy the strict request boundary.
- [ ] 2.2.3. Implement the tenant-isolation checker and witness soundness.
  - Requires 2.2.2.
  - See technical-design.md §§3 and 5; §10, V4–V5.
  - Success: kernel-reduced checking plus soundness proves baseline tenant
    isolation; the cross-tenant mutation has a checked concrete refutation.
    Neither `native_decide` nor unchecked solver verdicts are accepted.
- [ ] 2.2.4. Implement fixed-data Lean jobs and worker acceptance.
  - Requires 2.2.3 and 1.2.3.
  - See technical-design.md §§2 and 6.2; repository-layout.md.
  - Success: only enum/list literals enter trusted templates, which emit no
    `prelude`, options, or metaprograms, so generated jobs stay inside the §2.1
    input model; claims are stated as a named predicate over a ground literal.
    Acceptance checks exact policy propositions, requested roots, and transitive
    axioms. Missing, contradictory, or malformed worker output is a tool failure.

### 2.3. Join proof, source replay, and diagnostics in the E0 demonstration

Does one invocation retain source identity from ingestion to observed witness
replay? Completion supplies the working path for E1's generality demonstration.
See technical-design.md §§6, 8, 11–12, E0.

- [ ] 2.3.1. Implement the bounded synchronous job supervisor.
  - Requires 2.1.1.
  - See technical-design.md §§2 and 11.
  - Success: one supervised local proof job uses immutable snapshots, a
    cleared environment, explicit executables, and argument arrays on trusted
    repository inputs; one remaining deadline governs children, which are
    killed and reaped. Enforced isolation follows in 4.3.1.
- [ ] 2.3.2. Implement typed OPA and Regorus source observations.
  - Requires 2.3.1 and 2.1.3.
  - See technical-design.md §6.3 and §10, V5 and V10.
  - Success: each oracle consumes the same original module at
    `data.authz.allow`, with pinned options. False is preserved; undefined,
    errors, multiple/non-Boolean decisions, and malformed output remain
    distinct.
- [ ] 2.3.3. Wire the source-bound E0 development command and report.
  - Requires 2.1.2, 2.2.4, and 2.3.2.
  - See technical-design.md §§8 and 12, E0; terms-of-reference.md §7, SC2.
  - Success: one command proves baseline tenant isolation, checks the weakened
    rule's witness, and replays it in both source runtimes without editing proof
    scripts. The report records exact source identity and remaining trust.

## 3. Verify independent invariants across different fact domains

Idea: if the same source-to-proof workflow handles a second fact schema, query,
and independently authored invariant without application-specific constructors,
the architecture can grow by language constructs rather than policy templates.

This is E1. Start with step 3.3 immediately after E0. Reuse proof integrity,
fixed trusted templates, and the bounded local supervisor; evidence packaging,
hostile replay, enforced isolation, and public release are not prerequisites.
Then complete steps 3.1–3.2 as regression coverage for the immutable v0
profile. The new language and invariant contracts have their own versions.
Neither a second hard-coded atom family nor a second claim-ID enumeration
passes E1.

### 3.1. Extend the same workflow to every registered requirement

Do the independent claims characterize the intended authorization decision and
survive source-driven execution? This step retains V1–V6 and the five-fact
abstraction for v0 after the generality demonstration. Its fixed claims do not
constrain the independent invariant surface in step 3.3. See
technical-design.md §§3, 5, 10, and 12, E1.

- [ ] 3.1.1. Register the complete Lean claim family and sound checker.
  - Requires 3.3.4.
  - See technical-design.md §§3 and 5; §10, V4–V6.
  - Success: all four safety and two availability definitions are independent
    of the frontend; checker and witness soundness cover every ID, and Lean
    checks that the six claims characterize the intended decision.
- [ ] 3.1.2. Enforce complete claim manifests and per-claim settlement.
  - Requires 3.1.1.
  - See technical-design.md §§3 and 8; ../contracts/claims.schema.json;
    ../contracts/result.schema.json.
  - Success: all six unique known IDs are mandatory for v0; reordering
    normalizes deterministically, while omissions, duplicates, extra IDs, and
    submitted definitions fail. Partial results survive without an aggregate
    success.
- [ ] 3.1.3. Extend the development workflow to all baseline and mutation
      claims.
  - Requires 3.1.2.
  - See technical-design.md §10.1 and §12, E1;
    terms-of-reference.md §7, SC1–SC3; ../validation/README.md.
  - Success: the baseline proves all six claims; all six mutations fail the
    specified requirements, including both availability claims for deny-all,
    with checked witnesses and independent oracle replay over all 32 vectors.

### 3.2. Exercise input distinctions and conservative source round trips

Can real inputs and canonical export reuse the same model without changing
source or claim meaning? These checks inform reviewer replay while keeping
source translation explicitly trusted. See technical-design.md §§4.2, 7, and 10.

- [ ] 3.2.1. Implement canonical Rego rendering and `export-rego`.
  - Requires 3.1.3.
  - See technical-design.md §§7–8; ../contracts/cli.txt; §10, V9–V10.
  - Success: re-import yields identical ordered IR for generated valid policies;
    original and canonical source agree with the model in both oracles. Export
    preserves original bytes separately and never claims proved equivalence.
- [ ] 3.2.2. Deliver the E1 ingress and source-conformance E2E matrix.
  - Requires 3.2.1 and 2.1.3.
  - See technical-design.md §§4.2 and 10.1; developers-guide.md §Tests.
  - Success: empty, escaped, composed/decomposed Unicode, mismatched, and long
    valid strings exercise decoding through oracle replay; unsupported syntax
    in unreachable rules and malformed `"false"` values never pass. Independent
    sentinels and valid-profile shrinking avoid shared expected-output errors.

### 3.3. Prove generality through a second source-driven policy

Can policy authors change the fact schema and invariant without changing the
verifier's application vocabulary? This step answers that question before E2
invests in replay and distribution. See technical-design.md §§1.1, 5.1, and 12,
E1; [ADR 0009][adr-0009].

- [ ] 3.3.1. Add an independent second-policy contract and mutation fixtures.
  - Requires 2.3.3.
  - See technical-design.md §§1.1, 5.1, and 12, E1.
  - Deliver a deployment-selection query over a different schema, with supplied
    `data`, numeric comparison, collection membership, and a set-valued result.
    Specify safety and positive-result invariants independently of its source.
  - Success: baseline and weakening mutations have independently recorded
    expected outcomes; the contract distinguishes fixed fact snapshots from
    universally quantified facts and states all domain assumptions. Transport
    caps do not silently become mathematical bounds.
- [ ] 3.3.2. Implement the compositional semantics needed by both policies.
  - Requires 3.3.1.
  - See technical-design.md §§5.1 and 6.
  - Introduce versioned query, fact, and declarative-invariant data contracts;
    implement generic references, values, operators, bindings, and collection
    results for the selected fragment, with pinned numeric and error semantics.
  - Success: the same frontend and Lean semantics represent both examples;
    paths, constants, and invariant formulae remain data. Boolean false,
    undefined, evaluation errors, and collection values remain distinct.
    Unsupported constructs fail closed, including unreachable source forms.
- [ ] 3.3.3. Check independent invariants with a reusable proof strategy.
  - Requires 3.3.2.
  - See technical-design.md §§5.1, 6.2, and 10.
  - Generate fixed-template jobs whose checked propositions bind the query,
    explicit facts, quantified domains, assumptions, and independent invariant.
    Establish the strategy's soundness for that semantic fragment; report domain
    consistency explicitly and require witnesses to satisfy every premise.
  - Success: checked evidence proves both baselines' stated invariants and
    refutes their weakening mutations with concrete witnesses, without editing
    per-policy proof scripts. Sampling alone cannot establish universal claims;
    an unsettled admitted obligation reports `unknown` without a success claim.
- [ ] 3.3.4. Demonstrate both domains through the same development workflow.
  - Requires 3.3.3.
  - See technical-design.md §§6–8 and 12, E1.
  - Success: one workflow admits each source and separate invariant, checks
    model evidence, and replays witnesses in pinned OPA and Regorus using the
    named query and supplied facts. Reports retain the trusted-frontend and
    tested-runtime boundaries and the generated-module input model.
  - Rename paths, change constants, and replace an invariant formula within
    the supported fragment using fixture edits alone. The acceptance run must
    require no application-specific Rust or Lean constructor, frontend branch,
    theorem, or proof-template change. The tenant example must also pass through
    this general path; retaining its separate frozen v0 path is permitted.

## 4. Let reviewers reconstruct evidence across an untrusted boundary

Idea: if verification reconstructs policy and proof jobs from explicit inputs,
a reviewer can detect stale or substituted evidence without trusting submitted
executable proof artefacts or the author's report.

This is E2. It follows the E1 generality demonstration and adds binding, fresh
reconstruction, and release-grade failure semantics to both supported domains.
Required oracles remain enabled; neither a valid JSON schema nor a successful
worker exit is sufficient for acceptance. The v0 assurance statement remains
specific to its six registered requirements. Its rule and atom limits do not
define admission budgets for the general path; each semantic version declares
and measures its own bounds.

### 4.1. Bind evidence to the full claim and execution identity

Which identities must match before a prior report is relevant to submitted
source? The answer supplies the replay protocol and prevents identical IR from
hiding changed source bytes. See technical-design.md §§2 and 7–8.

- [ ] 4.1.1. Version the evidence manifest and binding contract.
  - Requires 3.2.2 and 3.3.4.
  - See technical-design.md §§5.1 and 7; §10, V7;
    terms-of-reference.md §7, SC4.
  - Success: a documented schema binds source, canonical IR, normalized claims,
    profile, request schema, proof package, axiom policy, orchestrator build,
    lockfiles/features, executable identities, entry point, and runtime options.
    The general path also binds language and invariant semantics, explicit
    `input` and `data` snapshots, quantified domains, assumptions, selected
    query, and the invariant's source and admitted meaning.
- [ ] 4.1.2. Implement bounded evidence packaging and safe storage.
  - Requires 4.1.1 and 2.3.1.
  - See technical-design.md §§7 and 11.
  - Success: the proposed bundle retains source, model, facts, invariants,
    claims, witnesses, observations, and result; incomplete publication cannot
    look complete. Symlinks, traversal, out-of-directory artefacts, and
    oversized data fail.
- [ ] 4.1.3. Implement fresh `verify` against explicit job inputs.
  - Requires 4.1.2 and 3.1.2.
  - See technical-design.md §§6.2–8; §10, V7; ../contracts/cli.txt.
  - Success: verification receives the selected query, facts, quantified
    domains, assumptions, invariants, and claims from explicit inputs, or
    snapshots them from explicit sources, and compares each value with its
    binding before regenerating the proof job. It reconstructs admission,
    rechecks roots/axioms, and reruns required observations. Submitted Lean,
    Lake, `.olean`, native libraries, and plug-ins are never executed or
    imported.

### 4.2. Make settled verdicts depend on every required gate

Can the public command distinguish refutation from incomplete work and broken
execution? The outcome informs release readiness and report-consumer trust. See
technical-design.md §8 and §10, V8.

- [ ] 4.2.1. Implement semantic result validation and aggregate precedence.
  - Requires 4.1.3.
  - See technical-design.md §8; ../contracts/result.schema.json;
    context.md; users-guide.md §Intended outcomes.
  - Success: exact claim coverage, non-null identities, approved theorem roots,
    contained witnesses, and assurance fields determine acceptance; mismatch
    overrides refutation without erasing it, and operational failures cannot
    be hidden by incomplete logical results or a report-supplied exit value.
- [ ] 4.2.2. Expose the complete public `prove` and `verify` command contract.
  - Requires 4.2.1.
  - Until 4.3.2 completes, success outcomes are development reports that name
    the generated-module input model rather than the ADR 0002 public statement.
    4.3.2 gates that statement, not this task; 5.2.1 carries the gate.
  - See technical-design.md §8; ../contracts/cli.txt; users-guide.md.
  - Success: exits 0 and 2–8 match the contract in text and JSON; stdout has
    one bounded result, stderr has escaped diagnostics, and witnesses require
    explicit export. For v0, exit zero requires all six proved claims and every
    gate. The general path requires every independently requested invariant and
    its versioned acceptance contract; `unknown` never yields aggregate success.
    Keep `trusted_frontend` and `tested_agreement` visible. Apply the
    §8 OrthoConfig presentation settings to `prove`; `verify` and `export-rego`
    do not discover configuration or read its environment variables.
- [ ] 4.2.3. Deliver the hostile-evidence and CLI-interaction E2E suite.
  - Requires 4.2.2.
  - See technical-design.md §10.1, V7–V10; terms-of-reference.md §7, SC4–SC6.
  - Success: substitutions of each bound identity, unchanged IR with changed
    source, altered profiles, omitted claims, corrupt worker output, missing
    tools, missing oracle decisions (always a failure for valid v0 requests),
    false oracle decisions on model-allowed v0 requests, and timeout
    after partial proof all yield the specified non-success outcome across
    command/output combinations. A false decision matching a model denial
    passes conformance. For the general path, compare typed values, undefined,
    and errors according to the pinned semantics; substitute facts, assumptions,
    and invariant formulae to verify their bindings. Cover every configuration
    precedence tier per enabled command with injected sources and isolated child
    processes; conflicting files and environment cannot change regenerated
    evidence.

### 4.3. Demonstrate replay within enforced local budgets

Does clean reviewer execution remain bounded when inputs and subprocesses are
hostile, and is the answering Lean environment the one the evidence names? The
answer supplies E2 exit evidence rather than assumed performance or an assumed
environment. See technical-design.md §§2.1 and 11–12; terms-of-reference.md §7,
SC5–SC7.

- [ ] 4.3.1. Harden supervisor containment and remaining-budget accounting.
  - Requires 4.2.3 and 1.2.4.
  - See technical-design.md §§2 and 11; §10, V8.
  - Success: enforced isolation provides private storage and offline execution;
    injected hangs, output floods, cancellation, child crashes, and storage
    escapes leave no running job children; absent isolation fails.
    The 60-second, 2 GiB, and 1 MiB defaults are enforced end to end, not reset
    per oracle invocation, and exhausted bounds are named in the result.
- [ ] 4.3.2. Establish Lean environment integrity for replayed proofs.
  - Requires 4.1.3 and 4.3.1.
  - See technical-design.md §§2.1, 6.2, and 10, V12; [ADR 0006][adr-0006];
    [lean-environment-integrity-findings.md](lean-environment-integrity-findings.md).
  - Success: the worker fixes its search order and classes each module by where
    it resolved; replay always runs on the toolchain's `Init`; every statement
    constant comes from the trusted proof package; and the loaded package
    matches the identity 4.1.1 binds. The recorded shadowing and
    privileged-name fixtures yield non-success. A measured decision settles
    toolchain replay depth and any independent checker. Evidence binding, fresh
    regeneration, and enforced isolation stay with 4.1.1, 4.1.3, and 4.3.1.
- [ ] 4.3.3. Deliver a clean-environment replay and resource acceptance harness.
  - Requires 4.3.2.
  - See technical-design.md §§11–12, E2; terms-of-reference.md §8.2, A4–A6.
  - Success: offline replay after provisioning checks both domains' baselines
    and their declared admission limits, measures warm wall time and peak
    memory, and records measured acceptance limits or a revise/stop decision.
    CI exercises pinned Lean, OPA, and Regorus separately from Python
    design-fixture validation.

## 5. Validate a real policy review before declaring the first release

Idea: if a sponsor and reviewer can use bounded replay to judge meaningful
changes across different fact domains, the workflow warrants distribution; a
toy theorem or clean CI alone does not demonstrate that value.

This phase closes SC8 for v0 and reviews the general workflow's usefulness. It
checks that documentation and packaging expose the implemented language and
invariant coverage with their actual assurance boundaries.

### 5.1. Test the workflow's value with the intended users

Can author and reviewer reach a justified policy decision from the evidence?
Their recorded assessment determines whether to release, revise, or stop. See
technical-design.md §12; terms-of-reference.md §§4–5 and 7, SC8.

- [ ] 5.1.1. Run a sponsor-reviewed policy-change demonstration.
  - Requires 4.3.3.
  - See terms-of-reference.md §§7–9, SC8 and OQ1–OQ4;
    technical-design.md §12, First user review.
  - Success: the intended users inspect meaningful changes in both domains and
    their independently authored invariants, review the assurance ledgers, and
    record a proceed/revise/stop release decision. Their findings prioritize the
    next semantic increment; this is not the first decision about generality.

### 5.2. Publish only the capability that passed acceptance

Can a new reviewer install and reproduce exactly the accepted workflow? This
step closes distribution and documentation gates before public availability.
See technical-design.md §§11–14; terms-of-reference.md §9, OQ5.

- [ ] 5.2.1. Document the implemented workflow and assurance ledger.
  - Requires 5.1.1 and 4.3.2, so the guides cannot quote the ADR 0002 public
    assurance statement before environment integrity is established.
  - See users-guide.md; developers-guide.md; repository-layout.md;
    documentation-style-guide.md; technical-design.md §§9–10 and 14.
  - Success: guides, contents, layout, contracts, and validation records agree
    on actual commands, enforced limits, V1–V12 evidence, SC1–SC8 closure, and
    residual trust for v0, plus the general path's language, invariant, and
    proof coverage. Reports distinguish `unsupported` from `unknown`. Python
    fixture checks retain their distinct status.
- [ ] 5.2.2. Package the pinned local release and dependency provenance.
  - Requires 5.2.1 and 1.1.2.
  - See technical-design.md §§11 and 13; terms-of-reference.md §9, OQ5;
    [ADR 0001][adr-0001].
  - Success: the sponsor's distribution decision covers dependency licences;
    a clean install provisions trusted tools once and reproduces accepted
    replay offline. Release claims name the supported semantic versions and
    checked invariants; the ADR 0002 statement applies only to its frozen
    profile.

## 6. Extend pure Rego coverage from the demonstrated general core

Idea: if each new language construct preserves the same explicit semantics and
independent invariant boundary, broader policies can use the existing workflow
without accumulating application-specific verification engines.

General pure Rego and independently authored invariants are the product
trajectory, not optional expansion after a tenant-write release. Step 6.1 can
start after 3.3.4 and proceed alongside release work; full language coverage is
not a prerequisite for the first release. The stronger correspondence and
operational expansions in steps 6.2–6.3 remain separate decisions.

### 6.1. Grow language and invariant coverage through useful vertical slices

Which missing construct prevents the next independently specified property from
being expressed or proved? Each increment answers that question across source
admission, semantics, proof evidence, and runtime comparison. See
technical-design.md §§1.1, 5.1, and 12–13; [ADR 0009][adr-0009].

- [ ] 6.1.1. Publish the pure-language and invariant coverage backlog.
  - Requires 3.3.4.
  - See technical-design.md §§1.1, 5.1, and 12–13.
  - Success: a versioned inventory separates implemented semantics, supported
    invariant expressions, available proof strategies, and remaining pure Rego
    constructs. It orders concrete policy-and-invariant slices for references,
    rules and functions, collections and quantification, numeric operations,
    and deterministic built-ins as their dependencies require. Effectful and
    ambient operations remain outside the pure boundary.
- [ ] 6.1.2. Deliver the next unsupported construct through the same workflow.
  - Requires 6.1.1.
  - See technical-design.md §§5.1, 6, 10, and 12.
  - Success: one prioritized slice adds compositional semantics, complete
    admission, independent invariant fixtures, checked proof or witness support,
    and source-conformance cases. New paths and literals require data changes
    only. Existing semantic versions and evidence keep their original meaning;
    the inventory records remaining `unsupported` and `unknown` cases.

### 6.2. Decide whether stronger correspondence is worth its own project

Which unproved boundary matters to the next user? The answer selects a bounded
assurance increment instead of promoting differential tests into a theorem. See
technical-design.md §§2, 9, and 12–13.

- [ ] 6.2.1. Record a formal translation and runtime-refinement decision.
  - Requires phase 5.
  - See technical-design.md §§7 and 9–10; terms-of-reference.md §6.2, N1–N4.
  - Success: any approved project states its source relation and preservation
    directions for both safety and positive availability, including termination
    and errors. A generated runtime or another verification environment needs
    a separate rationale and trust analysis; no Lean-to-Rust transpiler is
    implied. Additional proof strategies belong to step 6.1 when they produce
    checked evidence under the existing trust contract.

### 6.3. Decide whether operational expansion has a demonstrated consumer

Do measured use and replay constraints warrant caching or another deployment
boundary? The answer prevents speculative services from consuming core scope.
See technical-design.md §§7, 11, and 13; terms-of-reference.md §6.2.

- [ ] 6.3.1. Record decisions on caching, services, and broader tooling.
  - Requires phase 5.
  - See technical-design.md §§7 and 11; terms-of-reference.md §6.2, N2–N6;
    [ADR 0001][adr-0001] §Decision.
  - Success: proof-result caching is considered only after adversarial replay;
    multiple crates, concurrency, hosted jobs, UI, signatures, registries, and
    bootstrap tooling need measured demand and separate designs. Arbitrary
    submitted proof code, application certification, and stateful security
    claims remain outside this roadmap.

[adr-0001]: adrs/adr-0001-bootstrap-polean-from-the-combobulate-scaffold.md
[adr-0003]: adrs/adr-0003-pin-the-e0-toolchain-tuple.md
[adr-0005]: adrs/adr-0005-admit-by-ast-mapping-and-canonical-token-recognition.md
[adr-0006]: adrs/adr-0006-separate-proof-integrity-from-operational-integrity.md
[adr-0008]: adrs/adr-0008-verify-the-canonical-ir-encoding.md
[adr-0009]: adrs/adr-0009-generalize-pure-rego-after-e0.md
