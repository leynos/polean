# Implement Lean policy semantics and exact request abstraction (2.2.1)

This ExecPlan is a living execution plan. Keep `Progress`, `Decision log`,
`Surprises & discoveries`, `Outcomes & retrospective`, `Conformance basis`, and
`Verification plan` current at each milestone and before stopping.

Status: COMPLETE (2026-12-18) — approved by the owner on 2026-12-16 and
implemented as EP-M1 (Lean semantics and development check), EP-M2 (separate
Verus specification companion), and EP-M3 (evidence and documentation). All
local gates are green on the D17 review-repair candidate (see Progress). The
owner accepted the 49/47-file tolerance overrun on 2026-12-18 as a recorded
overrun without raising the 40-file limit (D11).

Branch: `2-2-1-policy-semantics-and-exact-request-abstraction`

Planning base: `561ca1d7a030619fef64f75f5498e2230ae8b822`.

Roadmap item: **2.2.1** in [the roadmap](../roadmap.md).

Planning history: while this ExecPlan was a draft, only this ExecPlan was
changed, and neither publication of the draft pull request nor completion of
its documentation gates authorized implementation. Implementation is complete
and roadmap item 2.2.1 is checked; D11 records the accepted file-count overrun.

## Purpose / big picture

Polean is developing a way to check policy requirements while separating four
claims: source admission, model correctness, source-to-model translation, and
runtime correspondence. This task establishes the mathematical semantics needed
for the first experiment, E0. It does not deliver the source-through-proof
workflow itself.

Planning-time view: Rust ingests bounded source and constructs the closed
policy intermediate representation (IR). An IR is structured policy data rather
than source text. Its canonical encoder is verified; the Lean policy semantics
and request-abstraction theorem described below were planned here, are now
implemented in `lean/Polean/` and `verus/`, and are checked by
`make lean-semantics` and `make verus`. Python's design checks are not
substitutes for these proofs.

The pinned Lean toolchain checks two evaluations of the same policy: one
reading typed request fields, the other reading five Boolean observations. A
universal theorem establishes that their answers agree for every policy in this
model and every typed request. A separate theorem connects evaluation to the
declared meaning of conjunction and disjunction.

For example, the baseline administrator rule requires the same tenant, a write
action and an administrator role. A fixed cross-tenant administrator request
must evaluate to false. Removing the tenant atom from that rule must make the
same request evaluate to true. These are useful semantic examples, not yet a
universal tenant-isolation certificate or a source-runtime comparison.

The observable deliverable is a reproducible development check,
`make lean-semantics`, with fresh Lean artefacts, exact theorem-type checks,
axiom-dependency checks, positive examples and intentionally rejected controls.
A separately reported `make verus` result establishes the corresponding
abstract specification properties. Verus does not check Lean code and its
result must never be substituted for the Lean result.

## Constraints

- Obtain explicit approval of this plan before changing implementation, tests,
  build configuration, contracts, ADRs or other documentation.
- Preserve the immutable `polean.tenant-write.v0` contract. Its bounded grammar
  is an experiment, not the end-state contract for arbitrary pure Rego over
  supplied facts. Do not add a generic profile registry or another hard-coded
  application engine in this task.
- Keep the four assurance claims separate. This work does not prove Rego
  admission, source translation, OPA/Regorus equivalence, attribute
  authenticity, application enforcement, or operational tenant isolation.
- Keep `unlocked` as the complement of `locked`. There are six atoms but only
  five independent Boolean observations. Tenant equality is never a theorem
  precondition.
- Preserve exact Unicode scalar-sequence equality, including empty strings.
  Do not normalize, trim, case-fold, or resolve aliases. The mathematical
  request domain has no transport-size restriction.
- Keep rule bodies structurally non-empty and policies possibly empty. Preserve
  order and multiplicity in representations. Do not introduce an optimizer.
- Do not add a production Rust evaluator, request decoder, serializer to Lean,
  command-line interface (CLI), report format, or evidence-bundle format.
- Do not accept user Lean, Lake files, compiled proof modules, native libraries,
  or plug-ins. All fixtures here are trusted repository-owned test inputs.
- Accepted proof modules contain no `sorry`, `admit`, new axioms,
  `native_decide`, unsafe or partial definitions, external proof bodies,
  termination assumptions, or equivalent shortcuts. Deliberately bad controls
  are isolated test inputs, never imported by accepted modules.
- Do not modify existing tool versions or dependency pins. Use the existing
  exact-pinned test dependencies. A new dependency or pin change requires an
  approved deviation.
- Follow `AGENTS.md`: Rust modules begin with Rustdoc, stay below 400 lines,
  and ordinary functions below 70 lines unless a reason is documented. Apply
  the same small-module discipline to the new Lean and proof files.
- Use CodeGraph MCP for repository exploration. Its missing Lean/raw-config
  coverage is a limitation, not permission to switch exploration tools. Editing
  the explicitly selected deliverable and inspecting gate logs are distinct
  from exploration. If necessary source context remains inaccessible, report
  the gap and request permission before using another exploration tool.
- Run candidate gates sequentially through `scrutineer`, using the shared Cargo
  cache and existing compiler admission. Do not bypass compiler wrappers or
  interfere with other agents. Build under `target/`, not `/tmp`.
- Keep completed ExecPlans historical. Do not repeat checked tasks or introduce
  compatibility aliases, parallel APIs or migration shims for these new
  development-only interfaces.

### Explicitly out of scope

Production admission is 2.1.2; strict request decoding is 2.1.3. Enumeration
coverage and concretization, including `allFacts` and `alpha (gamma f) = f`,
belong to 2.2.2. Claim checking and witness soundness belong to 2.2.3.
Generated policy jobs, promotion of the audit worker, and exact policy-job
settlement belong to 2.2.4. Supervision and source/runtime observations belong
to 2.3.

The complete six-claim family is 3.1.1, after the generality work in 3.3. This
plan neither closes those obligations nor implements public `prove` or
`verify`. The post-E0 compositional language and declarative invariant syntax
remain separate work. No sandbox, provenance-hardening framework, general
mutation runner or new proof-report protocol is authorized here.

## Context and orientation

The inspected base is `561ca1d7`. It matched `origin/main` and the live remote
`main` during reconnaissance. Local `main` was older and was not used as the
base. The clean session branch was renamed to the requested task branch; no
shared history was rewritten. The task's remote branch did not yet exist.

Start with [documentation contents][contents], [terms of reference][terms],
[technical design][design] and [repository layout][layout].

[contents]: ../contents.md
[terms]: ../terms-of-reference.md
[design]: ../technical-design.md
[layout]: ../repository-layout.md

### Current implementation and integration points

`src/ir/model/interface.rs` owns `Atom::ALL`, `Atom::name_str`, `Rule::new`,
`Rule::atoms`, `Policy::new`, `Policy::rules` and canonical encoding. At this
base, `Rule::new` rejects zero or more than 16 atoms; `Policy::new` permits
zero through 16 rules. `tests/ingestion/contracts.rs` checks the enum names
against `contracts/profile.json`. The canonical-encoding theorem says nothing
about policy evaluation.

`lean/lakefile.toml` currently defaults to `PoleanSmoke`. It also registers the
renderer and audit worker separately. The smoke theorem explicitly states
nothing about policies. `tests/toolchain/smoke/mod.rs` contains
`lean_reports_pinned_version` and `lean_builds_smoke_library`; the latter
builds an explicit target and checks for its `.olean` file, Lean's compiled
module artefact. These are the integration precedents, not existing policy
proofs.

Use the pinned binaries located through `toolchain-pins.json` under
`.polean/tools/lean/<sha256>/bin/`. Do not resolve Lean through ambient `PATH`
or elan. `tests/toolchain/support/mod.rs` supplies pin/path support;
`tests/toolchain/smoke/audit/runner.rs` and `render.rs` illustrate
child-process observations. Reuse suitable support without promoting the
boundary supervisor or creating a general process framework.

The four existing Verus entry points are `verus/admission_recognizer.rs`,
`verus/audit_settlement.rs`, `verus/boundary_capture.rs` and
`verus/policy_canonical.rs`. Registration also involves `Makefile`,
`scripts/check_verus_controls.py`, its tests, and both event path filters in
`.github/workflows/proofs.yml`. Their shared-source Rust proofs are not a
Lean-to-Rust bridge.

`validation/validate_design.py` contains design-stage `facts_of`, `eval_facts`
and `eval_request`. `validation/property_fixtures.py` samples their agreement.
Do not promote or transliterate those functions as a second semantic authority.

### Reconciled status and dependencies

The roadmap marks 1.2.1–1.2.4 and 2.1.1 complete. Only 2.1.1 is a prerequisite
of 2.2.1, so the open 2.1.2 and 2.1.3 tasks do not block this work. However,
2.2.2 cannot complete its serialized-witness obligation without 2.1.3.

The execution-boundary decision, ADR 0007, is accepted; the roadmap records
ratification of the 1.2.3 plan's D20/D25/D26 on 2026-11-28. That plan's D23
already records a sponsor-approved budget revision. Do not reopen these from
stale notes. Decision numbers are local to each plan.

ADR 0009 remains **Proposed** in this tree. The technical design and roadmap
already preserve the general pure-Rego direction, which the present request
also explicitly requires. This plan neither accepts ADR 0009 on the owner's
behalf nor treats its acceptance as a blocker for frozen E0 semantics.

`docs/references.md` does not exist. Use the technical design's footnotes and
the terms of reference's References section instead; do not create a
replacement reference document in this planning change. Concurrent planning may
reserve the next ADR number, so select an unused number at implementation time
rather than assuming that 0010 is free.

### Evidence limitations

CodeGraph supplied Rust symbols, relationships, indexed documentation and the
Makefile recipes. It did not expose Lean source bodies or the raw JSON pin
contents. Documentation names Lean 4.35.0, but that is not an independent
observation of the installed pin. Before implementing, reconcile the actual
Lake roots, module names and pin identity using available CodeGraph context and
the existing smoke check. If the source gap prevents a safe edit, ask for a
narrow exception to the exploration constraint; do not guess or upgrade tools.

### Budget survey

The complete change includes three Lean modules, fixed proof checks and
fixtures, a small Rust observation boundary, behavioural tests, a standalone
Verus development, control registration, Lake/CI wiring and durable guidance.
It is not merely the line count of `abstraction_preserves`.

The historical survey in the completed 2.1.1 ExecPlan records these comparisons:

- 1.2.1 allowed about 1,200 net lines and 30 files, with named generated-file
  exclusions.
- 1.2.2 estimated about 4,000 lines and 40 files, then delivered 14,072 net
  lines across 96 files. Its retrospective approval does not authorize another
  overrun; the available survey does not adequately explain its original miss.
- 1.2.3 estimated about 3,000 lines and 30 files, delivered 9,406 net lines
  across 66 files, and revised its trigger to 15,000 in D23. It records an
  estimate error rather than scope growth.
- 2.1.1 revised its initial 700-line proof estimate and split budgets into
  8,000 code, 100 configuration and 1,300 documentation lines, with 55 files.
  It delivered about 7,100 net code lines. Its first milestone exceeded its
  1,400-line allocation by 77 lines and recorded explicit acceptance.

Original figures not retained in those current documents are unknown. These
examples justify explicit integration/proof contingency, not another tiny
estimate or automatic permission to increase it. This plan removes the proposed
literal generator and report parser to keep that contingency bounded.

### Documentation and skill signposts

Use
[the complexity guide](../complexity-antipatterns-and-refactoring-strategies.md)
for helper boundaries, [the vocabulary](../context.md) for assurance terms,
[the developer guide](../developers-guide.md) for gates and proof registration,
and [the documentation style guide](../documentation-style-guide.md) for ADRs
and British English with Oxford spelling.

Follow [dependency-injected testing][di-tests], [the doctest guide][doctests],
[rstest fixture guidance][rstest-guide] and [scripting standards][scripts]. Do
not mutate the process environment in tests; configure each child explicitly.
The guides' suggested libraries are not permission to add dependencies.

[di-tests]: ../reliable-testing-in-rust-via-dependency-injection.md
[doctests]: ../rust-doctest-dry-guide.md
[rstest-guide]: ../rust-testing-with-rstest-fixtures.md
[scripts]: ../scripting-standards.md

