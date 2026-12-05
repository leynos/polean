# Architectural decision record (ADR) 0009: generalize pure Rego after E0

## Status

Proposed. This record accompanies the requested post-E0 design and roadmap
correction. It changes the planned trajectory, not the admitted grammar or any
implemented assurance claim.

## Date

2026-12-03.

## Context and problem statement

The [terms of reference](../terms-of-reference.md) §1 describes representing
Rego policies in a proof environment and stating independent invariants. N1
preserves full Rego coverage as a longer-term ambition; N2 excludes arbitrary
user-written invariants from v0. Those exclusions bound the experiment.

The first [technical design](../technical-design.md) made the six tenant-write
atoms, five Boolean facts, and six registered claims the only concrete semantic
architecture. The roadmap then put a second policy behind the first release as
a conditional decision about another immutable profile. That sequence could
complete an evidence pipeline without demonstrating that a different policy or
requirement could enter as data.

The sponsor's requested correction is to retain E0 and steer subsequent work
towards arbitrary pure Rego over supplied facts. The project needs an early
test of that architectural direction before further investment in portable
evidence and release hardening.

## Proposed direction

Use E0 to establish one source-bound policy proof and counterexample. Keep
`polean.tenant-write.v0` immutable, including its grammar, request schema, six
claims, exact finite abstraction, and accepted assurance boundary.

Start E1 with a compositional language model and independently supplied
invariants. A job names the policy, query, fixed facts, quantified domain,
assumptions, and invariant definitions. Paths, literals, and application terms
are data. New policies and expressible requirements must not require new
application-specific Rust or Lean cases. Support expands through language
constructs with defined semantics and justified proof methods.

Pure evaluation consumes only the declared environment. Ambient effects remain
outside that boundary; supplied observations can become facts with explicit
assumptions. The semantic interface includes non-Boolean results, undefined
evaluation, and errors. It fixes numerical and binding semantics for the named
language/runtime versions. See technical-design.md §§1.1 and 5.1.

User-authored invariants remain declarative data interpreted by trusted code.
Polean continues to reject submitted Lean, tactics, Lake files, compiled proof
modules, and plug-ins. The proof checker binds the exact invariant and premises
to the policy and query. No general automatic decision procedure is promised:
unimplemented semantics yield `unsupported`, and an admitted obligation that
the proof strategy cannot settle yields `unknown`.

The first generality test uses the tenant example and a structurally different
fact domain through the same generic pipeline. It includes numeric comparison,
membership, a non-Boolean query result, independent safety and positive
requirements, and a checked mutation witness. A further variant changes paths,
constants, and an invariant through input files alone. A second hard-coded
profile fails this test. Technical-design.md §12.1 states the acceptance
criteria; roadmap 3.3 delivers them immediately after E0.

## Alternatives considered

- **Finish the closed-profile release before considering generality.** This
  leaves the central product risk untested while evidence and distribution work
  assume the spike's representation. Move generality ahead of E2.
- **Add one bespoke profile per application.** This preserves small proofs but
  makes application vocabulary part of the verifier. Keep the existing profile
  for compatibility; expand a language model for subsequent policies.
- **Implement all pure Rego before another vertical slice.** This delays useful
  feedback and bundles too many semantic obligations. Grow coverage through
  source-to-result slices over the common model instead.
- **Accept arbitrary Lean to express independent requirements.** This changes
  the execution and integrity boundary unnecessarily. A declarative invariant
  language provides independent authoring within fixed trusted templates.

## Consequences and sequencing

Roadmap 3.3 follows E0's 2.3.3. It precedes the remaining v0 regression work in
3.1–3.2 and E2 packaging and hardening. Existing task numbers retain their
meaning; dependencies determine execution order. Language-coverage work in 6.1
can follow 3.3 while release work proceeds. General semantics are no longer an
optional decision deferred until after the first release.

Reuse bounded ingestion, supervision, proof auditing, and source observations.
Give the general model and invariant contracts distinct versioned identities.
The current canonical-encoding theorem applies to the current IR; it does not
automatically cover the new representation. E2 extends binding and fresh
reconstruction to all job inputs before public general-workflow assurance.

ADR 0002 continues to govern the tenant-write statement. ADRs 0005–0008 retain
their accepted scope. Model proof, source admission, trusted translation, and
tested runtime agreement remain separate claims. Facts remain assumptions;
Polean neither authenticates them nor certifies an application integration.

## Known risks and implementation decisions

Generic semantics cost more than six atom cases. E1 must choose and implement
the smallest language and invariant fragments that pass the generality test,
with a sound proof strategy for their declared domains. It must expose any
finite bounds and unresolved obligations rather than imply full coverage.

The exact declarative invariant syntax and first general proof strategy belong
to roadmap 3.3. The long-term semantic target and the generality acceptance
test do not depend on selecting a particular solver now. A failing experiment
requires revising those interfaces before E2, not relabelling another bespoke
profile as general support.
