# Architectural decision record (ADR) 0010: promote admission to production with a diagnostic sidecar

## Status

Accepted. The owner accepted the five decisions below in conversation on
2026-12-17, before the record was written. The production code that implements
them lands under roadmap 2.1.2.

## Date

2026-12-17.

## Context and problem statement

ADR 0005 fixes admission as the conjunction of a closed decode of the Regorus
AST JSON, a profile walk, and a canonical-token recognizer whose kernel is
verified in Verus. The 1.2.2 admission feasibility spike implemented that
design as test code and showed that the pinned Regorus 0.13.0 frontend can
support complete, fail-closed admission of `polean.tenant-write.v0`.

Roadmap 2.1.2 promotes that design to the library. Promotion raises questions
the spike did not have to answer: whether the frontend becomes a production
dependency, how the two atom tables reach the profile contract, what a caller
can learn from a refusal, what locus a refusal reports when the spike reported
none, and how a defect in Polean is named without blaming the source. It also
adds a diagnostic source map for an admitted policy.

## Decision

The five decisions below are the ones the owner accepted on 2026-12-17.

### Regorus is a production dependency

```toml
regorus = { version = "=0.13.0", default-features = false, features = ["ast", "std"] }
```

The dependency moves from `[dev-dependencies]` to `[dependencies]`, at the
unchanged pin and feature set. Production admission cannot run without the
frontend.

Every use of the crate under `src/` sits in `src/frontend/regorus.rs`, which
uses `Engine::new()`, `set_rego_v0(false)`, `add_policy`, and
`get_ast_as_json`, and no other setter or method. It does not use
`regorus::unstable` or `Engine::get_modules`; the test harnesses under
`tests/admission/` keep those for the inventory and the lexer cross-check. A
panic inside Regorus is not caught: it propagates to the caller and can never
produce an admitted value.

### Two compiled tables stand in for the contract file

ADR 0005 says the renderer reads `contracts/profile.json` and never the
walker's own table. A library cannot read a repository file at run time. The
independence that sentence protects is kept by two separate compiled constants:
the walk's operand-shape table decides atom identity by parsed structure, and
the renderer's byte-token table chooses the canonical bytes. Each table is tied
to the contract by a test, and `tenant_write::admit` runs both: the walk maps
the AST to the policy IR, and the recognizer then checks that the source bytes
are exactly the rendering of that policy with permitted trivia.

### A refusal has a closed disposition, not an exit code

The library classifies each refusal with a `Disposition` that is a function of
its stage alone: a walk or recognizer refusal is `Unsupported`; a frontend
parse refusal is `InvalidInput`; a serialization, decoding, or internal failure
is a `ToolError`.

`InvalidInput` means that the pinned frontend refused to parse the source. It
does not say the source is invalid Rego: the pinned frontend refuses forms such
as a byte-order mark or a line over 1,024 columns that another implementation
may accept. Exit codes and the result JSON are not produced by admission; they
belong to `check` in roadmap 2.1.4.

### Every refusal carries a byte span and its basis

Every `Rejection` holds a half-open `ByteSpan` and a `SpanBasis` that says what
the span rests on:

- `Recognizer`: the character at the offset where the verified kernel stopped,
  which the proof keeps inside the source;
- `Frontend`: a span the pinned frontend reported and the decoder validated for
  order, bounds, and character boundaries; for a walk refusal, the offending
  node's span; for a decoder fault, the innermost validated enclosing span;
- `WholeSource`: `[0, len)`, used where there is no locus: every parse refusal,
  a serialization failure, a decoder fault before any span was validated, an
  absent construct such as a missing import or default, and an internal failure.

A refusal reports a span even when it has no trustworthy locus to point at.
Reporting none would fail roadmap 2.1.2's requirement, and a precise-looking
span would mislead. A locus is not parsed out of a Regorus error message: the
message quotes the source, and whether its column counts characters or bytes is
undocumented.