The required `codegraph-mcp`, `kani`, `rust-router` and `verus` skills loaded
successfully. Also used: `execplans`, `rust-verification`, `rust-unit-testing`,
`proptest`, `logisphere-experts`, `firecrawl-mcp`, and `en-gb-oxendict-style`.
There was no missing-skill fallback. Kani was considered and is not selected
for this task, for the reasons below.

## Conformance basis

All repository references in this section refer to the planning base. The terms
of reference are draft v0.1, dated 2026-10-04; G2–G4 motivate the later claims
and witnesses, but this task supplies their semantic foundation only. The
technical design is the living revision updated 2026-12-03: §§3–6, §10 V1–V2,
and §§12–13 govern this work.

ADR 0002 governs assurance separation. ADR 0003 governs the pinned toolchain
and requires evidence when Lake configuration changes. ADR 0006 distinguishes
proof integrity from operational integrity. ADR 0008 and the delivered 2.1.1
work supply the existing IR, without a semantic correspondence claim. ADR 0009
is proposed direction, not an accepted decision in this plan.

Use these selective trace identifiers:

- **REQ-MEANING:** technical design §§4.2, 5 and V1 → EP-M1 → six atom-case
  proofs, exact-string fixtures and declarative-semantic theorems.
- **REQ-ABSTRACTION:** technical design §5 and V2 → EP-M1 → the exact universal
  `abstraction_preserves` type, kernel check and dependency audit.
- **REQ-COMPANION:** the owner's explicit Verus requirement → EP-M2 → separate
  well-founded specification proofs and meaningful negative controls.
- **REQ-OBSERVATION:** ADR 0003 and the development proof boundary → EP-M1 and
  EP-M3 → pinned fresh builds, non-zero test inventory, rejected bad controls,
  and full toolchain smoke evidence.
- **REQ-SCOPE:** ADRs 0002/0006, roadmap E0 and the pure-Rego constraint → all
  milestones → unchanged v0 contracts and explicit limits in the guides.

The observed gaps are missing Lean policy semantics, missing universal proof,
missing integration coverage for those modules, and missing Verus corroboration
of this specification. There is no missing production Rust evaluator to fill.
V1's later source/profile-adapter correspondence is not discharged merely by
checking the six Lean constructors; record that remaining boundary explicitly.

## Verification plan

### Abstract model and behavioural contract

Define the mathematics before implementing its evaluators. A request contains
`subject.tenant`, `subject.id`, `subject.role`, `resource.tenant`,
`resource.owner`, `resource.locked`, and `action`. All but `locked` are finite
valid strings; `locked` is Boolean. A malformed JSON document is not a request
in this mathematical type. Its future rejection belongs to 2.1.3, not to a
false policy decision.

A rule has a head atom and a possibly empty tail. Its atom sequence is
`head :: tail`. A policy is a finite ordered list of rules, including the empty
list. Mathematical lists have no 16-element cap: every Rust-admitted policy is
within this domain, but this theorem does not verify the Rust-to-Lean mapping.
The ingress limits stay unchanged and are not hidden theorem premises.

The following table is the normative six-tag contract for both developments.
The implementation must copy it into technical-design §5 and cite it from the
proof modules. T, W, A, O and L name the five observations, not additional
atoms.

| Wire atom       | Lean constructor | Request meaning                       | Fact meaning |
| --------------- | ---------------- | ------------------------------------- | ------------ |
| `same_tenant`   | `sameTenant`     | Subject tenant equals resource tenant | T            |
| `write_action`  | `writeAction`    | Action equals `"write"`               | W            |
| `admin_role`    | `adminRole`      | Subject role equals `"admin"`         | A            |
| `owns_resource` | `ownsResource`   | Subject ID equals resource owner      | O            |
| `locked`        | `locked`         | Resource locked equals true           | L            |
| `unlocked`      | `unlocked`       | Resource locked equals false          | Not L        |

_Table 1: The normative six wire atoms and the observations they read._

Use declarative relations, meaning propositions rather than executable folds:
`RequestAtomHolds` follows the request column; `FactAtomHolds` follows the fact
column. A rule holds exactly when every member of its atom sequence holds. A
policy holds exactly when some member rule holds. Define these using
membership, universal quantification and existence, not by calling the
evaluators or `List.all`/`List.any`.

`alpha` computes the five comparisons. `requestAtom` reads actual request
fields through its own six cases; it must not be defined by calling `factAtom`
after `alpha`. `factAtom` reads the five fields and derives `unlocked` by
negation. The two policy evaluators use conjunction for a body and disjunction
for rules. This is a declarative relation independent of the executable folds,
not a claim of independently authored specifications.

### Proof sketch and invariants

The following are obligations, not axioms or speculative source scaffolding.
Proposed lemma boundaries may be refined when verification conditions are
known. Do not commit unproved declarations to make a milestone appear complete.

1. **INV-SHAPE / L-SHAPE:** a rule's atom list is non-empty by construction;
   every policy is finite and may be empty. Prove the projection's
   non-emptiness and positive length. No extra non-emptiness premise belongs on
   the main theorem.
2. **INV-ATOMS / L-ATOMS:** each executable atom result is true exactly when
   its declarative relation holds. Case over all six constructors. Establish
   `RequestAtomHolds a r ↔ FactAtomHolds a (alpha r)` from the table, not from
   an assumed preservation equation.
3. **INV-FOLDS / L-FOLDS:** conjunction evaluates true exactly when every
   atom holds, and disjunction evaluates true exactly when a rule holds. Use
   structural induction over the tail and rule list, with empty-tail true and
   empty-policy false as base cases. Derive false iff no rule holds. These
   results prevent a pair of constant-false evaluators from satisfying the
   intended contract while trivially agreeing with each other.
4. **INV-ABSTRACTION / L-ABSTRACTION:** for every policy `p` and typed request
   `r`, prove `evalRequest p r = evalFacts p (alpha r)`. Lift the atom result
   through the two folds, or compose the declarative equivalences. Both routes
   must establish the same unconditional statement; proof decomposition is an
   implementation choice.
5. **INV-COMPLEMENT / L-COMPLEMENT:** `unlocked` is the complement of `locked`
   in both evaluators and relations. A body containing both cannot hold.
   Establish this from Boolean negation, not a sixth fact or a consistency
   premise excluding requests.
6. **INV-ORDER / L-EXTENSIONAL:** duplicate atoms and permutations do not change
   the decision, although the representation retains them. Derive the result
   from quantified membership semantics; do not add rewriting or optimization
   code. The corresponding Verus statement uses the same membership relation.
7. **INV-INHABITED / L-WITNESSES:** exhibit true and false cases for each atom,
   policy allow and deny cases, requests with different abstractions, and
   distinct requests with the same abstraction. These establish non-vacuity and
   information loss, not full fact-vector coverage or a right inverse.

Lean is the authority for the implemented semantics. The root theorem must have
this exact type, with no additional premise:

```lean
∀ (p : Polean.TenantWrite.Policy) (r : Polean.TenantWrite.Request),
  Polean.TenantWrite.evalRequest p r =
    Polean.TenantWrite.evalFacts p (Polean.TenantWrite.alpha r)
```

A fixed check must use `abstraction_preserves` at that type. A `#check` of an
unconstrained name alone is insufficient: it could merely print a weakened
statement. Check the executable/declarative equivalences the same way.

### Substantive Verus companion

Verus is warranted for the owner's requested unbounded specification reasoning:
the relation between recursive Boolean folds, quantified rule meaning and exact
abstraction. It is not warranted for diagnostics, file copying, subprocess
plumbing or gate orchestration.

Use fresh, clearly labelled specification types under
`verus/policy_semantics.rs` and small supporting files. Model strings as
`Seq<char>`, with exact equality and literal sequences for `admin` and `write`.
Use a six-variant atom type, a head-and-tail rule and ordered rule sequences.
Do not import the production encoder just to obtain its enum. The table above
states the constructor relation; hand-authored six-tag witnesses detect drift.
It is not a machine-checked relation between the two languages.

Define quantified `rule_holds` and `policy_holds` independently of recursive
Boolean specifications. Prove L-SHAPE through L-WITNESSES for this model,
including each of the six atom arms, both fold directions and the universal
request/fact equality. Every recursive definition and proof must have a
well-founded decreasing length. A `requires` clause that repeats the desired
conclusion does not discharge anything.

If the pinned verifier cannot support `Seq<char>`, record the actual failure
and stop for a representation decision. Do not silently switch to arbitrary
integers, exclude Unicode cases, add an uninterpreted equality axiom, or trust
an external body. A scalar-code-point model would need explicit validity and
representation obligations before approval.

Run the complete registered proof set, not only a selected successful lemma.
Use the pinned runner and existing control scanner. Check whether this pin
supports `--no-cheating`; if so, add a focused no-cheating run as supplementary
evidence. Do not invent that flag for an older pin. The source scan, reviewed
trust inventory and full ordinary `make verus` remain mandatory regardless.

The companion proves its own mathematical specification. It neither proves Lean
implementation refinement nor supplies a certificate accepted by Lean. This
extra development corroborates the contract; it must be described as such in
the new ADR, module documentation and evidence summary.

### Trusted assumptions and remaining gaps

- **AX-LEAN:** trust the pinned Lean kernel, supported core definitions and the
  checking environment. Actual theorem dependencies must be a subset of
  `propext`, `Quot.sound` and `Classical.choice`, preferably smaller. Do not
  require all three or accept any additional axiom.
- **AX-VERUS:** trust the pinned Verus/Z3/vstd verification stack and its
  documented specification semantics. Inventory imported trusted facilities;
  the absence of new `assume` statements is not proof that the stack has none.
- **AX-TOOLS:** provisioning's digest checks and the existing pin resolver
  identify the tools; filesystem/process results are supplied by the host.
  Environment provenance hardening remains separate work under ADR 0006.
- **AX-REQUEST:** requests supply their attributes correctly. Neither equality
  nor ownership comparisons authenticate those attributes.
- **AX-REPRESENTATION:** no formal Rust–Lean or Verus–Lean correspondence proof
  is delivered. The bounded Rust IR, unbounded Lean model, and ghost Verus
  model have an explicit intended relation, with fixtures and review rather
  than a cross-language theorem.

Do not attempt to verify third-party internals. Exercise repository-owned
integration against the actual pinned tools. A failed or unavailable tool is
incomplete evidence, not an assumed successful proof.

### Methods and evidence per obligation

For INV-SHAPE, INV-ATOMS, INV-FOLDS, INV-ABSTRACTION, INV-COMPLEMENT and
INV-ORDER, the primary artefacts are the named Lean theorems and their exact
fixed checks in EP-M1. `make lean-semantics` must build them freshly and accept
only the expected statements and axiom dependencies. EP-M2 proves the
corresponding specification results with `make verus`; report its result
separately. Both domains are unbounded finite sequences, not a bounded search.

For INV-INHABITED, keep named, kernel-reduced Lean witnesses and proved Verus
witnesses beside the universal results. Require both outcomes for every atom,
an allowing baseline request, a denying empty policy, a cross-tenant request,
and an alpha collision between different valid requests. Include a 17-atom body
and a 17-rule policy as concrete model examples so an accidental ingress cap is
visible. This does not authorize those sizes at Rust ingress.

Fixed Lean fixtures must cover the baseline `[T,W,A] ∨ [T,W,O,U]`, where U is
`unlocked`; the weakened administrator body `[W,A]`; same-tenant locked admin
allow; locked non-admin owner deny; unlocked owner allow; non-write deny;
empty-policy deny; duplicate/reordered atoms; and `[locked,unlocked]` deny. For
each atom, supply a true and false request and fact example.

String fixtures include empty tenant/ID/role/owner, empty-versus-nonempty,
`admin` versus `Admin` and `ADMIN`, exact `write` versus a trailing-space near
miss, an astral scalar, and U+00E9 versus U+0065 U+0301 in both operand orders.
Expected decisions come from the normative table, not the Python evaluator. Use
fixed literals, not a generated-source emitter.

**INV-OBSERVATION** applies to the real test boundary: a direct compiler check
succeeds only with successful exit and empty raw stdout and stderr, followed by
an independent fresh-artefact check. Expected Lean messages are consumed by
exact `#guard_msgs` checks. Lake's build chatter has a separate log and must
not be fed into this silent-output contract.

