# Polean

Polean is an experimental, source-first checker for establishing named security
properties of deliberately constrained Rego policies with Lean-checked model
evidence.

The first vertical slice is intentionally small. It admits one tenant-scoped
write-policy profile, reduces its observable behaviour to five Boolean facts,
and proposes Lean theorems connecting that finite abstraction to every valid
request in the declared input domain. The checker must also preserve positive
access requirements, so replacing a policy with “deny everything” does not pass
merely because it grants nothing dangerous.

## Current reality

This repository contains the start of the trusted frontend — bounded ingestion
and the closed policy IR — the checked Lean model of the tenant-write semantics
with its request-abstraction theorem, and the revision 0.1 design pack. It does
**not** yet contain:

- a Polean command-line implementation;
- a Regorus frontend;
- an OPA conformance runner;
- verified Rego-to-model translation; or
- evidence that a production authorization path refines the model.

`make lean-semantics` checks the fixed Lean model theorems and their controls;
`make verus` runs the separate specification companion. Neither establishes
source-to-model or runtime correspondence.

The library ingests a policy source and represents a policy as a closed,
canonically encoded IR, whose encoder is verified where it ships. It does not
decide whether a Rego source belongs to the profile. Commands and theorem
interfaces shown in the design documents are proposals rather than functioning
APIs.

What does exist is a pinned Rust, Regorus, Lean, and OPA tuple, provisioned
behind digest checks and observed by `make toolchain-smoke`. It shows that the
tools run together; it establishes nothing about a policy. See
[ADR 0003](docs/adrs/adr-0003-pin-the-e0-toolchain-tuple.md).

The distinction matters. The intended first assurance statement is that Lean
checked the admitted policy *model* against six requirements. The source
frontend remains explicitly trusted, while OPA and Regorus supply tested
runtime observations rather than a formal refinement theorem. The theorem takes
the request's subject, resource, and action attributes as given; it does not
authenticate them. See
[ADR 0002](docs/adrs/adr-0002-first-profile-assurance-boundary.md) for the
accepted boundary.

## The example policy

The initial profile models a multi-tenant document service:

- administrators may write resources within their own tenant;
- owners may write their own unlocked resources within their tenant;
- administrator status does not bypass tenant isolation; and
- only write actions may be authorized.

Four safety requirements and two positive access requirements characterize that
behaviour. Six deliberately weakened policies provide concrete regressions,
including cross-tenant administrator access, locked owner writes, non-owner
access, non-write administrator access, deny-all, and administrator-only access.

## Start here

Read the [terms of reference](docs/terms-of-reference.md) for the problem,
users, scope, assumptions, and acceptance criteria. Then read the
[technical design](docs/technical-design.md) for the semantic profile, proof
strategy, trust boundaries, evidence format, orchestration responsibilities,
and vertical experiments.

The [documentation index](docs/contents.md) links the remaining guides and
contracts. The
[bootstrap ADR](docs/adrs/adr-0001-bootstrap-polean-from-the-combobulate-scaffold.md)
records which parts of the Combobulate scaffold were adopted and which were
deliberately deferred.

## Reproduce the design checks

Use Python 3.11 or later:

<!-- tested-example: readme-design-check -->
```bash
python -m venv .venv
. .venv/bin/activate
python -m pip install -r validation/requirements.txt
make design-check
```

The design check validates JSON contracts, including the profile against its
own schema and reviewed vocabulary; renders each fixture from its rule-list IR
under a reviewed module header; enumerates the 32 abstract fact vectors for
seven policy variants; compares concrete and abstract fixture interpretations;
checks that the six requirements characterize the intended decision; replays
each mutation witness against its rule list; and fails if
`validation/witnesses/` holds a witness the current run did not generate.

<!-- tested-example: readme-design-properties -->
```bash
make design-properties
```

The property check searches the admitted input domain rather than the frozen
vectors. It asserts that concrete and abstract evaluation agree, that every
fact vector has a concrete request, that `unlocked` is derived from the locked
fact, that the six claims pin the intended decision, and that rendering is
injective inside the profile bounds. It also decodes rendered text back to its
rule list, which is the stronger renderer guarantee: a left inverse implies
injectivity, so the sampled pair comparison adds nothing the round trip does
not already give. Hypothesis shrinks any counterexample it finds. The example
count printed is Hypothesis's budget, not a measured execution count, and the
string domains are capped, so the search bounds what it reaches.

Neither check parses Rego with OPA or Regorus, and neither invokes Lean. The
model theorem `abstraction_preserves` is checked by `make lean-semantics`; the
model obligations `check_sound` and `witness_sound` remain unproved design
targets. A passing property run is sampling, and it does not upgrade the
explicitly trusted source frontend to a checked translation.

The toolchain observations are smoke checks and runtime observations, not
proofs: Regorus agreeing with OPA on four requests is not conformance evidence.
The [developer guide](docs/developers-guide.md) describes what each target
observes and what a contributor needs to run it.

The Rust gates are:

<!-- tested-example: readme-rust-gates -->
```bash
make check-fmt
make typecheck
make lint
make test
```

## Repository status

Polean is a feasibility experiment. Full Rego support, arbitrary user-defined
invariants, temporal authorization properties, a hosted proving service, and a
replacement policy engine all remain outside the first slice. Unsupported
syntax must fail closed rather than receive an approximation dressed in a lab
coat.

Polean is licensed under the [ISC licence](LICENSE).