### `internal.inconsistency` and a sixth stage

One stage, `Internal`, and one reason code, `internal.inconsistency`, are added
with a `ToolError` disposition. They name a failure that indicates a defect in
Polean: the verified wrapper refusing its own tokens or groups, or a span that
does not fit a `ByteSpan`.

The other internal failures are made unrepresentable. The renderer is total over
`&Policy`, so it has no error to report; the IR constructors are the limit
checks, and their errors map to `rule.body`, `body.limit`, and `rule.limit`.
The closed set becomes 29 codes in six stages. The spike reported a defect in
itself as `atom.unknown`, which would tell a policy author that a valid source
was unsupported.

## The diagnostic sidecar and `Admitted`

The source map of an admitted policy is computed from the recognizer's token
offsets, through a verified span derivation and wrapper, and not from Regorus
spans. The kernel's postcondition is proved, so spans derived from it inherit a
stated meaning; Regorus spans are trusted and do not cover comments, `if`, or
braces. There is no run-time cross-check between the two; the comparison is
kept as a test observation. The source map is a sidecar: it never enters the
policy IR or its canonical bytes and cannot change what a policy means.

`Admitted` has private fields and one constructor, reached only through
`tenant_write::admit`. The seam that lets tests replace the frontend is
`pub(crate)`. `Policy::new` is public, so a `Policy` alone says nothing about
where it came from; `Admitted` says only that some source passed admission in
this process. It holds no source bytes or digest, so it is not bound to a
particular source.

## What profile membership rests on

Because the kernel is proved, an admitted source is, byte for byte, the
rendering of the policy with permitted trivia. So profile membership (claim 1)
depends on the kernel proof, on the renderer being correct and injective, on
the token and operand-shape tables matching the profile, and on `PolicySource`
having enforced the ingestion bounds.

It does not depend on Regorus parsing correctly. A frontend that returned the
AST of a different policy would produce a policy whose rendering the source
does not spell, and the recognizer would refuse it. What does depend on Regorus
is whether the tokens mean what the policy IR says.

What stays trusted, and is tested rather than proved:

- the profile walk, which maps the decoded AST to the policy IR;
- the renderer, which chooses the canonical tokens and their layout;
- the refusal classifier, which maps a refused offset to a reason code;
- Regorus for the meaning of the tokens, and for the spans labelled `Frontend`.

Admission establishes profile membership only. An `Admitted` value is not
evidence of a model theorem, of translation or policy equivalence, of runtime
correspondence, or of tenant isolation or safe execution in any system.

## Consequences

- The library links a parser and its dependencies, including `rand`, in process
  on attacker-chosen bytes. `src/frontend/regorus.rs` is the single module that
  names the crate, and the dependency inventory is recorded with the ExecPlan.
- Profile-neutral modules (`span`, `regorus`, `ast`, and `recognizer`) name no
  tenant-write atom and import nothing from `tenant_write`; the frozen v0
  adapter is `frontend::tenant_write` and is not a template for later profiles.
- `ReasonCode` is a closed set tied to `polean.tenant-write.v0`; a later
  language contract defines its own versioned codes rather than extending this
  enumeration.
- ADR 0005 is amended by this record. Its decision is unchanged; the production
  dependency, the two compiled tables, and the diagnostic vocabulary refine the
  consequences it recorded.

## References

- [ADR 0005](adr-0005-admit-by-ast-mapping-and-canonical-token-recognition.md),
  admission by AST mapping and canonical-token recognition.
- [ADR 0008](adr-0008-verify-the-canonical-ir-encoding.md), the canonical IR
  encoding verified where it ships.
- [Technical design](../technical-design.md) §§4.1 and 6.1.
- [Admission feasibility record](../admission-feasibility-record.md).
- The 2.1.2 ExecPlan: decisions D2, D4, D5, D6, D7, D10, D11, and D14.