Use `rstest` for the finite observation matrix: silent success; non-zero exit;
non-empty stdout; non-empty stderr; whitespace-only output; invalid UTF-8; and
missing fresh artefact. Use `googletest` for result/error shape and
`pretty_assertions` for exact bytes. These dependencies already exist.

Use a lightweight `proptest` property against the actual raw-byte observation
helper: a successful empty observation is accepted; appending any generated
non-empty byte vector to either stream is rejected; unsuccessful statuses are
rejected for any generated streams. Bound each stream to 4,096 bytes, use 256
cases per property, avoid rejection filters, retain failing seeds and promote
shrunk failures to named tests. Cover both streams and both statuses by
construction; log the effective seed/configuration. This tests integration
sensitivity, not the policy theorem. A trim/lossy-UTF-8/status-ignoring mutant
must fail a named case or property.

Kani is not selected: the semantic guarantee needs unbounded induction and
lives in Lean, while invoking Lean crosses an external process boundary. The
small Rust observation helper needs ordinary examples and byte-range sampling,
not another model. No `insta` snapshot is needed because this task introduces
no multivariant output format; exact bytes and pinned Lean diagnostics are
clearer. Do not create a formatter solely to justify snapshots.

### Negative controls and proof integrity

Run controls only in disposable copies under `target/`; never weaken tracked
accepted sources. First verify the unmodified baseline. Require each control's
intended diagnostic or failed obligation, not just any non-zero exit:

- Drop the first atom from executable rule evaluation: reject at the
  executable/declarative theorem or its named head-sensitive witness.
- Change `unlocked` to `locked` in both executable evaluators: the abstraction
  equality alone may survive; the complement theorem or true/false witnesses
  must reject it.
- Make empty policy return true in both evaluators: reject at empty-policy or
  declarative semantics, even if their mutual agreement survives.
- Weaken `abstraction_preserves` by adding a same-tenant premise: reject the
  fixed use at the unconditional expected type.
- Introduce native computation into a closed witness, or an admitted proof:
  reject the unexpected transitive axiom. For the admitted-proof control,
  require the axiom-guard mismatch as well as any warning; a warning alone does
  not establish axiom-check sensitivity.
- Omit the expected output artefact or select a zero-work build: the harness
  rejects it. A pre-existing `.olean` is not sufficient evidence.

The first three semantic controls must also reject in the Verus development at
named semantic obligations. Extend `scripts/check_verus_controls.py` and its
registration tests for this tree. Reject new assumptions, admissions, external
bodies/specifications, uninterpreted declarations, assumed termination and
unchecked recursion. Keep any scan extension scoped and regression-tested.

A syntax/import error, timeout, missing tool or unrelated proof failure is not
a semantic mutation kill. Record an inconclusive control and repair its setup.
Remove temporary faults, then replay the clean baseline.

### Proposed behavioural specification

Add `tests/features/policy_semantics.feature` and bindings under
`tests/toolchain/smoke/semantics/bdd.rs`, using the existing `rstest-bdd`
dependencies. These are development-check behaviours, not public CLI scenarios.
The three scenarios belong to REQ-MEANING, REQ-ABSTRACTION and REQ-OBSERVATION:

```gherkin
Feature: Checked tenant-write semantics
  Scenario: The tenant guard changes the cross-tenant decision
    Given the fixed baseline and weakened administrator policies
    And a write request from an administrator in another tenant
    When the pinned Lean checks the fixed semantic examples
    Then the baseline decision is false
    And the weakened-policy decision is true
    And the universal abstraction theorem has its exact expected type

  Scenario: A conditional replacement is not the universal theorem
    Given a scratch theorem requiring equal tenants
    When the fixed check uses it at the unconditional abstraction type
    Then Lean rejects the expected theorem-type check
    And the development check does not report success

  Scenario: A shortcut cannot supply accepted semantic evidence
    Given a scratch witness with a native-computation axiom
    When the fixed axiom-dependency check runs
    Then the unexpected axiom is rejected
    And the development check does not report success
```

Share the clean result within one test process rather than launching a compiler
per assertion or BDD step. Each negative fixture has its own scratch state.
Keep eight new ignored tests in the focused lane: one clean root check, three
BDD scenarios, three parameterized semantic controls and one admitted-proof
axiom control. Record their actual generated names with `--list`; zero selected
tests is a gate failure. Conventional unit/property tests remain non-ignored
under `make test`.

## Plan of work

All paths and new targets below are proposed, not current implementation.
Proceed milestone by milestone only after approval. At every plateau record
requirements discharged, evidence, measured size, remaining gaps and deviations.

### EP-M1 — checked Lean semantics through the real development boundary

Deliver REQ-MEANING, REQ-ABSTRACTION and the Lean part of REQ-OBSERVATION.

First reconcile the actual Lean files and pins. Preserve `PoleanSmoke`,
`PoleanRenderer` and both existing audit executable targets. Add a separate
`lean_lib` named `Polean` and explicit default/build targeting; do not put
policy semantics inside the renderer. No new Lean package dependency is
required.

Use `lean/Polean/TenantWrite/Model.lean` for types, `Semantics.lean` for
declarative relations and executable evaluation, and `Abstraction.lean` for
`alpha` and the preservation results. `lean/Polean.lean` is a small import
root. Keep policy modules independent of `Lean`, `Lean.Replay`, audit-worker
internals and metaprogramming APIs.

Put hand-authored policies and requests in
`examples/semantics/lean/SemanticsFixtures.lean` and the fixed type, witness
and axiom checks in `examples/semantics/lean/SemanticsChecks.lean`. Keep them
outside the library: they are trusted fixtures, not public proof jobs. The
fixed checks import the freshly built root, use each theorem at its explicit
expected type, and guard the exact axiom output for the semantic roots and
witness roots. Record the actual axiom sets observed on the pinned version;
never infer them from tactic names.

Add the small observation helper and unit/property tests under
`tests/toolchain/semantics/`, with the ignored real-tool runner under
`tests/toolchain/smoke/semantics/`. Wire both into the existing single
toolchain test binary. Reuse pin, path and capability-filesystem helpers. The
runner copies only trusted package sources/configuration into a new directory
under `target/polean-semantics/`, never an existing `.lake` tree, and builds
the explicit `Polean` target. It requires fresh model and abstraction `.olean`
artefacts. Then it invokes the absolute pinned `lean` on the fixed checks with
an explicit fresh import path and separately captured streams.

Use child-local environment configuration with no ambient `LEAN_PATH`. Bound
each new Lean build/check invocation to five minutes, kill only its owned
process group on expiry, reap it, and preserve diagnostics. Use existing
bounded support where suitable; otherwise add a narrowly scoped test helper,
not a supervisor. Cap captured diagnostics at 1 MiB per stream and treat
overflow as failure, not truncated success. Do not apply the five-minute limit
to Cargo's compiler-admission queue or the entire existing smoke suite.

Add `make lean-semantics`, depending on `tools`, to run the focused ignored
lane. Include the feature scenarios and negative controls above. Keep them
reachable from the existing `make toolchain-smoke` `smoke::` filter. Extend
`.github/workflows/toolchain.yml` path filters for the new fixtures and
support, without adding an independent CI framework.

**Red:** write the observation unit cases and fixed theorem checks first. The
focused tests must expose the missing acceptance helper or expected
module/root; record that initial failure. Separately demonstrate the semantic
controls' intended failures once the definitions exist. Missing imports are
red-stage integration evidence, not successful semantic controls.

**Green/refactor:** implement the smallest definitions and proofs, then run the
same checks and the eight-test real lane. Refactor only after those checks
pass; retain the direct request evaluator and independent declarative relations.

Update technical-design §5, repository-layout and developer guidance with the
actual module ownership and proof boundary in this milestone. Create a proposed
ADR with the next unreserved number for structural non-emptiness, unbounded
model versus ingress bounds, and separate Verus corroboration. Its acceptance
must quote actual owner approval, not a review agent's recommendation.

Acceptance: the focused lane reports eight executed/passing tests, all exact
root checks succeed, the fresh artefacts exist, and each negative fixture is
rejected for its intended reason. Run the ordinary gate sequence below and
`make toolchain-smoke`. The latter supplies ADR 0003 evidence for the Lake
change. No claim checker or serialized request boundary exists at this plateau.

### EP-M2 — exhaustive companion specification proof

Deliver REQ-COMPANION without changing the accepted Lean semantics.

Implement the specification and well-founded proofs described above in
`verus/policy_semantics.rs` and small supporting files, including concrete
non-vacuity witnesses. Register the entry point in `VERUS_PROOF_FILES`, a
`ProofTree` and controls in `scripts/check_verus_controls.py`, the registration
and scanner tests under `scripts/tests/`, and both `proofs.yml` event filters.
Do not regenerate or re-prove an unrelated subsystem as a new deliverable.

**Red:** establish an actual open semantic obligation or assertion failure for
an incomplete fold/abstraction argument. Do not insert an admission to let the
rest compile. Add registration tests that fail until the new tree and control
inventory are wired. **Green:** discharge every obligation from the declared
premises and demonstrate the three semantic controls. **Refactor:** reduce
proof duplication while replaying the full proof and control sets.

Acceptance: `make verus` exits zero, the new tree has a non-zero verified
obligation count and zero errors, and every registered control is rejected at
its intended obligation. Record counts from the run rather than predicting a
number of solver obligations. Run `make test-scripts`, the ordinary gates and
`make toolchain-smoke` because scripts changed. Record the clean Lean result
separately; a green Verus run cannot repair a red Lean run.

Update the ADR, technical design, developer guide and proof inventory with the
actual representation, trusted dependencies and lack of a formal language
bridge. If a proof needs different premises or a new trusted facility, stop and
propose a deviation before proceeding.

### EP-M3 — reconciliation and delivery evidence

Deliver REQ-SCOPE and close the integrated acceptance ledger.

Re-run the exact focused test inventory, all selected repository gates, the
fresh Lean checks and the complete Verus proof/control lane on the candidate
revision. Verify that no admitted proof, mutation or stale build output remains
in the accepted sources. Record logs, tool identities, theorem names/types,
actual axiom sets, executed test counts and proof/control counts in this plan.

Update `docs/users-guide.md` to describe the new Lean library/development check
and its limits, not a working CLI. Update `docs/context.md`,
`docs/repository-layout.md`, `docs/developers-guide.md`, technical-design §§5,
6 and 10, and `docs/contents.md` for the added ADR/plan. No machine-readable
contract changes are intended; if one becomes necessary, stop and reassess
scope. Do not rewrite completed plans or accept ADR 0009 incidentally.

Reconcile each conformance item and upstream assumption. Only when every
accepted deliverable and its evidence is complete may the implementer mark
roadmap 2.2.1 done. Leave 2.2.2–2.2.4 and the generality tasks unchanged.
Completion of this plan must not be described as completion of E0.

Each milestone is a validated plateau. M1 leaves useful checked Lean semantics;
M2 adds separate specification corroboration; M3 records delivery. None needs
compatibility machinery. If a plateau fails, retain the last validated commit,
report the gap and do not continue as though it passed.

## Concrete steps and commands

Run commands from this worktree, not the original checkout. Prefer Make
targets. All new target/test names in this section must be implemented in EP-M1
before being reported as available.

The current Makefile was verified through CodeGraph. `make test` runs the
compile-fail warmup, Nextest over all targets/features, then warning-denied
doctests. `make lint` includes interrogate, Whitaker, YAML/action lint, Rustdoc
and Clippy; do not run bare `cargo dylint`. `make check-fmt` includes Rustfmt
and Markdown table checks. `make all` does not include the toolchain, script or
Verus lanes.

Planning-only gates are `make check-fmt` and `make markdownlint`. Code
milestones use this sequence, with `scrutineer` as the sole full gate-runner:

```bash
set -o pipefail
branch=$(git branch --show-current)
for gate in check-fmt markdownlint typecheck lint test; do
  make "$gate" 2>&1 | tee "/tmp/${gate}-polean-${branch}.out"
  statuses=("${PIPESTATUS[@]}")
  if [ "${statuses[0]}" -ne 0 ]; then exit "${statuses[0]}"; fi
  if [ "${statuses[1]}" -ne 0 ]; then exit "${statuses[1]}"; fi
done
```

Run the additional applicable targets sequentially, with the same `pipefail`
and exit-code-preserving logging. Use revision-suffixed log names when
retaining multiple red, green or control runs; do not overwrite failure
evidence.

