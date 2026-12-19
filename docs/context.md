# Polean vocabulary

Status: draft v0.1. Date: 2026-10-04. Companions:
[terms of reference](terms-of-reference.md) and
[technical design](technical-design.md).

This glossary defines the proposed first slice. Roadmap 2.1.1 has since
implemented bounded ingestion, the policy IR, and its verified canonical
encoder; roadmap 2.1.2 has implemented production admission with diagnostic
source maps. The remaining terms still describe intended behaviour.

| Term                   | Meaning                                                                                                                                                                                                                           |
| ---------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Polean                 | The proposed Rego policy checker/prover and its evidence workflow.                                                                                                                                                                |
| Policy                 | A decision specification, not a statement about government or organizational governance.                                                                                                                                          |
| Source policy          | The exact bytes of the single Rego module submitted for checking.                                                                                                                                                                 |
| Profile                | An immutable, versioned contract defining admitted syntax, input domain, semantics, entry point, claims, and operational limits.                                                                                                  |
| Admitted policy        | A source policy that passes production admission: the closed AST decode, the profile walk, and the verified canonical-token recognizer. Admission establishes profile membership only; it does not establish a security property. |
| Source map             | The sidecar of byte spans aligned by position with an admitted policy's rules and atoms, derived from the verified recognizer's token offsets. It is not part of the policy IR or its canonical bytes.                            |
| Rejection              | The text-free value admission returns for a refused source: a closed stage, reason code, disposition, byte span, and span basis.                                                                                                  |
| Span basis             | What a diagnostic byte span rests on: `Recognizer` at a verified kernel stop, `Frontend` at a validated pinned-frontend span, or `WholeSource` when there is no locus.                                                            |
| Policy IR              | Polean-owned intermediate representation: an ordered list of non-empty conjunctions of allowed atoms. No arbitrary code or Regorus-private types form part of this contract.                                                      |
| Policy source          | See _source policy_: the exact bytes of the single Rego module submitted for checking.                                                                                                                                            |
| Canonical IR bytes     | The one encoding of a policy IR: fixed profile and key order, compact JSON, preserved array order, and one final line feed. The strict reader accepts only this form, and roadmap 4.1 hashes it.                                  |
| Atom                   | One of six comparisons admitted by `polean.tenant-write.v0`.                                                                                                                                                                      |
| Request                | The seven-field, strictly typed authorization context defined by the request schema.                                                                                                                                              |
| Fact vector            | Five Booleans derived from a request: same tenant, write action, administrator role, ownership, and locked state.                                                                                                                 |
| Abstraction            | The function from requests to fact vectors. Its preservation theorem must justify reasoning over 32 vectors instead of unbounded strings.                                                                                         |
| Concretization         | A constructor producing a valid request for each fact vector. It supports checked, replayable counterexamples.                                                                                                                    |
| Invariant              | A universal requirement on policy decisions, with an independent definition rather than a formula inferred from the policy under test.                                                                                            |
| Availability claim     | A positive requirement that a specified class of legitimate requests receives permission. It prevents deny-all from satisfying the complete contract.                                                                             |
| Model theorem          | A Lean theorem about the policy IR under the pinned Polean semantics. It does not alone establish how OPA executes the source bytes.                                                                                              |
| Source binding         | The correspondence between submitted source and the policy IR. The first slice trusts its frontend for this correspondence.                                                                                                       |
| Runtime correspondence | Agreement between model behaviour and the production evaluation path. The first slice tests this agreement; it does not prove it.                                                                                                 |
| Evidence bundle        | Source, IR, claim definitions, toolchain identity, proof-replay material, and conformance observations bound by a manifest. A report or hash alone is not proof.                                                                  |
| Kernel checked         | The pinned Lean environment accepted a theorem of the expected type, with only the approved transitive axiom dependencies.                                                                                                        |
| Proof integrity        | Lean's kernel checked exactly the requested proposition, with complete theorem-root coverage and only approved transitive axioms. It holds under the generated-module input model in technical design §2.1.                       |
| Operational integrity  | The Lean environment that answered is the one the evidence names, with no shadowed module, forged privileged name, or altered trusted proof package. Roadmap 4.3.2 owns it.                                                       |
| Proved                 | A particular model claim has accepted proof evidence. The assurance dimensions still identify translation and runtime limitations.                                                                                                |
| Refuted                | A checked model witness violates a particular claim. Runtime replay adds evidence about source behaviour but remains a distinct observation.                                                                                      |
| Unknown                | The run failed to settle a claim, for example because it exhausted a resource limit. It is neither proof nor refutation.                                                                                                          |
| Unsupported            | The source uses legal language outside the selected profile. Polean must not silently approximate it.                                                                                                                             |
| Invalid input          | The source, request, claim set, configuration, or transport violates a required contract.                                                                                                                                         |
| Trusted computing base | The components and assumptions whose failure could invalidate a reported assurance claim. Different claims have different trusted computing bases.                                                                                |
| Toolchain tuple        | The exact Rust, Regorus, Lean, and OPA identities a run used, with their digests and enabled features. `make toolchain-smoke` observes it; it is not a proof of any policy claim.                                                 |
| Vertical slice         | A demonstrable user workflow through ingestion, model construction, proof or refutation, reporting, and replay, not an isolated implementation layer.                                                                             |

An application must establish the provenance of subject, resource, and action
attributes. A theorem about supplied tenant identifiers does not authenticate
those identifiers.
[ADR 0002](adrs/adr-0002-first-profile-assurance-boundary.md) states the full
assurance boundary.

**Policy source.** The exact bytes of one policy file, checked by ingestion for
the profile's size bound, well-formed UTF-8, and the absence of NUL. Ingestion
preserves those bytes unchanged, so a hash of them is a hash of what was read.
A policy source is not yet an admitted policy: nothing in the source type says
the bytes belong to the profile.

**Canonical IR bytes.** The single byte encoding of a well-formed policy IR
value: `{"profile":"<id>","rules":[...]}` with no incidental whitespace and one
final line feed, preserving rule and atom order. Roadmap 4.1 binds these bytes
into an evidence bundle and re-derives them to compare a bundle with a policy,
so the encoding is an identity rather than a formatting choice.
