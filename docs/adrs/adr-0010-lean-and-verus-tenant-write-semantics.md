# Architectural decision record (ADR) 0010: check the tenant-write semantics with Lean and a separate Verus companion

## Status

Proposed. The Lean semantics and the Verus specification companion are both
implemented and checked; this record fixes the decisions their implementation
rests on. Acceptance is the owner's, and neither the plan nor a review agent's
recommendation is acceptance.

## Date

2026-12-16.

## Context and problem statement

Technical design §5 fixes the first-profile semantics: a closed six-atom
language, non-empty rule bodies interpreted as conjunction, an ordered rule
list interpreted as disjunction, and five Boolean facts of which `unlocked` is
the complement of `locked`. It states the essential theorem
`evalRequest p r = evalFacts p (α r)` and requires that a separate theorem
connect the executable model to its declarative conjunction/disjunction meaning.

Before 2.2.1 the repository had no Lean policy semantics at all. `PoleanSmoke`
is a compile-time probe that states nothing about policies, and the canonical
encoder's proof (`ADR 0008`) says nothing about evaluation. Python's
design-stage `eval_facts`/`eval_request` sample each other's agreement; they
are not a proof, and promoting them would create a second semantic authority.

Three questions had to be settled before any theorem could be written.

1. **What is the mathematical domain?** A rule body could be represented with a
   non-emptiness invariant or as head-and-tail; a policy could be capped at the
   ingress limits or left unbounded. The answer decides whether a theorem needs
   a premise the ingress happens to satisfy today.
2. **How does the abstraction stay exact?** Six atoms observe five independent
   values. A theorem that assumed same-tenant requests, or that treated
   `unlocked` as an independent observation, would be weaker than §5 or
   inconsistent with it.
3. **What second check corroborates the contract?** The owner asked for an
   unbounded specification proof. It must not be presented as verifying Lean,
   and a green result in one language must never substitute for a red result in
   the other.

## Decision

Adopt this combination.

### The Lean model is unbounded and head-and-tail

`lean/Polean/TenantWrite/Model.lean` declares the request, rule and policy
types. A `Rule` is a `head` atom and a possibly empty `tail`, so `Rule.atoms`
is non-empty by construction and no theorem carries a non-emptiness premise. A
`Policy` is a finite ordered `List Rule` and may be empty. Neither list is
capped: every policy the Rust ingress admits is a member of this domain, but
the theorem does not verify the Rust-to-Lean mapping, and the ingress limits
are not hidden premises. `Facts` holds five Booleans and deliberately omits
`unlocked`.

### Meaning is declarative; evaluation is a separate fold

`Semantics.lean` states `RuleHolds` and `PolicyHolds` over quantified
membership and existence, and `RequestAtomHolds`/`FactAtomHolds` as
propositions following the §5 table. The executable `requestAtom`, `factAtom`,
`evalRule` and `evalPolicy` are written independently, and `requestAtom` reads
the typed request fields through its own six cases rather than calling
`factAtom` after `alpha`. `evalRequest_eq_true_iff` and `evalFacts_eq_true_iff`
connect the two descriptions in both directions, so a pair of constant-`false`
evaluators cannot satisfy the contract by agreeing with each other.

### The abstraction theorem is unconditional

`Abstraction.lean` defines `alpha` to compute the five comparisons, proves
`RequestAtomHolds a r ↔ FactAtomHolds a (alpha r)` by case analysis, and lifts
that pointwise equality through both folds to
`abstraction_preserves : ∀ p r, evalRequest p r = evalFacts p (alpha r)`.
Tenant equality is computed inside `alpha` and is never a premise, so
cross-tenant requests are covered. `unlocked` is the Boolean negation of
`locked`; the complement and order results are consequences of the quantified
meaning, not an optimizer.

### A separate Verus companion corroborates the specification

`verus/policy_semantics.rs` and its three supporting modules state the same
contract over fresh, hand-authored ghost types. Strings are `Seq<char>`, so
equality is exact Unicode scalar-sequence equality. Each recursive fold has a
`decreases` measure. `L-FOLDS`, `L-ATOMS`, `L-ABSTRACTION`, `L-COMPLEMENT` and
`L-EXTENSIONAL` are proved there independently, with concrete non-vacuity
witnesses beside the universal results.

The companion neither verifies Lean nor is accepted by Lean. It is described as
corroboration in its modules, in the technical design, and in the developer
guide, and `make verus` reports it separately from `make lean-semantics`. The
types are hand-authored rather than imported from the production encoder, so
the two languages cannot silently share one enum and one wrong table.

### The development check observes the real boundary

`make lean-semantics` copies the trusted package into a fresh directory under
`target/`, builds the explicit `Polean` target, requires its object file, and
compiles the fixed fixtures and checks with the absolute pinned `lean` and an
explicit fresh import path. A check counts only when it exits zero and writes
nothing to either stream; an overflow, an unexpected byte, a missing artefact
or a zero selected test is a failure. Fixed `#guard_msgs` guards pin the
transitive axioms of every library theorem and each witness theorem, which are
a subset of `propext` and `Quot.sound`.

## Consequences

- The Lean semantics are the authority for the implemented meaning. The Verus
  companion is separate evidence that the same contract is consistent and
  non-vacuous; it cannot repair a red Lean run.
- Cross-language correspondence is **not** proved. The bounded Rust IR, the
  unbounded Lean model and the ghost Verus model have an intended relation,
  exercised by fixtures and review rather than a refinement theorem. That
  remains AX-REPRESENTATION.
- The request attributes are taken as given. Neither equality nor ownership
  comparisons authenticate them, and no runtime is compared.
- Future policy work (2.2.2 enumeration and witnesses, 2.2.4 generated jobs)
  imports `Polean` rather than copying an evaluator; the Verus companion is not
  a reusable runtime library.

## Alternatives considered

- **Represent a rule with a `List Atom` and a non-emptiness proof.** Rejected:
  it puts a structural premise on every theorem and lets a proof-term-shaped
  invariant leak into eventual data literals.
- **Cap the model at the ingress limits.** Rejected: it turns an ingress budget
  into a theorem premise and hides that the model covers more requests than the
  decoder accepts.
- **Promote the Python `eval_request`/`eval_facts` as the semantics.** Rejected:
  it is sampled, not proved, and would create a second semantic authority.
- **Treat the Verus companion as verifying Lean.** Rejected: the two are
  independent specifications. Claiming otherwise would be a false assurance
  claim (ADR 0002, ADR 0006).
- **Rely on `PoleanSmoke` or the encoder proof for evaluation.** Rejected:
  neither states anything about policy decisions.