```bash
make test-scripts
make lean-semantics
make toolchain-smoke
make verus
make design-check
make design-properties
make design-boundary
```

`test-scripts` is required when scripts or their registration tests change. The
three design targets are retained as final regression evidence; they do not
discharge Lean obligations. Run `make install-verus` once if the pinned tools
are absent, then run `make verus` with `VERUS_FLAGS` unset for acceptance.
`make verus` runs `verus-proof` followed by `verus-controls`. Installation is
not a proof result.

The proposed focused target has this test selection, after provisioning:

```bash
cargo test --locked --all-features --test toolchain -- \
  --ignored --test-threads=1 smoke::semantics::
```

The pure Rust observation tests are selected by:

```bash
cargo test --locked --all-features --test toolchain semantics::observation
```

Use these listing commands to confirm that the named cases are selected:

```bash
cargo test --locked --all-features --test toolchain -- \
  --ignored --list smoke::semantics::
cargo test --locked --all-features --test toolchain -- \
  --list semantics::observation
```

Expected focused evidence is eight ignored integration tests actually executed,
three BDD scenarios among them, the finite observation table, and 256
successful cases for each of the byte-range properties. If macro-generated
names differ, update the filters and this plan before accepting the result. A
zero-test exit is a harness failure, not a pass.

The runner's underlying Lean commands are an absolute pinned
`lake --dir <fresh-package> build Polean`, followed by absolute pinned
`lean -o <fresh-check-output> <fixed-check-file>`, with the fresh library path
set explicitly. Log resolved paths and version identity without duplicating pin
digests as new authorities. The runner must check output presence and the
silent-output contract; a printed “Nothing to build” is not fresh evidence.

`make boundary-probe` is host-only and is not selected: this plan does not
change its files, feature or dependencies. If that scope changes, stop before
adding it incidentally. No manual application, browser or network workflow test
is applicable to this Lean-library task.

### Failure classification and recovery

Use distinct diagnostic labels in the test harness and evidence ledger, not a
new public exit-code protocol:

- `PROOF`: a named theorem, example, exact-type or axiom check failed. Preserve
  the diagnostic and fix the actual obligation; do not broaden the allowlist.
- `SETUP`: a pinned binary, prerequisite, source or import path is missing.
  Provision or correct it, then rerun; this is not a semantic failure.
- `NETWORK`: digest-checked provisioning could not download its pinned input.
  Preserve the error and request the specific authorization if needed.
- `HOST`: disk exhaustion, process timeout or unavailable compiler admission.
  Stop on full storage; leave host recovery to the operator. A healthy queued
  compiler is not hung and must not be bypassed.
- `HARNESS`: zero selected tests, absent fresh artefacts, unexpected output or
  invalid control attribution. Repair the observation boundary, then repeat the
  clean baseline and affected controls.

Keep stdout and stderr separate for compiler checks. Log raw unexpected bytes
safely; do not coerce invalid UTF-8 or trim it into acceptance. Timeouts and
output overflow are failures even if a partial artefact exists.

## Tolerances (exception triggers)

These are proposed implementation limits for owner approval, not permission to
start. Measure cumulatively against the planning base, or an explicitly agreed
replacement base after reconciliation. Stage only intended files before
measurement so new files are included. Exclude **every ExecPlan file** from
line and file counts. No other generated-file exclusion is proposed.

Use independent limits of **6,000 net code lines**, **200 net configuration
lines**, **1,000 net documentation lines**, and **40 non-ExecPlan files**. Code
includes proof source, tests, fixtures and executable automation. The working
estimate is 4,600 code lines plus 1,400 contingency, 100 configuration plus 100
contingency, and 650 documentation plus 350 contingency. Roughly 30 files plus
10 contingency covers small modules and registration seams. These reserves
address the historical integration/proof underestimates above; unused capacity
in one category cannot offset another category's breach.

For consistent whole-file accounting, `Makefile` and CI workflow changes count
as code, including their declarative portions, because they own executable
recipes. All files under `src/`, `tests/`, `scripts/`, `validation/`, `verus/`
and `examples/`, plus Lean source, count as code. Prose under `docs/` and other
Markdown count as documentation. Remaining declarative manifests, pins and
lockfiles count as configuration. Count additions minus deletions, including
comments, not an inferred language-specific source-line measure.

The following command performs that classification after intended new files
have been staged; it does not edit the repository:

```bash
python3 -I - <<'PY'
import subprocess

base = '561ca1d7a030619fef64f75f5498e2230ae8b822'
rows = subprocess.check_output(
    ['git', 'diff', '--numstat', '--no-renames', base, '--'], text=True,
).splitlines()
totals = dict(code=0, configuration=0, documentation=0)
files = 0
for row in rows:
    added, deleted, path = row.split('\t', 2)
    if path.startswith('docs/execplans/'):
        continue
    if added == '-' or deleted == '-':
        raise SystemExit(f'Binary change requires explicit review: {path}')
    files += 1
    if path == 'Makefile' or path.startswith((
        '.github/workflows/', 'src/', 'tests/', 'scripts/', 'validation/',
        'verus/', 'examples/',
    )) or path.endswith('.lean'):
        category = 'code'
    elif path.startswith('docs/') or path.endswith('.md'):
        category = 'documentation'
    else:
        category = 'configuration'
    totals[category] += int(added) - int(deleted)
print({'files': files, **totals})
PY
```

Stop before crossing a limit, changing a public/trust boundary, adding a
runtime dependency, changing a contract/pin, or adopting a weaker proof
premise. Record the options and affected trace identifiers in `Decision log`,
set status to `BLOCKED`, and await explicit direction. Do not raise limits
autonomously. There is no elapsed-time limit; repeated failed proof approaches
are grounds to reassess the model, not to introduce trusted shortcuts.

## Risks

- **High impact, medium likelihood — two green proofs encode the same wrong
  table.** Mitigate with the normative meanings, declarative relations,
  independently expected fixtures, non-vacuity witnesses and co-bug controls.
  No cross-language refinement is claimed.
- **High impact, medium likelihood — build success checks no new theorem.**
  Require fresh isolated builds, exact theorem uses, guarded dependency output,
  expected artefacts and a non-zero, named test inventory.
- **Medium impact, medium likelihood — CodeGraph cannot supply Lean context.**
  Stop for a narrowly scoped exploration exception if required; do not guess
  module contents from filenames or stale documentation.
- **Medium impact, medium likelihood — proof engineering expands the task.**
  Keep solver-specific helper design deferred, measure the whole diff, and
  escalate before budget or trust-boundary changes.
- **Medium impact, medium likelihood — semantic integration becomes premature
  production job infrastructure.** Use fixed fixtures and no data emitter,
  report parser, arbitrary input or public command.
- **Medium impact, low likelihood — stale or concurrent artefacts contaminate
  evidence.** Use owned scratch directories under `target/`, no shared mutable
  Lake output for acceptance, serial gates and explicit cleanup.
- **High impact, low likelihood — environmental failure is called a proof
  result.** Keep the failure classes above and never count timeout, missing
  tools or unrelated compile errors as control success.

## Owner decisions and approval boundary

The owner alone approves implementation, budget changes, architectural
deviations and new ADR acceptance. The owner approved this ExecPlan for
implementation on 2026-12-16, including the separate specification-only Verus
companion and the stated tolerances; EP-M1 began after that approval. Approval
of this plan was not acceptance of unrelated proposed ADR 0009.

During planning, no mandatory host-only action blocked the plan. If
implementation had needed to inspect Lean or configuration through CodeGraph,
the exact additional owner action would have been to authorize direct reading of
`lean/` and the named pin files for that purpose. If provisioning had been
denied, the denied command would have been reported verbatim and requested
specifically. If compiler admission or storage had been unhealthy, the observed
status/log would have been provided and recovery left to the host operator.

Other open product questions—real customer policy selection, attribute
provenance, release budgets, licensing and distribution—remain with their
existing owners and roadmap tasks. They do not justify widening 2.2.1.

## Idempotence and recovery

The plan-only change is one reversible document commit. Publish it as a draft
PR, not as implementation. Set tracking to
`origin/2-2-1-policy-semantics-and-exact-request-abstraction` once that ref
exists. Do not rename an unrelated branch, force-push, or reset shared history.

During implementation, commit only coherent, gated milestones. After a failed
run, retain logs and remove only the scratch directory created by that run,
after checking its path and ownership. Never remove another worktree's build
output, share the stash stack, or kill unrelated processes. Retry from a fresh
owned directory against the same pins. Keep the ordinary Cargo cache shared.

If rollback is needed after publication, prepare a normal revert commit for the
specific milestone after owner confirmation; do not rewrite shared commits. No
deployed data migration exists. Retain the last validated plateau, and keep
uncompleted obligations visibly unchecked.

## Progress

- [x] (2026-12-08 23:32Z) Confirmed task, clean branch and base; renamed only
  the session branch and set the requested Lody session title.
- [x] (2026-12-08 23:49Z) Completed three Wyvern reconnaissance assignments
  using CodeGraph; reconciled roadmap, proof boundaries and gate conventions.
- [x] (2026-12-09 00:07Z) Incorporated all six community-of-experts lenses;
  removed the generated emitter and strengthened non-vacuity and acceptance.
- [x] (2026-12-09 00:07Z) Formulated this draft; no implementation begun.
- [x] (2026-12-09 00:29Z) Recorded the initial documentation-gate failures:
  Markdown wrapping and 36 duplicate-blank-line diagnostics; no code-gate
  failure or implementation change.
- [x] (2026-12-09 00:37Z) Applied formatting and link-wrap fixes; both planning
  documentation gates pass. Publication is recorded by the accompanying draft
  PR; it does not change this plan's approval status.
- [x] (2026-12-16) Owner approved implementation; status set to APPROVED.
- [x] EP-M1: checked Lean semantics and real development integration.
  - [x] (2026-12-16) Reconciled the pinned Lean 4.35.0 identity and the Lake
    roots with the existing smoke check; `make tools` provisioned OPA and Lean
    under `.polean/tools/`. The `tools` target needs Python 3.14 with
    `compression.zstd`; `make tools PYTHON=python3.14` provisions correctly.
  - [x] (2026-12-16) Wrote the three `Polean/TenantWrite/` modules and the
    `Polean` import root; the library builds with the pinned Lake and the exact
    `abstraction_preserves` type elaborates.
  - [x] (2026-12-16) Wrote `examples/semantics/lean/{SemanticsFixtures,
    SemanticsChecks}.lean`; the fixed checks compile and their `#guard_msgs`
    axiom guards pass silently on the pinned toolchain.
  - [x] (2026-12-16) Wired the Rust observation boundary, the BDD scenarios and
    `make lean-semantics`; after two harness repairs the lane reports 8 passed,
    0 failed, and the 15 observation tests pass under `make test`.
  - [x] (2026-12-17) `make toolchain-smoke PYTHON=python3.14` passed 30 tests,
    0 failed (293 filtered out), including the pinned Lean smoke build that
    supplies the ADR 0003 Lake evidence for EP-M1 and the eight
    `smoke::semantics::` tests. Log:
    `/tmp/toolchain-smoke-polean-2-2-1-r16.out`.
- [x] EP-M2: separately scoped Verus proof and controls.
  - [x] (2026-12-16) Wrote
        `verus/policy_semantics{,_spec,_lemmas,_witnesses}.rs`;
    the pinned Verus verifies 25 obligations with 0 errors and no warnings.
  - [x] (2026-12-16) Confirmed the semantic controls
    (`head-atom-dropped`, `unlocked-becomes-locked`,
    `unlocked-request-arm-locked`, `unlocked-cobug-both-evaluators`,
    `empty-policy-allows`) each fail at a named obligation, and registered them
    in `scripts/check_verus_controls.py` with a new `policy-semantics` proof
    tree. The co-bug control applies both `unlocked` arms as one two-edit
    mutation, so the abstraction equality cannot hide the defect.
  - [x] (2026-12-16) Ran the full registered `make verus` (all five trees,
    zero errors, 30/30 controls rejected) and `make test-scripts`
    (206 passed) after extending the Makefile target tests for the fifth
    proof entry point.
  - [x] (2026-12-17) Re-ran `make verus PYTHON=python3.14` after the
    diagnostic-splitting and attribution changes: all five entry points
    verified with zero errors (admission 89, settlement 64, capture 29,
    policy-canonical 106, policy-semantics 26), all 32 controls were rejected
    at their declared obligations, and all five `--no-cheating` reruns verified
    with zero errors. The `make toolchain-smoke` run recorded under EP-M1 ran
    after the scripts changed: 30 passed, 0 failed. Log:
    `/tmp/verus-polean-2-2-1-r16.out`.
  - [x] (2026-12-17) All five commit gates green at `42d7cf1`: Whitaker's
    bumpy-road and conditional-branches lints on the rewritten poll loop were
    fixed by moving the per-iteration observations into a `Progress` value.
    Evidence: `make check-fmt` and `make markdownlint` (42 unchanged, 0 issues);
    `make typecheck`; `make lint` exit 0; `make test` exit 0 (warmup 1/1, nextest
    515/515 with 52 skipped, doctests 7/7). Logs:
    `/tmp/{check-fmt,markdownlint,typecheck,lint,test}-polean-2-2-1-r1{3,4}.out`.
  - [x] (2026-12-17) Addressed the second CodeRabbit reconciliation's three
    findings: the bounded runner now waits for both child exit _and_ reader
    completion before stopping the group, with a regression test for a child
    that closes its own standard output and error descriptors with `exec` and
    keeps working while the runner holds the deadline; every Verus control
    declares the `obligation` that must fail and is credited only to a located
    diagnostic whose enclosing function is that obligation; and every theorem
    in `SemanticsChecks.lean` now has an axiom guard, including the witness
    roots (`baseline_allows_admin_locked`, `contradictory_denies` and the
    rest), observed silently within `[propext, Quot.sound]`.
  - [x] (2026-12-17) Strengthened the early-kill regression test after the third
    reconciliation: redirecting a single command's streams left the parent
    shell's inherited pipes open, so the readers never reached end of file while
    the child lived. The shell now closes its own descriptors with `exec`
    before sleeping. Verified by mutation — removing the runner's exit-wait
    makes the test fail, and the present runner makes it pass.
  - [x] (2026-12-17) Re-ran `make lean-semantics PYTHON=python3.14` and the
    bounded-runner and report tests after the descriptor-closing test repair:
    8 passed, 0 failed (`smoke::semantics::`) and 16 passed, 0 failed
    (`semantics::bounded` and `semantics::report`). Logs:
    `/tmp/lean-semantics-polean-2-2-1-r16.out` and
    `/tmp/semantics-bounded-report-polean-2-2-1-r16.out`.
  - [x] (2026-12-17) Addressed the formal review reconciliation's three
    remaining findings in `e6efa06` and the follow-up repairs: the seven revised
    helper docstrings now use NumPy parameter headers (`control : Control`), so
    each names the intended parameter; numpydoc parses all 29 module docstrings
    with no warnings and resolves those parameter names; the
    neighbouring-function rejection case points at an interior line of another
    function in the same staged file as the obligation; and this purpose
    passage now records the implementation as present rather than planned.
  - [x] (2026-12-17) Addressed the completeness re-assessment's remaining
    harness and evidence findings: the runner's deadline now holds until both
    readers finish and the group is stopped on overflow, with `/bin/sh`
    regression tests for a pipe-holding descendant, a post-cap process and a
    slow child; the fixtures compilation obeys the same silent-output and
    artefact contract as the checks, tabled in the inline tests in
    `report.rs`; a zero-test selection fails `make lean-semantics`, tested in
    `test_lean_semantics_target.py`; the Verus controls run with
    `--multiple-errors 20` and require every expectation inside a single
    diagnostic, and a two-edit co-bug control was added; the additional exact
    type uses and axiom guards are in `SemanticsChecks.lean`.
  - [x] (2026-12-17) All five local commit gates green at `05a483c`: r15
    re-ran `check-fmt`, `markdownlint`, `typecheck`, `lint` and `test` once in
    sequence, all exit 0 (warmup 1/1, nextest 515/515 with 52 skipped,
    doctests 7/7). Logs:
    `/tmp/{check-fmt,markdownlint,typecheck,lint,test}-polean-2-2-1-r15.out`.
  - [x] (2026-12-17) All five local commit gates green at `35ba25a`: r10 found
    six denied clippy lints in the new test modules and the
    `target/CACHEDIR.TAG` trap in `make test`; both are fixed (a shadowed
    binding, `Err`-returning process tests, a named root constant, a
    grouped-arity matrix, and Cargo's standard marker restored) and r11
    re-ran `lint` (exit 0) and `test` (warmup 1/1, nextest 514/514, 52
    skipped, doctests 7/7) green. Logs:
    `/tmp/{lint,test}-polean-2-2-1-r11.out`.
- [x] EP-M3: complete evidence, documentation reconciliation and roadmap update.
  - [x] (2026-12-17) All five local commit gates green on the settled candidate
    `7e6e7e2`, run once in sequence by the scrutineer: `check-fmt`,
    `markdownlint`, `typecheck` (`Finished dev profile`), and `lint` (interrogate,
    Whitaker, yamllint, actionlint, rustdoc and clippy all pass), and `test`
    (warmup `1 passed`; default nextest `501 tests run: 501 passed`, 52 skipped;
    all doctests ran). Logs: `/tmp/{check-fmt,markdownlint,typecheck,lint,test}-polean-2-2-1-r4.out`.
    The r4 `make test` warmup took 1027 s and the full suite 351 s, both queued
    on the heavily contended compile admission; neither was a failure.
  - [x] (2026-12-17) Updated the technical design (§5 normative table and
    implementation note), repository layout, developer and user guides,
    `docs/contents.md`, the Lean README, and ADR 0010.
  - [x] (2026-12-17) Addressed the r16 completeness and proof assessments and
    the Unit Architecture pre-merge finding. `SemanticsChecks.lean` now uses
    every library theorem at its exact expected type (27 examples: 7 existing
    plus 20 added) and guards every library and witness theorem's axioms (78
    `#print axioms` guards, 12 new). Lean controls are credited only when one
    error record both locates `Control::source` and contains every expected
    substring; synthetic rejection tests live in `controls_tests.rs`. The
    Verus diagnostics parser and source-location resolution now live in
    `scripts/verus_diagnostics.py`; an unreadable staged source raises
    `ControlError` naming the read failure. `report.rs` separates
    classification (`Classification` with rejection and artefact state) from
    diagnostic text, and `Rejection::Overflowed` names stream-cap overflow.
    The observation properties run under a fixed ChaCha seed, 256 cases and a
    direct regression path, log the effective configuration, and are covered
    by a configuration-text test. The README no longer claims the Lean
    development is absent. Both `pull_request` and `push` path filters in
    `.github/workflows/proofs.yml` now name `scripts/verus_diagnostics.py`,
    and `test_verus_proof_registration.py` requires the control script and
    its diagnostics module to be covered, so changes to either trigger the
    proofs workflow.
  - [x] (2026-12-18) Verified the r17 repair tree: `make lean-semantics
    PYTHON=python3.14` selected 8 tests and reported 8 passed, 0 failed
    (`/tmp/lean-semantics-polean-2-2-1-r17.out`); a direct probe with the
    pinned Lake and Lean built `Polean` and compiled `SemanticsChecks.lean`
    with empty streams and exit 0 (`/tmp/probe-checks-r17.out`); `cargo test
    --locked --all-features --test toolchain -- semantics::` reported 41
    passed, 0 failed, 8 ignored (`/tmp/semantics-tests-polean-2-2-1-r17.out`);
    the observation tests with `--nocapture` reported 16 passed and logged
    the fixed ChaCha configuration three times
    (`/tmp/semantics-observation-polean-2-2-1-r17.out`); `make verus-controls
    PYTHON=python3.14` rejected all 32 controls at their declared obligations
    (`/tmp/verus-controls-polean-2-2-1-r17.out`); `uv run --python 3.14
    --with pytest==9.1.1 python -m pytest scripts/tests` passed 233 tests
    (`/tmp/test-scripts-polean-2-2-1-r17c.out`); and numpydoc parsed 29
    callables in the control modules with zero warnings
    (`/tmp/numpydoc-polean-2-2-1-r17.out`).
  - [x] (2026-12-18) The final r17 tree passed the full local gate chain in
    order: `make check-fmt`, `make markdownlint`, `make design-check`,
    `make typecheck`, `make lint` (interrogate 428/428, Whitaker, yamllint,
    actionlint, `cargo doc`, Clippy), `make test` (warmup 1 passed; timed run
    524 passed, 52 skipped; doctests passed), `make toolchain-smoke
    PYTHON=python3.14` (30 passed, 0 failed), and `make verus PYTHON=python3.14`
    (the proofs, all 32 negative controls rejected, and five `--no-cheating`
    runs with 0 errors). Logs:
    `/tmp/{check-fmt,markdownlint}-polean-2-2-1-r17g.out` (the final
    documentation edit re-ran both), `/tmp/design-check-polean-2-2-1-r17e.out`,
    `/tmp/{typecheck,lint,test,toolchain-smoke,verus}-polean-2-2-1-r17f.out`.
    The first r17e lint run failed Clippy on `ChaCha` in a doc comment; the
    tree also encodes the seed with `write!` rather than
    `push_str(&format!(...))`, uses `or_else` in `report.rs`, makes the
    `control` test helper `const fn`, and removes a shadowed binding in
    `location_path`.
  - [x] (2026-12-18) Recorded the owner's direction on the file-count tolerance
    overrun (D11): the 49 non-ExecPlan files against the planning base (47
    against the PR base) are accepted as a recorded overrun without raising the
    approved 40-file limit; code, configuration and documentation line counts
    are within their limits. Plan status returned to `COMPLETE`.
  - [x] (2026-12-18) Repaired the live Unit Architecture pre-merge failure
    (D12): split the Verus control catalogue, scanner, runner and thin command
    boundary; replaced the smoke semantics `OnceLock` with an explicit `rstest`
    clean-report fixture; added the injectable monotonic clock and stepping
    clock test to the bounded runner; moved three test-only files inline to
    keep the accepted 49/47-file count; refreshed the size measurement.
  - [x] (2026-12-18) All local gates are green on the D12 repair candidate:
    `make check-fmt`, `make markdownlint` (0 issues), `make design-check`,
    `make design-properties`, `make design-boundary`, `make typecheck`,
    `make lint` (interrogate 433/433, Whitaker, yamllint, actionlint, rustdoc
    and clippy clean), `make test` (warmup 1 passed; timed run 525 passed,
    52 skipped; doctests passed), `make test-scripts` (235 passed), `make
    lean-semantics` (8 passed), `make verus` (89/64/29/106/26 verified, 0
    errors, all 32 controls rejected, five `--no-cheating` runs) and `make
    toolchain-smoke` (30 passed). The first r20 pass found two clippy errors;
    the deadline and clock now live in `Progress` so the poll step takes three
    arguments, and `baseline_and_weakened` is infallible. Restoring
    `target/CACHEDIR.TAG` cleared the recorded Whitaker-first admission trap.
    Logs: `/tmp/*-polean-2-2-1-r20*.out` and `/tmp/*-polean-2-2-1-r20b.out`.
  - [x] (2026-12-18) Repaired the formal review findings (D13): the CLI
    location test asserts the requested path and line for declaration, ensures
    and body locations; the comment-blanking assertions carry failure messages;
    each Verus control is applied to the restored staged baseline rather than
    the live checkout; the forbidden-construct scan runs on the staged tree
    before its baseline; the negated `verus_keep_ghost` pattern requires a token
    boundary; and `enclosing_function` blanks comments and literal contents.
    Two findings are not applied with reasons recorded in D13 (fixture
    extraction beyond the accepted file count, and an unauthorized new
    dependency). All local gates are green on the D13 repair candidate:
    `make check-fmt`, `make markdownlint` (0 issues), `make design-check`,
    `make design-properties`, `make design-boundary`, `make typecheck`,
    `make lint` (interrogate 433/433, Whitaker, yamllint, actionlint, rustdoc
    and clippy clean), `make test` (warmup 1 passed; timed run 525 passed,
    52 skipped; doctests passed), `make test-scripts` (241 passed), `make
    lean-semantics` (8 passed), `make verus` (89/64/29/106/26 verified, 0
    errors, all 32 controls rejected, five `--no-cheating` runs) and `make
    toolchain-smoke` (30 passed). The first r21b lint attempt was stopped by
    the tooling's time limit while compiling, not by the gate; the single
    re-run completed cleanly and is the authoritative log. Logs:
    `/tmp/*-polean-2-2-1-r21b*.out` (`lint` in `-r21b-2.out`).
  - [x] (2026-12-18) Repaired the completeness assessment's scratch-directory
    finding (D14): the Verus control runner now creates each tree's disposable
    scratch directory directly under `target/` and removes it when the tree
    finishes. The CLI location test asserts the emitted working directory's
    parent is `target/`; the new `test_check_creates_scratch_under_target`
    asserts the staging root is under `target/` and removed. The developer
    guide and plan record the location; D13's `unauthorised` is corrected to
    the Oxford `unauthorized` per formal review `6419487580`. All local gates
    are green on the D14 repair candidate: `make check-fmt`, `make
    markdownlint` (0 issues), `make design-check`, `make design-properties`,
    `make design-boundary`, `make typecheck`, `make lint` (interrogate
    433/433, Whitaker, yamllint, actionlint, rustdoc and clippy clean),
    `make test` (warmup 1 passed; timed run 525 passed, 52 skipped; doctests
    passed), `make test-scripts` (242 passed), `make lean-semantics` (8
    passed), `make verus` (89/64/29/106/26 verified, 0 errors, all 32
    controls rejected, five `--no-cheating` runs) and `make
    toolchain-smoke` (30 passed). The r22 `make test` warmup found the
    restored `target/CACHEDIR.TAG` requirement again; after restoring the
    marker, r22b's warmup timed out at its 2400-second bound on a cold nested
    build under compile-admission load, and r22c passed warm in 453.7 s.
    Logs: `/tmp/*-polean-2-2-1-r22*.out` and `/tmp/test-polean-2-2-1-r22c.out`.
  - [x] (2026-12-19) Repaired formal review `6420979332`'s two inline findings
    on `docs/developers-guide.md` (D15): `verus_diagnostics.DECLARATION` now
    recognizes visibility, `const`, `async`, `unsafe`, `extern`, `broadcast`,
    `open`/`closed` and `proof`/`spec`/`exec` forms, and any remaining
    `fn <name>` line raises `ControlError` instead of attributing the error to
    a preceding function. The module-ownership detail moved from the developer
    guide to `docs/repository-layout.md`. The full local gate chain passed on
    the D15 candidate: `make check-fmt`, `make markdownlint` (0 issues),
    `make design-check`, `make design-properties`, `make design-boundary`,
    `make typecheck`, `make lint` (interrogate and Whitaker, 1206 s),
    `make test-scripts` (244 passed), `make test` (warmup 1 passed in 909.4 s;
    timed run 525 passed, 52 skipped; doctests passed), `make lean-semantics`
    (8 passed), `make verus` (89/64/29/106/26 verified, 0 errors, all controls
    rejected) and `make toolchain-smoke` (30 passed). The r23 `make test`
    warmup found the restored `target/CACHEDIR.TAG` requirement again; after
    restoring the marker, r23b passed. Logs:
    `/tmp/*-polean-2-2-1-r23*.out` and `/tmp/*-polean-2-2-1-r23b*.out`.
  - [x] (2026-12-19) Repaired assessment `ep-completeness-r24-c7fe663`'s
    split-declaration attribution defect (D16): `TOKEN` recognizes a
    declaration whose name follows `fn` on a later line, and any remaining
    `fn` token (excluding `fn(...)` pointer types) raises `ControlError`.
    `test_require_rejection_rejects_a_split_declaration` checks that a
    diagnostic inside a split declaration is not credited to the preceding
    function. Developer guide updated. The full local gate chain passed on the
    D16 candidate: `make check-fmt` (42 files unchanged), `make markdownlint`
    (43 files, 0 issues), `make design-check`, `make design-properties`,
    `make design-boundary`, `make typecheck` (845 s), `make lint` (1358 s),
    `make test` (r25b warmup 1 passed in 544.9 s; timed run 525 passed, 52
    skipped; doctests 6 + 1), `make test-scripts` (245 passed), `make
    lean-semantics` (8 passed), `make verus` (89/64/29/106/26 verified, 0
    errors, 32 controls rejected) and `make toolchain-smoke` (30 passed).
    Logs: `/tmp/*-polean-2-2-1-r25*.out` and `/tmp/*-polean-2-2-1-r25b*.out`.
  - [x] (2026-12-19) Repaired formal review `6421866400` on `79b6388` (D17):
    corrected the Oxford -ize spelling in the developer guide and ExecPlan
    entries, added parameterized scanner tests covering the
    `assume_specification`, `assume_new`, `exec_allows_no_decreases_clause` and
    `axiom fn` patterns with quiet negative identifiers, and added a CLI test
    staging a forbidden construct so `main()` returns 1 with
    `forbidden construct:` on stderr. Compacted the registration tests with a
    `scan_text` helper to keep net code at 5,975 lines. The full local gate
    chain passed on the D17 candidate: `make check-fmt` (42 files unchanged),
    `make markdownlint` (43 files, 0 issues), `make design-check`,
    `make design-properties`, `make design-boundary`, `make typecheck`
    (645 s), `make lint` (1106 s), `make test` (warmup 1 passed in 263.9 s;
    timed run 525 passed, 52 skipped; doctests passed), `make test-scripts`
    (250 passed), `make lean-semantics` (8 passed), `make verus`
    (89/64/29/106/26 verified, 0 errors, 32 controls rejected) and
    `make toolchain-smoke` (30 passed). Logs:
    `/tmp/*-polean-2-2-1-r27*.out`.

## Surprises & discoveries

- CodeGraph has useful Rust and documentation coverage but not Lean source
  bodies or raw pin contents. Known filenames and documentation are not proof
  that their current implementations were inspected.
- The requested `docs/references.md` is absent, already recorded by the 2.1.1
  plan. Existing reference sections are the appropriate signposts.
- Local `main` was stale while the worktree base matched remote `main`. The
  planning base is the verified remote revision, not the older local branch.
- The typed request decoder is not a prerequisite for 2.2.1. It is required
  for the next task's serialized witnesses, so it remains a visible dependency
  rather than hidden scope here.
- Historical notes about unratified execution-boundary decisions were stale.
  The roadmap and current decision records take precedence.
- `make tools` requires Python 3.14 with `compression.zstd`; the host `python3`
  is 3.12, so provisioning needs `make tools PYTHON=python3.14`. The Makefile's
  `PYTHON ?=` default does not find 3.14 on this host.
- Lean requires module doc comments to follow the leading `import` lines; a
  `/-!` block before an `import` is a syntax error. The doc comments here sit
  after the imports for that reason.
- Lean's `\u` string escape takes exactly four hex digits. An astral scalar
  needs `String.singleton (Char.ofNat …)`; the fixtures use that spelling.
- `Bool.eq_false_of_not_eq_true` does not exist in Lean 4.35.
  `Bool.eq_false_iff` is the core lemma; `List.all_eq_true`/`List.any_eq_true`
  are the fold lemmas.
- Verus does not reduce a concrete existential over a record literal in a proof
  postcondition; a witness needs an explicit fold lemma call plus an index
  assertion, and a negated declarative relation needs a `choose` witness (see
  `lemma_contradictory_denies`).
- The first `make lean-semantics` run failed four of eight tests, each for a
  harness reason rather than a proof one. Lean rejects an input file outside the
  `--root` it compiles against, so a mutated `SemanticsChecks.lean` written to
  a scratch directory was rejected before any check ran; the fix stages the
  whole `examples/semantics/lean` tree and mutates the staged copy.
  `clean_root_check` asserted the `.olean` before the build ran; the fix
  asserts it after. The weakened-root mutation also broke its caller, so the
  library failed to build instead of the exact type use; the fix threads the
  premise through both theorems so the library builds and only the
  unconditional use is rejected.
- Adding a fifth Verus entry point broke two `test_verus_make_targets` cases
  that asserted fixed per-entry-point invocation counts. The controls script is
  inventory-driven but the Makefile-target tests hard-code the list, so both
  had to be extended together.
- Whitaker enforces a 400-line module cap, a bumpy-road complexity threshold,
  and an inner-doc-comment rule on modules. The first harness draft tripped all
  three (`package.rs` at 440 lines, `stage`'s two nested matches, and an
  undocumented `fixture` module); the fixes were a `staging.rs` split, an
  extracted `stage_checks`, and a `//!` block. The admission compile-fail guard
  also panics when `target/CACHEDIR.TAG` is absent, which a Whitaker-first run
  on a fresh target directory causes; restoring Cargo's standard marker, or
  running `typecheck` before `lint`, fixes it. Both are recorded in the PR #76
  ledger memory.
- Verus stops at the first failing obligation by default, so a control could be
  credited to whichever error it happened to hit. Running with
  `--multiple-errors 20` makes every failing item appear, and requiring all of
  a control's expected substrings inside one `error:` block turns the match
  from "present somewhere" into "attributed to one diagnostic, at a named
  location".
- A direct child that exits does not close its pipes: a background grandchild
  inherits them. A bounded runner must keep the deadline poll alive until the
  reader threads reach end of file, and must stop the whole process group on a
  stream cap, or `wait` has no bound. Both are now regression-tested against
  `/bin/sh` writing and forking.
- `make lean-semantics` guards against a zero-work selection by counting the
  filtered `--list` first; a filtered `cargo test` that matches nothing exits
  zero and would otherwise report a silent pass.
- `rstest`'s `#[case]` parameters are refutable in a way `clippy`'s
  `too-many-arguments` counts: a six-field matrix trips the four-argument bound
  even though `#[case]` rows are data, not call sites. Grouping a row into one
  tuple parameter keeps the axis names in the doc comment and the arity at two.
- `bounded_tests.rs` in the _unit_ target is still built by the Whitaker
  `--all-targets` run, and `panic_in_result_fn` forbids `assert!` in a
  `Result`-returning test, so the process tests return `Err` through small
  `require` helpers rather than printing a `String`.

## Decision log

- **D1 — 2026-12-09, planning recommendation:** keep E0 semantics in
  `Polean.TenantWrite`, not a generic engine. This names the frozen scope while
  preserving the separately versioned pure-Rego direction.
- **D2 — 2026-12-09, planning recommendation:** represent a rule by head and
  tail, and keep the mathematical domain unbounded. This avoids proof terms in
  eventual data literals and keeps ingress budgets out of universal claims.
- **D3 — 2026-12-09, planning recommendation:** retain direct request and fact
  evaluation plus declarative relations and non-vacuity witnesses. Agreement
  alone is too weak: two wrong evaluators can agree.
- **D4 — 2026-12-09, planning recommendation:** provide a separate substantive
  Verus specification proof to meet the explicit request. Reject a production
  Rust evaluator or any claim that Verus verifies Lean. If that limitation is
  unacceptable to the owner, revise the plan before implementation.
- **D5 — 2026-12-09, expert-review revision:** reject the proposed test-only
  literal generator and marker protocol. Fixed Lean fixtures are sufficient for
  this integration boundary and do not pre-empt 2.2.4.
- **D6 — 2026-12-09, expert-review revision:** require explicit type uses,
  exact guarded axiom output, fresh artefacts and executed-test counts. Use
  raw-byte tests/property sampling for the small observation boundary, not a
  new parser. Kani and snapshots would add no relevant guarantee here.
- **D7 — 2026-12-09, reconciliation:** Rust's public `Rule::new` already rejects
  empty bodies. No malformed-IR adapter is introduced. Correct the review's
  tentative contrary assumption rather than adding redundant ingress work.
- **D8 — 2026-12-09, approval boundary:** expert review is design advice, not
  owner acceptance. All implementation milestones and ADR acceptance remain
  pending. No historical decision or checked task is reopened by this plan.
- **D9 — 2026-12-16, implementation:** the ADR number is 0010. The Verus
  companion lives in `verus/policy_semantics{,_spec,_lemmas,_witnesses}.rs` and
  is registered as one `policy-semantics` proof tree with three semantic
  controls. The controls mutate `policy_semantics_spec.rs`; a mutated _library_
  build failure is attributed through a `Report`, not returned as a setup error.
- **D10 — 2026-12-16, implementation:** the admitted-proof and
  native-computation controls run in their own disposable package copies with
  the checks edited, so a shortcut is rejected by the axiom guard on a library
  that still builds. The semantic controls mutate the library and must fail to
  build or fail a named lemma.
- **D11 — 2026-12-18, tolerance overrun accepted as recorded:** the approved
  40 non-ExecPlan file limit is exceeded. Against planning base `561ca1d7`,
  excluding ExecPlan files, the delivered tree measures
  `{'files': 49, 'code': 5482, 'configuration': 8, 'documentation': 326}`;
  against the PR base `8b23af8d` it measures
  `{'files': 47, 'code': 5482, 'configuration': 3, 'documentation': 325}`. The
  two additional planning-base files are `Cargo.toml` and
  `.github/dependabot.yml`, changed on `main` between the two bases and not by
  this PR. The count first exceeded 40 at `87dc169` (40 at `728a041`, 46 at
  `87dc169`); code, configuration and documentation lines remain within their
  approved limits. The r17 completeness assessment
  (`ep-completeness-r17-2e6970b`) identified this and asked for owner
  direction. The recorded options were (1) accept the overrun as a recorded
  overrun without raising the limit, as 2.1.1 D26 accepted its per-milestone
  line overrun; (2) approve a revised file limit, a budget change the owner
  alone may make; or (3) direct a reduction below 40 files, which would require
  consolidating modules or tests and re-validating. On 2026-12-18 the owner
  directed option (1): accept the 49/47-file count as a recorded overrun
  without raising the limit. The affected trace identifiers are REQ-MEANING,
  REQ-ABSTRACTION, REQ-COMPANION, REQ-OBSERVATION and REQ-SCOPE. The plan
  status returned to `COMPLETE` with this recorded overrun. Date/Author:
  2026-12-18, implementation agent, recording the owner's direction.
- **D12 — 2026-12-18, Unit Architecture repair within the accepted file
  count:** in response to the live Unit Architecture pre-merge failure at
  `ca9cce8`, `scripts/check_verus_controls.py` is split into
  `scripts/verus_control_catalogue.py` (data only: `ProofTree`, `Edit`,
  `Control`, `TREES` and `CONTROLS`), `scripts/verus_control_scanner.py` (the
  forbidden-construct scan and comment/literal lexer),
  `scripts/verus_control_runner.py` (staging, verifier invocation, rejection
  attribution and orchestration accepting the tree/control catalogue and
  `runner=` injection) and a thin `scripts/check_verus_controls.py` command
  boundary. Both `proofs.yml` path filters and the registration tests cover the
  new modules, and scanner unit tests that invoke no verifier were added. The
  process-global `OnceLock` in `tests/toolchain/smoke/semantics/mod.rs` is
  removed; the BDD scenarios receive the clean report through an explicit
  `rstest` `clean_report` fixture returning `Result<Report, String>`, and
  `baseline_and_weakened` and `lean_checks` take that value. The deadline in
  `tests/toolchain/semantics/bounded.rs` is measured through an injectable
  monotonic `Clock`; `run` supplies the system clock, the real-process tests
  deliberately use that clock for elapsed-time bounds, and a stepping-clock
  unit test covers the deadline deterministically. The poll loop carries the
  deadline and clock in `Progress` so its step keeps a small argument list. To
  keep the non-ExecPlan file count at the owner-accepted 49 against the
  planning base (47 against the PR base), the tests that were in
  `observation_tests.rs`, `report_tests.rs` and `staging_tests.rs` move into
  inline `#[cfg(test)]` modules in `observation.rs`, `report.rs` and
  `staging.rs`. Refreshed size measurement: against `561ca1d7` it is
  `{'files': 49, 'code': 5638, 'configuration': 8, 'documentation': 338}`;
  against `8b23af8d` it is
  `{'files': 47, 'code': 5638, 'configuration': 3, 'documentation': 337}`.
  Code, configuration and documentation lines remain within their limits, and
  the 49/47-file count remains the overrun accepted under D11. Affected trace
  identifiers: REQ-MEANING, REQ-ABSTRACTION, REQ-COMPANION, REQ-OBSERVATION and
  REQ-SCOPE. Date/Author: 2026-12-18, implementation agent.
- **D13 — 2026-12-18, formal review edge-case repairs:** the CodeRabbit formal
  review `6414619122` of `7e2310c` raised eight findings: six inline comments,
  one outside-diff finding and one additional comment. Six are repaired in the
  current repair commit: the CLI location test now asserts the emitted path and
  line for declaration, ensures and body cases and the fake verifier fails
  closed when an interior clause is missing; the comment-blanking assertions
  carry failure messages; the runner applies each control to the restored
  staged baseline (`apply_control(scratch, control)`) rather than the live
  checkout, with a regression test that edits the live source during the
  baseline; the negated `verus_keep_ghost` scan requires a token boundary so a
  longer flag name is not rejected, with positive and negative tests;
  `enclosing_function` blanks comments and literal contents through
  `strip_comments` before resolving declarations, with a regression test
  covering block comments and raw strings; and the forbidden-construct scan now
  runs on the staged copy of each tree before its baseline, with a regression
  test that no verifier runs on a forbidden staged tree. Two findings are not
  applied. Moving the multiline Rust anchors out of
  `verus_control_catalogue.py` into fixture files would add files beyond the
  owner-accepted 49/47 non-ExecPlan file count, while the catalogue is
  deliberately data-only and exactness is already enforced by the anchor tests.
  Routing the Verus launch through a Cuprum catalogue would add a new runtime
  dependency to the empty uv script metadata; the plan states that no new
  dependency is authorized and that a new dependency requires an approved
  deviation, and the current `subprocess.run` passes an argument vector with no
  shell. No verifier configuration or proof source changed. Refreshed size
  measurement: against `561ca1d7` it is
  `{'files': 49, 'code': 5868, 'configuration': 8, 'documentation': 341}`;
  against `8b23af8d` it is
  `{'files': 47, 'code': 5868, 'configuration': 3, 'documentation': 340}`.
  Affected trace identifiers: REQ-COMPANION, REQ-OBSERVATION, REQ-SCOPE.
  Date/Author: 2026-12-18, implementation agent.
- **D14 — 2026-12-18, scratch directory conformance:** the completeness
  assessment `ep-completeness-r21-59739a7` found one remaining in-scope gap:
  the Verus control runner used `tempfile.TemporaryDirectory` without a parent,
  so controls did not run under `target/` as the plan's negative-controls
  section requires. `check_tree` now creates each tree's disposable scratch
  directory directly under `root / "target"` and removes it when the tree
  finishes; a failure to create `target/` is reported as a `ControlError`. The
  CLI location test asserts the emitted working directory's parent is
  `ROOT / "target"` and that the registered tree no longer exists after the run;
  `test_check_creates_scratch_under_target` asserts the scratch root's parent
  is `source / "target"` and that it is removed. The developer guide records the
  `target/` location. Formal review `6419487580`'s single inline finding
  (`unauthorised` to `unauthorized`) is applied in the same repair. The
  `make test` warmup initially failed on the restored `target/CACHEDIR.TAG`
  requirement and then timed out at its 2400-second bound on a cold nested
  build; the warm rerun passed. Refreshed size measurement against planning base
  `561ca1d7`:
  `{'files': 49, 'code': 5934, 'configuration': 8, 'documentation': 343}`;
  against PR base `8b23af8d`:
  `{'files': 47, 'code': 5934, 'configuration': 3, 'documentation': 342}`. Both
  remain within the approved 6,000 / 200 / 1,000 line limits, and the
  49/47-file count remains the overrun accepted under D11. Affected trace
  identifiers: REQ-COMPANION, REQ-SCOPE. Date/Author: 2026-12-18,
  implementation agent.
- **D15 — 2026-12-19, review-repair attribution and layout:** formal review
  `6420979332` on `1a38893` raised two inline findings on
  `docs/developers-guide.md`. The resolver's `DECLARATION` pattern did not
  recognize `broadcast proof fn` and other declaration forms, so an error
  inside such a function could be credited to the preceding function; it now
  accepts visibility, `const`, `async`, `unsafe`, `extern`, `broadcast`,
  `open`/`closed` and `proof`/`spec`/`exec` markers, and a remaining
  `fn <name>` line raises `ControlError` rather than guessing. New tests cover
  broadcast, closed and unsafe declarations and the fail-closed path. The
  module-ownership detail for the Verus control scripts moved from the
  developer guide to `docs/repository-layout.md`; the developer guide keeps the
  control-registration workflow and states the supported declaration forms. The
  first measurement reached 6,012 code lines, over the 6,000 limit; the tests
  were compacted to bring the tree to 5,995 code lines. Refreshed size
  measurement against planning base `561ca1d7`:
  `{'files': 49, 'code': 5995, 'configuration': 8, 'documentation': 346}`;
  against PR base `8b23af8d`:
  `{'files': 47, 'code': 5995, 'configuration': 3, 'documentation': 345}`.
  Affected trace identifiers: REQ-COMPANION, REQ-SCOPE. Date/Author:
  2026-12-19, implementation agent.
- **D16 — 2026-12-19, split-declaration attribution:** the r24 completeness
  assessment `ep-completeness-r24-c7fe663` found that `enclosing_function`
  matched declarations line by line, so a declaration split after `fn` (for
  example `pub proof fn` with the name on the next line) was skipped and a
  diagnostic inside it could be credited to the preceding function. `TOKEN` now
  recognizes the supported declaration markers with the name on a later line,
  and fails closed with `ControlError` on any other `fn` token (excluding
  `fn(...)` pointer types). A `require_rejection` regression test checks the
  split declaration is not attributed to the preceding obligation, and the
  declaration-forms test covers a split name. The developer guide states the
  split form and the fail-closed `fn` rule. Size remains
  `{'files': 49, 'code': 5995, 'configuration': 8, 'documentation': 346}`
  against planning base `561ca1d7` and `47 / 5,995 / 3 / 345` against PR base
  `8b23af8d`. Affected trace identifiers: REQ-COMPANION, REQ-SCOPE.
  Date/Author: 2026-12-19, implementation agent.
- **D17 — 2026-12-19, review spelling and scanner pattern tests:** formal
  review `6421866400` on `79b6388` raised two Oxford -ize spelling findings on
  `docs/developers-guide.md:404` and five ExecPlan entries, and a failed
  pre-merge Testing (Overall) check because four `FORBIDDEN_CONSTRUCTS`
  patterns had no direct tests. The spelling is corrected to
  `recognizes`/`recognize`. `test_verus_proof_registration.py` now parameterizes
  `assume_specification`, `assume_new`, `exec_allows_no_decreases_clause` and
  `axiom fn`, asserting the exact finding label from `scan_tree` and quiet
  negative identifiers; each positive was confirmed to produce no finding when
  its pattern is removed. `test_check_verus_controls_cli.py` stages a forbidden
  `assume(false)` and calls `main()`, asserting exit 1 and
  `forbidden construct:` on stderr. A `scan_text` helper compacts the
  registration tests to keep net code at 5,975 lines, with configuration 8 and
  documentation 346 against planning base `561ca1d7` (47 / 5,975 / 3 / 345
  against PR base `8b23af8d`). Affected trace identifiers: REQ-COMPANION,
  REQ-SCOPE. Date/Author: 2026-12-19, implementation agent.

## Outcomes & retrospective

Planning has produced a bounded, proof-first design with separate Lean and
Verus claims, concrete tests, recovery rules and explicit downstream
exclusions. The expert panel's principal trade-off was integration coverage
versus premature proof-job infrastructure. Fixed fixtures plus a real compiler
boundary retain useful coverage without the proposed emitter/parser.

### Implementation outcome (2026-12-16)

The Lean semantics and the Verus specification companion are both implemented
and checked. `abstraction_preserves` has its exact unconditional type and
depends only on `propext`; the executable/declarative equivalences hold in both
directions; and 32/32 Verus controls, including the five semantic ones, are
rejected at their declared obligations, each attributed to one located
diagnostic whose enclosing function is that obligation. The development harness
reports 8/8 tests and the observation boundary 16/16 under `make test`. Net
code, configuration and documentation lines are within the approved tolerances,
but 49 non-ExecPlan files exceed the approved 40-file limit; the owner accepted
the overrun as a recorded overrun without raising the limit on 2026-12-18 (D11).

The principal execution lesson was that the harness, not the proof, needed the
most care: Lean rejects an input outside its `--root`, so a mutated checks file
must be staged inside the staged examples root; a build artefact must be
asserted after the build; and a weakened root must keep its caller compiling so
the failure lands on the exact type use. These were caught by the first real
lane run and are recorded under `Surprises & discoveries`.

No cross-language correspondence, Rego admission, source translation, runtime
correspondence, attribute authenticity, or public `prove`/`verify` is
delivered. Those remain their own roadmap tasks. ADR 0010 is proposed;
acceptance is the owner's.

## Artefacts and notes

Planning documentation gates passed on 2026-12-09: `make check-fmt` reported 41
files unchanged and `make markdownlint` reported zero issues. Both command and
logging exits were zero. The retained r3 logs are
`/tmp/check-fmt-polean-2-2-1-policy-semantics-and-exact-request-abstraction-r3.out`
and
`/tmp/markdownlint-polean-2-2-1-policy-semantics-and-exact-request-abstraction-r3.out`.
Earlier r1/r2 logs retain the wrapping, blank-line and line-length failures.
The evidence-only edit recording these results receives the same gates before
commit. No implementation gate was run or claimed.

Planning coordination used context pack `pk_4qhqkmzj`; this document contains
the necessary conclusions and does not require that temporary pack to survive.
Three Wyvern assignments covered integration seams, gates/testing and roadmap
reconciliation. Three paired expert reviews covered Pandalump/Wafflecat,
Telefono/Dinolump and Buzzy Bee/Doggylump. The review led to D2–D7, not
approval.

Firecrawl research consulted the official [Lean 4.35 axioms reference][axioms],
[Lean string reference][strings] and [Verus termination reference][decreases].
They support auditing transitive axioms, distinguishing native-computation
trust, using valid Unicode strings and well-founded recursion. Upstream docs do
not prove behaviour of the installed pin; EP-M1/EP-M2 must exercise that pin.
UTF-8 validity must not be confused with Unicode normalization.

[axioms]: https://lean-lang.org/doc/reference/4.35.0/Axioms/
[strings]: https://lean-lang.org/doc/reference/4.35.0/Basic-Types/Strings/
[decreases]: https://verus-lang.github.io/verus/guide/reference-decreases.html

Record evidence here by milestone and revision: red command and diagnostic;
green command and count; exact theorem/axiom roots; clean and mutated control
results; gate exit status and log path; size measurement; and cleanup outcome.
Do not replace failed logs with a summary saying “all checks pass”.

### EP-M1 Lean evidence (2026-12-16)

- Fresh scratch build of the `Polean` target from a copy under
  `target/polean-semantics/` succeeded with the pinned Lake and Lean 4.35.0
  (`Build completed successfully (6 jobs)`).
- The fixed checks (`examples/semantics/lean/SemanticsChecks.lean`) compiled
  against that fresh library with **empty stdout and empty stderr** and exit 0.
- Observed transitive axioms on the pinned toolchain:
  - `abstraction_preserves`: `[propext]`
  - `requestAtom_eq_factAtom_alpha`: none
  - `evalRequest_eq_true_iff`, `evalFacts_eq_true_iff`,
    `evalPolicy_eq_false_iff`, `evalRequest_locked_unlocked_denied`,
    `evalRequest_body_extensional`, `declarative_abstraction_preserves`:
    `[propext, Quot.sound]`
  - `evalRequest_rules_perm`, `evalRule_atoms_perm`,
    `evalRequest_duplicate_atom`, `requestAtom_locked_unlocked_exclusive`,
    `Rule.atoms_length_pos`: `[propext]`
  - Closed `decide` witnesses (`baseline_denies_cross_tenant`,
    `alpha_collision`, `seventeen_atoms_holds`): none
  - No theorem depends on `Classical.choice`; no unexpected axiom appears.
- Manual controls, run in disposable copies, each failed for its intended
  reason before the harness encoded them: dropping the head atom and changing
  `unlocked` produced build errors in `Semantics.lean`; the empty-policy change
  produced `unsolved goals`; the weakened root produced a `Type mismatch` at
  the exact type use; `native_decide` produced the axiom
  `..._native_decide.ax_1_1` and `sorry` produced `sorryAx`, each failing the
  `#guard_msgs` check with
  `Docstring on #guard_msgs does not match generated message`.

### EP-M2 Verus evidence (2026-12-16)

- `verus/policy_semantics.rs` verified with the pinned Verus and Z3:
  `verification results:: 25 verified, 0 errors`, no warnings.
- `make lean-semantics` (second run, after the harness repairs) reported
  `test result: ok. 8 passed; 0 failed; 0 ignored`, exit 0: the clean root
  check, three behavioural scenarios, three parameterized semantic controls and
  the admitted-proof axiom control. Log:
  `/tmp/lean-semantics2-polean-2-2-1-policy-semantics-and-exact-request-abstraction.out`.
- `make verus` (full registered lane) exited zero: all five entry points
  verified with zero errors (`admission` 89, `settlement` 64, `capture` 29,
  `policy-canonical` 106, `policy-semantics` 25), and all 30 controls were
  rejected, including the three new ones:
  - `body:head-atom-dropped: rejected; postcondition not satisfied + policy_semantics_lemmas.rs`
  - `spec:unlocked-becomes-locked: rejected; postcondition not satisfied + policy_semantics_lemmas.rs`
  - `spec:empty-policy-allows: rejected; postcondition not satisfied + policy_semantics_lemmas.rs`

- Re-run (2026-12-17) after the multi-edit and attribution changes, with the
  co-bug control added: `make verus` verified all five trees with zero errors
  (admission 89, settlement 64, capture 29, policy-canonical 106,
  policy-semantics 26) and rejected all 32 controls, each now reported with the
  location of the single diagnostic that carried every expectation:
  - `body:head-atom-dropped`, located at
    `verus/policy_semantics_lemmas.rs:45:13`.
  - `spec:unlocked-becomes-locked` and `spec:unlocked-request-arm-locked`,
    both located at `verus/policy_semantics_lemmas.rs:25:13`.
  - `spec:unlocked-cobug-both-evaluators`, located at
    `verus/policy_semantics_lemmas.rs:32:13` and naming
    `lemma_locked_unlocked_exclusive`.
  - `spec:empty-policy-allows`, located at
    `verus/policy_semantics_lemmas.rs:58:13`.

  All five `--no-cheating` runs also verified with zero errors. Log:
  `/tmp/verus-polean-2-2-1-policy-semantics-and-exact-request-abstraction-r9.out`.
- `make lean-semantics` re-run with the added exact-type uses and axiom guards
  reported `test result: ok. 8 passed; 0 failed`, exit 0. Log:
  `/tmp/lean-semantics-polean-2-2-1-policy-semantics-and-exact-request-abstraction-r9b.out`.
- `make test-scripts` (through `uv run --python 3.14`) passed 221 tests,
  including the new zero-selection guard tests.

### Size measurement (2026-12-18)

Against planning base `561ca1d7`, excluding ExecPlan files, the delivered tree
measures
`{'files': 49, 'code': 5975, 'configuration': 8, 'documentation': 346}`.
Against the PR base `8b23af8d` it measures
`{'files': 47, 'code': 5975, 'configuration': 3, 'documentation': 345}`; the
two additional planning-base files are `Cargo.toml` and
`.github/dependabot.yml`, changed on `main` between the two bases. The code,
configuration and documentation lines are within the approved 6,000 / 200 /
1,000 limits, but 49 files (47 against the PR base) exceed the approved 40-file
limit. The pre-repair `ca9cce8` measurement was
`{'files': 49, 'code': 5482, 'configuration': 8, 'documentation': 326}` against
planning base and
`{'files': 47, 'code': 5482, 'configuration': 3, 'documentation': 325}` against
the PR base; the 2026-12-16 measurement of
`{'files': 33, 'code': 3019, 'configuration': 3, 'documentation': 226}` does
not describe this head. The owner accepted the 49-file (47 against the PR base)
overrun as a recorded overrun without raising the 40-file limit on 2026-12-18
(D11); the Unit Architecture repair in D12, the scratch-directory repair in D14
and the D15-D17 review repairs keep the same file count and remain within the
line limits.

## Interfaces and dependencies

The proposed Lean namespace exports `Atom`, `Subject`, `Resource`, `Request`,
`Rule`, `Rule.atoms`, `Policy`, `Facts`, `requestAtom`, `factAtom`,
`evalRequest`, `evalFacts`, `alpha`, the declarative relations and their named
correctness results. Use named fact fields `sameTenant`, `writeAction`,
`adminRole`, `ownsResource` and `locked`, not positional Boolean tuples.

The required principal interfaces are:

```plaintext
requestAtom : Atom → Request → Bool
factAtom : Atom → Facts → Bool
evalRequest : Policy → Request → Bool
evalFacts : Policy → Facts → Bool
alpha : Request → Facts
abstraction_preserves : ∀ p r, evalRequest p r = evalFacts p (alpha r)
```

`lean/Polean.lean` owns the import surface. Future 2.2.2 and 2.2.4 work must
reuse these semantics rather than copy their evaluators. The Verus companion is
not a reusable runtime library. The observation helper is private to tests;
share it between unit, property and real-tool tests without compatibility
aliases. Do not publish it from `src/`.

Existing dependencies suffice: `rstest = 0.27.0`, `rstest-bdd` and its macros
`= 0.6.0`, `googletest = 0.14.3`, `pretty_assertions = 1.4.1`,
`proptest = 1.12.0`, and the existing capability-filesystem support. These are
the exact-pinned versions observed in the manifest, not requested upgrades. Use
existing Python/pytest registration tests where appropriate; keep Python 3.14
and current scripting conventions. No new dependency is authorized.

## Revision notes

- 2026-12-09: initial complete draft at `561ca1d7`, incorporating CodeGraph-only
  reconnaissance and the six-expert review. The review removed the emitter,
  clarified separate proof ownership and strengthened the acceptance boundary.
  Implementation remains unapproved; the roadmap is unchanged.
- 2026-12-09: repaired the initial Markdown gate failures, named the fixed Lean
  fixture/check files, included the admitted-proof control in the eight-test
  inventory, and made the command example preserve logging failures as well as
  gate failures. These corrections do not widen implementation scope.
- 2026-12-09: recorded the passing documentation gates and retained earlier
  failure evidence. The plan remains DRAFT pending explicit owner approval.
- 2026-12-18: recorded the 49-file (planning base) and 47-file (PR base)
  tolerance overrun in D11, corrected the size measurement and outcome, and set
  the status to `BLOCKED` pending explicit owner direction.
- 2026-12-18: recorded the owner's direction accepting the 49/47-file overrun
  as a recorded overrun without raising the limit (D11); the status returned to
  `COMPLETE`.
- 2026-12-18: repaired the live Unit Architecture pre-merge failure (D12):
  split the Verus control modules, removed the smoke semantics process-global
  `OnceLock` in favour of an explicit per-scenario fixture, added an injectable
  clock and stepping-clock test to the bounded runner, and refreshed the size
  measurement while keeping the accepted 49/47-file count.
- 2026-12-18: recorded the r20 gate evidence for the D12 repair and the
  clippy-driven adjustments (`Progress` holds the deadline and clock;
  `baseline_and_weakened` is infallible).
- 2026-12-18: recorded the D13 formal-review repairs and rebuttals, the r21b
  gate evidence, and the refreshed size measurement (5,868 code / 8
  configuration / 341 documentation lines against the planning base; 47 files
  against the PR base).
- 2026-12-18: recorded D14, which moves the Verus controls' scratch tree under
  `target/` to satisfy the plan's negative-controls requirement, refreshed the
  size measurement (5,934 code lines) and the developer guide.
- 2026-12-19: recorded D15, which makes the Verus diagnostic resolver accept
  broadcast and other standard declaration forms and fail closed on unknown
  forms, moves module ownership to the repository layout guide, and records the
  5,995-code-line measurement.
- 2026-12-19: recorded D16, which makes the diagnostic resolver recognize
  declarations split after `fn` and fail closed on any other `fn` token, with a
  `require_rejection` regression test.
- 2026-12-19: recorded D17, which corrects the Oxford spelling findings of
  formal review `6421866400` and adds the missing scanner-pattern and CLI
  forbidden-construct tests (net code 5,975 lines after compaction).
