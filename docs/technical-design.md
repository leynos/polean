# Polean – technical design

**Status:** living design; the post-E0 direction is proposed in ADR 0009.
Implemented components are identified explicitly; the remaining workflows and
proof obligations are proposed. **Updated:** 2026-12-19. **Audience:** Rust and
Lean implementers, security reviewers, and maintainers. **Scope:** verification
of pure Rego over supplied facts against independent invariants, beginning with
a closed-profile experiment.

**Companions:**

- [Terms of reference](terms-of-reference.md)
- [Vocabulary](context.md)
- [ADR 0001](adrs/adr-0001-bootstrap-polean-from-the-combobulate-scaffold.md)
- [ADR 0002](adrs/adr-0002-first-profile-assurance-boundary.md)
- [ADR 0003](adrs/adr-0003-pin-the-e0-toolchain-tuple.md)
- [ADR 0006](adrs/adr-0006-separate-proof-integrity-from-operational-integrity.md)
- [ADR 0009](adrs/adr-0009-generalize-pure-rego-after-e0.md)
- [Contracts](../contracts/profile.json)
- [Draft-pack validation](../validation/README.md)

## 1. Decision and scope

Polean's product target is arbitrary pure Rego over explicitly supplied facts,
checked against independently authored invariants. The constrained
`polean.tenant-write.v0` grammar is the first experiment. It establishes a
source-to-model workflow and a reusable regression case; it does not define the
eventual language, fact schema, query result, or requirement vocabulary. This
direction develops the longer-term ambition in ToR §1 and N1 while retaining
the bounded experiment in N1–N2.

Implement a small Rust orchestrator around a pinned Lean proof package, with
Regorus as an explicitly trusted frontend and OPA as the independent source-
evaluation reference. Keep the policy as data. Do not transpile its evaluator
from Lean to Rust in the first slice.

The first profile admits six specific comparisons, conjunction within a rule,
and disjunction between rules. Five Boolean facts describe every distinction
these policies can observe. Prove that abstraction correct in Lean, then check
all 32 fact vectors with a proof-producing finite checker. This avoids an SMT
solver, arbitrary theorem synthesis, a general Rego semantics, and an
application platform while preserving a meaningful universal model claim.

The public assurance statement for the frozen tenant-write profile, accepted in
[ADR 0002](adrs/adr-0002-first-profile-assurance-boundary.md),
is:

> The admitted policy model satisfies the six registered tenant-write
> requirements for every valid request. Lean checked the model evidence. The
> source frontend remains trusted; OPA and Regorus agree with the model on the
> recorded conformance cases, not by a refinement theorem. The model theorem
> takes the request's subject, resource, and action attributes as given: it
> does not authenticate them, establish their provenance, or certify how an
> application enforces the decision.

ADR 0002 states separately what the proof trusts, what the frontend assumes,
what differential tests establish, and what lies outside the theorem.

An unqualified statement that Polean has verified production Rego execution is
not an acceptable substitute. This boundary implements ToR goals G1–G6, subject
to acceptance of assumption A2.

Full pure-Rego coverage and user-defined invariants are the direction of
subsequent slices, not E0 prerequisites or claims of present capability.
Temporal system properties, hosted jobs, and a new execution engine remain
outside this design. The measured performance and distribution decisions remain
release gates, not invented current facts.

### 1.1 Product boundary and progression

Pure evaluation depends only on the named policy, selected query, and declared
`input` and `data` environment. Admission excludes ambient network, clock,
randomness, filesystem, and host-extension dependencies. A policy can instead
consume such observations as supplied facts; the theorem then assumes their
values without authenticating them. Pure built-ins need explicit versioned
semantics before admission. Reproducibility within one evaluation does not
establish purity: OPA's `time.now_ns` reads the clock even though calls in one
query share a value.[^1]

“Arbitrary” describes the intended language and specification coverage. It does
not promise that automatic proof search will settle every obligation.
Unimplemented source or invariant constructs yield `unsupported`; admitted
semantics with an unresolved proof obligation or exhausted proof budget yield
`unknown`. Neither permits silently approximating a policy and reporting proof.

After E0, E1 must demonstrate reusable semantics and separately supplied
invariants on a structurally different policy before E2 invests in reviewer
bundles and public-release hardening. The acceptance test in §12 must fail if
each new policy needs another application-specific atom or claim definition in
the verifier. Language support grows by compositional constructs and sound
proof strategies, with the finite tenant-write checker retained where its
proved abstraction applies.

The versioned v0 contracts remain immutable. New semantic and invariant
contracts describe supported language features, rather than naming each
application domain. They receive distinct identities and their own assurance
wording; ADR 0002's six-claim statement remains specific to tenant-write.
[ADR 0009](adrs/adr-0009-generalize-pure-rego-after-e0.md) records this course
correction without amending the accepted E0 decisions.

## 2. Threat model and trust boundaries

Protect the integrity of the claim, the source-to-evidence binding, and the
host running the tools. Assume a submitted policy, evidence directory,
diagnostic string, or cached artefact may be malformed or adversarial. A
contributor may try to obtain a green result by weakening the claim, dropping a
source rule, introducing unsupported syntax, substituting another policy,
supplying an unproved theorem, or exhausting resources.

Polean does not accept user Lean files, tactics, Lake configuration, native
libraries, plug-ins, or compiled proof modules. A job contains bounded data,
not executable project configuration. Treat generated and submitted proof files
differently: the verifier regenerates its own modules from admitted data.

| Boundary                    | First-slice guarantee                                                                                              | Remaining trust or limitation                                                                                                                           |
| --------------------------- | ------------------------------------------------------------------------------------------------------------------ | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| Rego bytes to Polean IR     | Closed profile check, source spans, deterministic mapping, round-trip checks, and independent runtime comparisons. | Regorus parser and Rust mapping remain trusted. No formal source-preservation theorem.                                                                  |
| IR to checked model theorem | Pinned semantics, exact expected proposition, literal policy data, kernel replay, and axiom audit.                 | Lean kernel, approved logical foundations, the §2.1 input model until 4.3.2, trusted proof-package identity, and integrity of the checking environment. |
| Model to OPA/Regorus        | Replay original source against independent requests and compare typed results.                                     | Testing is not a production-runtime refinement proof.                                                                                                   |
| Evidence to reported result | Fresh reconstruction, binding checks, semantic result validation, and non-zero failure outcomes.                   | Rust orchestrator, serialization, hashing, and the Linux kernel, systemd, and bubblewrap that enforce the execution boundary.                           |
| Application to request      | Explicit typed ingress contract.                                                                                   | Attribute authenticity, application enforcement, and later changes of state are outside the theorem.                                                    |

Trust changes with the claim. A correct Lean theorem can survive a faulty
source translator while saying nothing useful about the submitted source. A
faulty reporter can misdescribe even a correct theorem. Both boundaries remain
visible.

### 2.1 Proof integrity and operational integrity

Two questions about a Lean result have different answers and different owners,
and
[ADR 0006](adrs/adr-0006-separate-proof-integrity-from-operational-integrity.md)
separates them.

**Proof integrity** asks whether Lean's kernel checked exactly the requested
proposition, with complete theorem-root coverage and only approved transitive
axioms. **Operational integrity** asks whether the Lean environment that
answered is the one the evidence names, with no shadowed module, forged
privileged name, or altered trusted proof package.

Proof integrity is meaningful under this **generated-module input model**:

1. Every audited module is compiled freshly by the pinned Lean from a fixed
   trusted template and constrained policy data. It contains no `prelude`,
   option, metaprogram, or user-supplied declaration.
2. The trusted proof package is repository-owned, and built by the pinned Lake.
3. Toolchain files come from the digest-checked archive, and are not replayed.
4. Polean controls the search path, and no compiled proof artefact is accepted.

Roadmap 1.2.3 and 2.2.4 establish proof integrity under this model. They do not
detect its violation: outside it, a module can derive `False` with no axiom at
all, as the
[environment integrity findings](lean-environment-integrity-findings.md)
record. Development reports from E0 and E1 therefore name the model. Roadmap
4.3.2 removes the dependence on items 2 and 4 before public `prove` or `verify`
make the ADR 0002 statement, and decides how far to go on item 3. Item 1 stays
a property of the fixed templates, because Polean never accepts Lean as input.

## 3. Validation policy and independent requirements

The baseline is
[examples/tenant-write/policy.rego](../examples/tenant-write/policy.rego):

```rego
package authz
import rego.v1

default allow := false

allow if {
    input.subject.tenant == input.resource.tenant
    input.action == "write"
    input.subject.role == "admin"
}

allow if {
    input.subject.tenant == input.resource.tenant
    input.action == "write"
    input.subject.id == input.resource.owner
    input.resource.locked == false
}
```

The intended decision is `T ∧ W ∧ (A ∨ (O ∧ ¬L))`, where T means same tenant, W
means write action, A means administrator, O means ownership, and L means
locked. This formula defines the required behaviour independently of the source
being checked. Never generate the requirements by inspecting that source.

| Claim ID                | Required property for every valid request r |
| ----------------------- | ------------------------------------------- |
| `tenant-isolation`      | `allow(r) → T(r)`                           |
| `write-only`            | `allow(r) → W(r)`                           |
| `locked-requires-admin` | `allow(r) ∧ L(r) → A(r)`                    |
| `admin-or-owner`        | `allow(r) → A(r) ∨ O(r)`                    |
| `admin-write-available` | `T(r) ∧ W(r) ∧ A(r) → allow(r)`             |
| `owner-write-available` | `T(r) ∧ W(r) ∧ O(r) ∧ ¬L(r) → allow(r)`     |

Together the claims characterize the intended decision exactly. The first four
alone do not: deny-all satisfies them. The last two prevent that vacuity and
ensure that a runtime which denies everything cannot count as a satisfactory
implementation merely because it never grants unauthorized access.

All six claims are mandatory for `prove` and `verify` in the v0 profile. Its
claim manifest selects known IDs; it cannot supply definitions, omit a
requirement, add hidden preconditions, or replace a requirement with `True`.

This fixed manifest is a regression contract for the first profile. E1 adds the
separate invariant representation in §5.1; user-defined requirements must not
become an ever-growing enum of application-specific claim IDs.

## 4. The first semantic profile

The machine-readable summary is [profile.json](../contracts/profile.json).
`polean.tenant-write.v0` means this exact syntax and semantic contract, not
“any simple-looking Rego”. Profile identifiers are immutable.

### 4.1 Admission

Accept exactly one UTF-8 module with package `authz`, the single import
`rego.v1`, exactly one `default allow := false`, and zero to 16 non-default
`allow if { ... }` rules. Each rule contains one to 16 allowed comparisons.
Zero rules represent the valid deny-all mutation. Accept normal whitespace and
ordinary comments; reject metadata annotations rather than silently discard
potentially meaningful annotation content.[^2]

Only these expression forms are admitted:

| Source expression                               | IR atom         |
| ----------------------------------------------- | --------------- |
| `input.subject.tenant == input.resource.tenant` | `same_tenant`   |
| `input.action == "write"`                       | `write_action`  |
| `input.subject.role == "admin"`                 | `admin_role`    |
| `input.subject.id == input.resource.owner`      | `owns_resource` |
| `input.resource.locked == true`                 | `locked`        |
| `input.resource.locked == false`                | `unlocked`      |

Compare the parsed token kind and the exact canonical spelling, not source
substrings and not only the decoded literal value.[^3] The listed operand
orientation and dot-reference paths are part of v0; reverse operands, bracket
references, alternate heads, aliases, or other literal values remain
unsupported even when logically equivalent. This deliberately limits the
frontend proof obligation rather than implying that those forms are invalid
Rego.

Production admission carries forward the narrowings the feasibility spike
(1.2.2) fixed, recorded in the
[admission feasibility record](admission-feasibility-record.md) and
[ADR 0005](adrs/adr-0005-admit-by-ast-mapping-and-canonical-token-recognition.md):

- Raw strings are rejected; only quoted strings are admitted.
- Comment bodies may contain only tab and bytes `0x20`–`0x7E`. A comment whose
  text contains `METADATA`, in any column, is refused rather than ignored.
- Trivia is a space, a tab, a line feed, a carriage return immediately before a
  line feed, or a permitted comment. Every pair of adjacent tokens is separated
  by non-empty trivia.
- Rule bodies must be braced and contain one literal per line, with no `;`
  separators. The `if` keyword is required.
- Canonical order is package, import, default, then rules; a default after a
  rule is rejected.

These rules narrow §4.1 where it was silent; they do not admit a form it
excludes. `polean::frontend::tenant_write::admit` implements admission (roadmap
2.1.2). Profile membership is not proved end to end: the closed decode, walk,
and renderer remain trusted and tested, while the canonical-token kernel and
span derivation are verified and the pinned frontend remains trusted in the
sense ADR 0002 describes.

Reject variables, unification, `not`, `else`, `with`, quantifiers, additional
imports or modules, other rule names, function and built-in calls, `data`
references inside policies, dynamic references, arithmetic, and collections.
Never ignore a declaration because it appears unreachable. Do not use a regular
expression to extract recognized lines from otherwise unexamined Rego.

Rego distinguishes undefined results and evaluation errors. This profile
obtains a total Boolean model by excluding constructs and request shapes that
require those outcomes, not by globally redefining undefined or error as
false.[^4]

### 4.2 Input domain

[request.schema.json](../contracts/request.schema.json) requires exactly the
nested fields `subject.tenant`, `subject.id`, `subject.role`, `resource.tenant`,
`resource.owner`, `resource.locked`, and `action`. Every field is a string
except `locked`, which is Boolean. Reject extra properties, missing fields,
nulls, coercions, duplicate JSON keys, invalid UTF-8, and unpaired Unicode
surrogates. JSON Schema validates the decoded shape; the decoder must
separately enforce the byte-level and duplicate-key rules.

String comparisons use exact Unicode scalar sequences, with no case folding,
normalization, or alias resolution. The mathematical request type permits all
finite valid strings. Actual input decoding enforces a 64 KiB transport cap and
rejects larger documents before evaluation. The model theorem therefore covers
more requests than the concrete ingress accepts; it makes no availability claim
about requests rejected by that ingress limit.

The theorem assumes the application supplied the correct attributes. It neither
authenticates subjects nor infers that an owner identifier is globally unique.
Missing or malformed requests are `invalid_input`, not evidence that the policy
has denied a valid request. Tenant equality must never become a precondition:
that would assume away the cross-tenant attack.

## 5. First-profile semantics and exact finite abstraction

Use a closed `Atom` enumeration, non-empty rule bodies, and an ordered list of
rules. Interpret a body as conjunction and the rule list as disjunction, with
false for no matching rule. Retain rule and atom order in the IR and source
map; v0 performs no optimizer transformations.
[policy.schema.json](../contracts/policy.schema.json) defines the serialized
form.

Define two evaluators in the Lean package:

- `evalRequest : Policy → Request → Bool` reads the actual typed fields.
- `evalFacts : Policy → Facts → Bool` reads five Boolean facts.

`Facts` contains T, W, A, O, and L. `unlocked` evaluates to `!L`; it is not an
independent sixth fact. Let `α : Request → Facts` compute those comparisons.
The essential theorem is:

```text
abstraction_preserves:
  ∀ p r, evalRequest p r = evalFacts p (α r)
```

Prove it by atom cases followed by structural induction over bodies and rules.
A separate theorem connects the executable model to its declarative
conjunction/disjunction semantics. Lean's inductive definitions and
kernel-checked theorem terms provide the machinery; neither theorem exists
merely because the types compile.[^5]

Define `allFacts` as the Cartesian product of five Booleans. Prove that every
`Facts` value occurs. Define `γ : Facts → Request`, choosing two tenant names,
two subject identifiers, `admin` versus `member`, and `write` versus `read`.
Prove `α(γ(f)) = f`. This establishes that every abstract counterexample has a
real request witness; the abstraction does not invent impossible combinations.

For a fixed registered claim i:

```text
check(p, i) = allFacts.all (fun f => claim(i, f, evalFacts p f))

check_sound:
  check(p, i) = true → ∀ r, Claim(i, p, r)

witness_sound:
  check finds f → ¬ Claim(i, p, γ(f))
```

Prove soundness through enumeration coverage and `abstraction_preserves`. Prove
witness soundness through `α(γ(f)) = f`. The six claims depend only on the same
facts, which makes this reduction exact.

**Enumerating 32 hand-picked requests is not the universal proof.** The
universal claim comes from the proved abstraction and coverage lemmas. Their
applicability ends as soon as a new profile can observe something outside these
five facts. Numbers, different string constants, and additional references
require a different semantic contract and a justified proof strategy. They must
not silently widen `polean.tenant-write.v0` or reuse its soundness theorem
outside its premises.

Use ordinary kernel-reduced computation, for example a small `decide` proof of
the finite checker result followed by `check_sound`. Do not use
`native_decide`, unchecked external solver verdicts, or generated axioms. All
theorem interfaces here are design signatures, not compiled source supplied
with this draft.

### 5.1 Compositional semantics and independent invariants after E0

The general semantic intermediate representation (IR) describes language
constructs: values, references, variables and their scopes, expressions, rule
definitions, and queries. Field paths, package names, constants, and
application vocabulary are data. Adding a policy that uses already implemented
constructs must not change Rust or Lean constructors, evaluator cases, or proof
templates. Adding a language construct requires its semantics and soundness
obligations, not merely a parser case.

A verification job supplies five independently identified inputs:

- Policy source and the selected query, including its language version.
- Fixed `input` and `data` facts, if any, with their exact snapshot identities.
- A domain for the remaining quantified facts, including shape constraints.
- Explicit assumptions over that domain, separate from the policy and claim.
- User-authored invariant definitions over the environment and query outcome.

The theorem states which facts it fixes and which it quantifies. “For this data
snapshot and every admissible input” differs from “for every admissible data
snapshot and input”. A schema, numeric bound, or collection-size bound used by
the proof is a visible premise. An ingestion byte cap is an operational limit;
it must not silently narrow a universal theorem. Assumptions must not smuggle
the required conclusion into the domain. Report a satisfying domain witness
where available, an inconsistent domain when established, or unresolved
consistency explicitly; do not present vacuous success as useful coverage.

Invariant definitions use a versioned declarative syntax with compositional
predicates, connectives, and quantification. E1 chooses the smallest syntax
needed for its two examples, with definitions supplied as job data. Claim IDs
name those definitions; they cannot substitute for them. The policy author or
reviewer supplies the requirement independently of the policy translator.
Changing an expressible invariant must not require a new trusted Lean
declaration. Trusted templates interpret the invariant data and state the exact
requested proposition; the prohibition on submitted Lean remains.

The semantic result supports values, including non-Boolean and structured
values, undefined evaluation, and evaluation errors. Rego has these
distinctions already; the v0 total Boolean model cannot serve as the general
result type.[^4][^6] A claim states which outcomes satisfy it. An error or
undefined result must not disappear from an availability obligation. Numeric
operations, variable binding, rule composition, negation, and pure built-ins
each need semantics matched to the selected language/runtime versions. Do not
silently replace runtime numbers with host floating-point or mathematical
integers. Record any supported numeric subdomain and its assumptions.

Proof methods sit below this semantic interface. The existing exact finite
abstraction remains one method. New abstractions, symbolic procedures, or
solver-assisted methods must produce kernel-checked evidence for their
relationship to the generic model; an external solver verdict alone cannot
settle a claim. Counterexamples must satisfy the declared premises and have
checked model evaluations that falsify the supplied invariant. Testing a finite
sample does not prove a quantified obligation over a larger domain.

E1 implements only the constructs its concrete slice requires. Later slices
extend language and invariant coverage without redefining the product around
those first examples. The frontend remains trusted until a separate
source-preservation proof exists, and source-runtime replay remains conformance
evidence. Generalizing the model does not strengthen either assurance claim.

## 6. Architecture and ownership

Figure 1 shows the two independent paths from the same source snapshot.

```text
                    exact Rego source bytes
                       /              \
        Regorus parse + profile       pinned OPA
                adapter               eval source
                   |                     |
             Polean policy IR            | source observations
                   |                     |
          fixed Lean data module         |
                   |                     |
         model proof / checked witness --+-- Regorus source replay
                   |
       evidence binding + assurance report
```

**Figure 1: model proof and runtime observations share source identity, not a
claim of proven runtime equivalence.** OPA consumes the original source, never
only code re-emitted by the same adapter being tested.

Start with one Rust package and one Lean package. Use modules rather than six
separately published crates:

```text
src/{cli,profile,frontend,ir,lean,oracle,evidence,process}.rs
lean/Polean/{Syntax,Semantics,Abstract,Claims,Check}.lean
lean/PoleanAudit.lean
examples/tenant-write/
contracts/
```

Implemented so far: roadmap 2.1.1 delivered `src/profile.rs`, `src/bounded/`,
`src/source/`, and `src/ir/`; roadmap 2.1.2 delivered `src/frontend/`, holding
the profile-neutral span and diagnostic vocabulary, the private Regorus seam,
the closed AST decoder, the verified canonical-token recognizer and span
wrapper, and the frozen `polean.tenant-write.v0` adapter. `source` is a
deliberate departure from the `frontend` name above: ingestion is not the
frontend, which is the Regorus adapter and admission layers in `src/frontend/`,
and naming it `frontend` would blur the boundary between reading bytes and
deciding that they belong to the profile. `bounded` holds the size-capped
reader that `source` uses now and that request decoding will use.

The Rust package owns process supervision, bounded ingestion, Regorus
adaptation, source maps, serialization, OPA invocation, and evidence packaging.
The Lean package owns semantic definitions, claims, abstraction lemmas, finite
checker soundness, and theorem audits. The audit worker has its own root
because it imports Lean's library, which policy modules must not load. A Python
script in this draft validates the design fixtures; Python is not part of the
proposed production checker.

### 6.1 Frontend

Regorus 0.13.0 is pinned at `=0.13.0` with `default-features = false` and the
requested features `["ast", "std"]`; Cargo resolves
`["ast", "msvc_spectre_libs", "rand", "std"]` because `std` names the other
two. It exposes `add_policy` and `get_ast_as_json`, the latter behind `ast`.
Its AST JSON is an adapter input, not Polean's stable proof ABI. The exact
crate, the features, the resolved graph, and the provenance of the whole tuple
are in [ADR 0003](adrs/adr-0003-pin-the-e0-toolchain-tuple.md). Adapter
fixtures are the committed example sources and a reviewed snapshot of the
baseline module's AST JSON.[^7][^8]

The frontend must account for the complete module: package, imports, default,
all rule heads and bodies, expressions, and any semantically relevant source
metadata. Its initial feasibility gate must demonstrate that the API preserves
enough information to enforce the allowlist. Unsupported nodes fail closed with
byte spans. Unknown serialized variants are errors, not ignorable additions.

If AST inspection loses a property needed for admission, use a bounded source
check or a documented upstream API rather than assert completeness. Metadata
rejection, for example, may need a lexical check. If the adapter cannot enforce
complete admission, block the milestone; do not quietly widen the trust claim.

The 1.2.2 spike established that the pinned tuple's API preserves enough
information to enforce the allowlist, and the
[feasibility record](admission-feasibility-record.md) gives the evidence per
construct class. Production admission (roadmap 2.1.2) implements the conjunction
[ADR 0005](adrs/adr-0005-admit-by-ast-mapping-and-canonical-token-recognition.md)
records, in `polean::frontend`:

- **Closed decode.** `parse_module` asks the pinned Regorus frontend for the
  AST JSON and decodes the whole module under fixed tag, key, type, and arity
  tables. Unknown variants and malformed nodes fail closed at the decode stage.
- **Profile walk.** `tenant_write::walk` checks the package, import, default,
  ordering, limits, heads, bodies, literal kinds, modifiers, and operators, and
  names each atom by parsed operand structure: operator kind, operand node
  kinds, reference root and field path, and the decoded literal value.
  `ReasonCode` is the closed vocabulary of 29 codes in six stages; the stage
  alone fixes the `Disposition`.
- **Canonical-token recognition.** The renderer emits the policy's canonical
  tokens and ordered layout groups from a byte-token table separate from the
  walk's operand-shape table. The verified wrapper `recognize_with_spans`
  checks the token and flag lists, runs the proved kernel, and derives spans
  from the returned offsets. An admitted source is therefore, byte for byte,
  the policy's rendered tokens separated by permitted trivia.

Every rejection carries a `ByteSpan` and the `SpanBasis` it rests on: the
character where the verified kernel stopped (`Recognizer`), a span the pinned
frontend reported and the decoder validated (`Frontend`), or the whole source
when there is no locus (`WholeSource`). No diagnostic contains source text. A
failure that should be impossible inside Polean reports the Internal stage's
`internal.inconsistency` code with a `ToolError` disposition rather than a
misleading unsupported code. `InvalidInput` means the pinned frontend refused
to parse the source, not that the source is invalid Rego.

The source map is a `SourceMap` sidecar aligned by position with
`Policy::rules()` and `Rule::atoms()`, absent from the semantic IR and its
canonical bytes. Two proof obligations fixed its design. Regorus spans do not
cover comments, `if`, or braces and remain trusted, so the map is derived from
the proved kernel's token offsets with no run-time cross-check against trusted
spans. The span arithmetic sits behind the verified `recognize_with_spans`
wrapper, so a proof rather than a convention connects the kernel's offsets to
the returned spans and makes the no-metadata and no-hidden-bytes conclusions
consequences of the shipped call.

The decode, walk, renderer, and layout remain trusted and tested, not proved;
the recognizer kernel and span derivation are verified. Neither establishes
what Rego means (claim 3) or any runtime correspondence. See
[ADR 0010](adrs/adr-0010-promote-admission-to-production-with-a-diagnostic-sidecar.md).

The v0 semantic IR contains only the profile ID and arrays of six ASCII atom
names. Keep its adapter and contracts available for regression. E1 introduces
the compositional IR in §5.1 through the same orchestration boundaries; the v0
enum is not its extension point. Keep diagnostic byte spans in a separate
sidecar so they cannot change the formal meaning of a policy.

### 6.2 Lean worker

Rust emits literal enum constructors and list structure into a fixed trusted
module template. Source comments, user names, imports, and code never enter a
Lean executable position. The worker checks all requested roots against the
exact policy literal and fixed claim definitions for v0. For the general path,
it also binds the query, fixed facts, quantified domain, assumptions, and
invariant literals to the proposition interpreted by trusted semantics.

For v0, state each claim as a named predicate applied to the policy literal, so
the theorem's statement is a ground tree of constants and applications. The
predicate's definition may quantify over requests. For the general path, use
the invariant interpreter applied to all bound job inputs instead of a
policy-specific predicate. Encode strings, numbers, and structured values as
data; never interpolate source into executable Lean. Represent non-empty v0
rule bodies structurally, with no proof term inside the literal.

Audit the theorem roots through a repository-owned worker, `polean-audit`. It
replays every module outside the toolchain through the kernel, then reports
each root's kind, statement tree, and transitive axioms. It never sees the
expected proposition and reports no verdict: Rust settlement is the only
acceptance authority, so a report cannot choose its own outcome.

Settlement allows only an explicit pinned foundational set, initially `propext`,
`Quot.sound`, and `Classical.choice`; minimize actual use where possible. A
request may narrow that set but never widen it. Reject `sorryAx`,
native-computation trust axioms, and every undeclared assumption. Native
computation has no single trust axiom in the pinned Lean: each use asserts its
own axiom with a `_native` name component, so acceptance rests on the
allowlist. Lean documents the difference between these foundations and
additional axioms introduced by proof shortcuts.[^9][^10]

A process exit code or the presence of a theorem name is not acceptance.
Require the expected declaration type, exact requested claim coverage,
successful checking, and a machine-readable audit. Missing, malformed, or
contradictory worker output is a tool failure.

This establishes proof integrity under the §2.1 input model. Identifying a
foundation by name suffices only because that model excludes shadowing; roadmap
4.3.2 adds module provenance and a pinned replay base.[^11][^12][^13]

### 6.3 Runtime oracles

For v0, run OPA against `data.authz.allow` with only the exact source snapshot.
Run Regorus against the same bytes. Do not load the example directory
recursively: its mutation fixtures share a package and must never merge into
one policy. Pin Rego v1 and explicitly align runtime error options; Regorus
documents a built-in-error default that differs from OPA. The profile excludes
built-in calls, but recording this option prevents a future silent semantic
expansion.[^7][^14]

Preserve the result variants `true`, `false`, `undefined`, `error`, and
malformed transport output. On a valid admitted request, this profile expects
precisely one Boolean decision. Undefined, non-Boolean, multiple, or error
results produce `conformance_mismatch`, not a Boolean coercion. An OPA process
can exit normally while its query result is false; inspect the returned value,
not truthiness or process success.[^14]

The pinned binary was observed to print these shapes under
`eval --format json`. They are input to 2.3.2's typed classification, not its
design:

| Case                                        | Standard output                                | Exit |
| ------------------------------------------- | ---------------------------------------------- | ---- |
| Defined result                              | `{"result":[{"expressions":[{"value":...}]}]}` | 0    |
| Undefined, including a misspelt entry point | `{}`                                           | 0    |
| Conflict, built-in, or parse error          | `{"errors":[{"code":...}]}`                    | 2    |
| Missing input                               | empty, with the diagnostic on standard error   | 2    |

_Table 4: Output shapes observed from the pinned OPA binary. These are
observations supplied to 2.3.2's typed classifier, not the classifier's design._

Without `--strict-builtin-errors`, a built-in error collapses into `{}` with
exit 0, which is why the smoke observation passes that flag. Regorus, by
contrast, returns `Ok(Value::Undefined)` and renders it as the string
`"<undefined>"`, so the two runtimes disagree in text as well as in transport.
Compare typed values, never serialized text.[^7]

The general path uses the job's selected query and explicit fact environment.
Its oracle adapter needs observations that distinguish the supported semantic
outcomes in §5.1. When transport erases a distinction, such as sets versus
arrays, obtain the additional runtime type observation needed for comparison.
If the interface cannot expose a required distinction, report the conformance
gap without claiming tested agreement for it. Do not infer an erased type from
JSON shape or the expected model result. A non-Boolean value is not
automatically a conformance failure outside v0.

## 7. Bidirectional conversion and evidence

The formats and canonical-encoding proof below apply to the frozen v0 IR. E1
introduces separately versioned contracts for the generic model, facts, domain,
assumptions, and invariant definitions. Reuse the binding and replay
principles, but do not claim that the existing six-atom encoding proof covers
the new representation. E2 binds all five job inputs from §5.1, their semantic
versions, and the exact checked proposition. A claim ID and source digest alone
cannot identify a user-defined theorem. E1 needs this identity in its
development report; portable bundles and hardened replay remain E2 work.

The reverse path prints the six atoms into canonical Rego. Its first-slice
obligations are structural round-trip checks and differential execution:

```text
import(render(p)) = p
OPA(original, r) = OPA(render(import(original)), r)
```

These are test obligations for the initial Rust frontend and printer. They are
not described as proved source-equivalence theorems. Preserve the original
source separately; canonical formatting may change comments and bytes.

Canonical IR bytes use the fixed key order `profile`, then `rules`, compact
JSON, no incidental whitespace, preserved array order, and one final LF.
Identifiers are fixed ASCII strings. Duplicate keys and unknown fields fail.
This deliberately avoids needing a general-purpose canonicalization standard.

Two decoders read the IR. The general one accepts any JSON layout, including
either key order and any whitespace, and so reads the committed pretty-printed
fixtures. The strict one additionally requires the input to be exactly the
canonical bytes, and refuses any other valid encoding as non-canonical.
Evidence paths must use the strict reader: a lenient decoder at a binding
boundary would let one policy have many bundle digests. Both cap the document
at the input budget, validate the whole document as UTF-8 before parsing, and
refuse escaped spellings rather than unescaping them.

The canonical encoder is written inside `verus!` in `src/ir/model/` and is
verified where it ships. Two properties are proved. The encoder returns exactly
the specified bytes, and the encoding is injective: two policies with the same
canonical bytes have the same rules and the same atoms. Injectivity is stated
over atom sequences, because Verus does not make `Vec`'s view injective and so
`Rule` equality is not available in spec code; a rule holds one `Vec` and
nothing else, so this is the same information. A third property fixes the
document's bytes: the fixed header and footer, ASCII only, no space, tab, or
carriage return, and one final line feed. None of the three says anything about
Rego, admission, translation, or a runtime.

Bind an evidence bundle to exact source bytes, canonical IR bytes, the
normalized claim set, the profile, input schema, proof package, toolchain
tuple, selected entry point, and runtime options. Hash the complete relevant
artefacts, not just a human-readable version string. Include the orchestrator
build identity, Regorus dependency/features, OPA binary identity, Lean
toolchain and package lockfiles, and the axiom policy in that tuple.

A proposed bundle contains:

```text
manifest.json
source/policy.rego
model/policy.json
claims.json
profile.json
request.schema.json
proof/                 # diagnostic/reproduction material, never blindly executed
witnesses/             # concrete JSON requests, when present
conformance.json
result.json
```

For v0, verification requires explicit `--policy` and `--claims` arguments; the
profile fixes the query, facts, domain, and assumptions. The general path
receives or snapshots the selected query, fixed facts, quantified domains,
assumptions, invariant definitions, and claims from explicit sources, and
compares each value with its evidence binding before regenerating the proof
job. Reading any of these values only from the bundle and checking them against
the bundle's own binding would accept a weakened premise. `verify` then
reconstructs the model and regenerates the fixed proof job in a clean pinned
environment. Never import submitted `.olean` files or execute submitted `.lean`
files to check a bundle. For this tiny checker, recomputing the proof is
preferable to designing a portable proof-object format. Trusted toolchain
libraries may be cached; job-supplied compiled artefacts may not.

Call this **replayable proof evidence**, not a self-authenticating security
certificate. Hashes bind identity; they do not prove semantic correspondence or
identify an author. A signature service and public certificate registry are
outside v0.

## 8. CLI, outcomes, and failure semantics

[cli.txt](../contracts/cli.txt) and
[result.schema.json](../contracts/result.schema.json) define the draft v0
interface. The general path needs versioned command and result contracts that
carry §5.1's inputs; it must not reinterpret the existing schemas in place.

```bash
polean check policy.rego --profile polean.tenant-write.v0 --format json
polean prove policy.rego --claims claims.json --evidence evidence --format json
polean verify evidence --policy policy.rego --claims claims.json --format json
polean export-rego evidence --output canonical.rego
```

These are proposed commands, not a runnable interface in this draft pack.
`check` establishes admission only. For v0, `prove` and `verify` require all
six claims, fresh evidence checking, and required oracle observations. They
cannot succeed with the oracles silently disabled.

### Planned configuration boundary

Roadmap 2.1.4 will introduce the application edge and use published
`ortho_config` v0.10.0 with its default features. The application crate owns
Clap parsing and OrthoConfig data types; reusable policy and evidence libraries
receive validated Polean values and do not depend on OrthoConfig, print, or
exit. Derive `OrthoConfig` on application configuration types and keep parse
DTOs separate from domain types. The application must meet the release's Rust
1.89.0 minimum; reusable libraries retain their own minimum. No dependency or
executable exists yet. [ADR 0004](adrs/adr-0004-cli-configuration.md) records
this decision.

Only the presentation format of `check` and `prove` is configurable. The
planned default is `text`, and explicit `--format text|json` has the highest
precedence. The application reads optional TOML files in this order:
`$XDG_CONFIG_HOME/polean/config.toml` (or `$HOME/.config/polean/config.toml`
when `XDG_CONFIG_HOME` is unset), then `.polean.toml` in the working directory.
There is no ancestor search, explicit configuration-path flag, or environment
file override. Missing optional files are ignored; unreadable or malformed
files, unknown keys and invalid values are configuration errors. Supported
tables are `[cmds.check]` and `[cmds.prove]`, each with a `format` key. The
application selects exactly these two paths and composes their file sources in
order. It must not use the default first-wins discovery or automatically add
system, home, ancestor, CLI-path or environment-path candidates. TOML `include`
directives, `extends`, and named configuration profiles are unsupported and
must be rejected before any loader removes their keys. The application maps
`POLEAN_CHECK_FORMAT` and `POLEAN_PROVE_FORMAT` to their respective fields.
Precedence is default, user file, project file, environment, then explicitly
provided CLI flag. Clap defaults must remain below file and environment values:
use `cli_default_as_absent` with the match-aware v0.10.0 merge API. Each
`check` and `prove` configuration type must default `format` to `text`; test
the path with no file, environment value, or CLI flag. Reject unknown keys in
the complete file, including inactive command tables.

`verify` and `export-rego` do not discover files or read configuration
variables; their arguments are CLI inputs. The planned `verify` format default
is `text`, overridden only by its explicit `--format` flag. Policy, claims,
evidence and output paths, the selected query, quantified domains, assumptions,
the policy `--profile`, budgets, requirements and proof semantics remain
CLI-only or fixed by the contract. `--profile` names the policy profile; named
OrthoConfig profiles are disabled. No legacy files or variables exist. The
proposed executable is `polean`, not a Cargo subcommand. The CLI has no
localization requirement yet; help and parse errors use Clap's normal language
and streams. Help and version exit 0 on stdout; parse errors use Clap's exit 2
on stderr, configuration errors use exit 5, and tool failures use exit 6.

| Outcome                | Exit | Meaning                                                                                                                                                 |
| ---------------------- | ---- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `model_proved`         | 0    | All model claims checked; bindings and conformance gates passed. Translation still reads `trusted_frontend`, runtime correspondence `tested_agreement`. |
| `refuted`              | 2    | At least one claim has a checked concrete witness; preserve per-claim results.                                                                          |
| `unknown`              | 3    | No settled verdict because a controlled limit or proof obligation remained unresolved.                                                                  |
| `unsupported`          | 4    | Legal source or requested capability lies outside the profile.                                                                                          |
| `invalid_input`        | 5    | Invalid syntax, JSON, request, claim set, or configuration.                                                                                             |
| `tool_error`           | 6    | Missing dependency, worker crash, protocol failure, or failed required invocation.                                                                      |
| `invalid_evidence`     | 7    | Binding, theorem, axiom policy, or artefact validation failed.                                                                                          |
| `conformance_mismatch` | 8    | An oracle disagreed with the model or returned an inadmissible outcome.                                                                                 |

An aggregate failure never erases useful checked per-claim evidence. If an
oracle mismatch accompanies a model counterexample, retain the counterexample
but give the aggregate conformance failure precedence. Otherwise prefer invalid
evidence, tool failure, or invalid input over an incomplete logical verdict.
The result consumer validates these combinations explicitly.

Schema validation alone cannot establish acceptance. For v0, enforce the six
unique expected IDs; all must be proved for exit zero. Verify non-null binding
identities, allowed theorem roots, witness containment, assurance consistency,
and the absence of failed required gates. A malformed report cannot choose its
own exit status by setting a JSON field.

For a user-defined claim set, completeness means checking every explicitly
requested invariant against its bound definition and premises. It does not mean
requiring tenant-write IDs. Preserve per-claim `unknown` and `refuted`
outcomes, and report unsupported invariant constructs explicitly.

Write one structured result to stdout and bounded diagnostics to stderr. Escape
untrusted text and keep raw witness inputs out of routine logs. Evidence export
is explicit. Atom-to-source maps explain a failed claim without inventing a
unique causal rule when several rules authorize the witness.

## 9. Lessons from the Lean-to-Rust transpiler

The supplied shared conversation was inaccessible.[^15] A recovered summary
identified `auser/lean4-prod` and its correspondence concerns. This draft
rechecked its README and relevant generated-shift source rather than treating
the earlier analysis as a fresh audit of the entire repository.[^16][^17][^18]

The README describes lowering through Lean's compiler normal form, erasing
proofs, and representing natural numbers with bounded Rust integers. The
inspected code includes `checked_shl` lowering. Rust's documentation explicitly
allows a checked left shift to discard high bits: it checks the shift amount,
not lossless preservation of an unbounded natural-number result.[^16][^17][^18]

| Lesson                                                                            | Polean decision and falsification check                                                                                                                 |
| --------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------- |
| A source theorem and successful target compilation do not establish preservation. | Keep Lean as the model proof environment and existing source runtimes as oracles. Reject any release wording claiming a verified Rust policy evaluator. |
| Matching API names can hide semantic differences.                                 | Exclude numbers and arithmetic initially. Any later numeric profile must specify width, overflow, division, and conversions before adding code.         |
| Erasing proof-only preconditions does not enforce them at a foreign interface.    | Validate request shape and provenance assumptions explicitly. Do not place tenant equality in an assumed precondition.                                  |
| Proof-root coverage is useful inventory, not a proof of the translation.          | Check the exact theorem proposition and full source binding; keep frontend trust visible even when every root passes.                                   |
| Shared expected-output generation can reproduce the same error twice.             | Test original Rego in OPA, compare Regorus, use independently written requirements, and retain hand-authored mutations.                                 |
| Internal compiler dependencies introduce another compatibility boundary.          | Use stable surface Lean data modules, pin the toolchain, and avoid LCNF export or runtime code generation in v0.                                        |

The runtime preservation direction matters. To transfer a safety theorem, a
later proof must establish `RuntimeAllows(source, r) → ModelAllows(ir, r)`
under the stated input relation. To transfer the positive availability
requirements, the reverse direction and relevant termination/error behaviour
also matter. A runtime that always denies is safe in the first direction but
fails the product contract. Neither direction is proved by the initial
conformance suite.

## 10. Verification obligations

These are release obligations, not accomplished results. V1–V6, V9, and the
canonical-source part of V10 describe the frozen v0 semantics and renderer;
they do not establish general Rego coverage. E1 adds the generic model and
invariant soundness obligations in §5.1 and the source-to-result acceptance
test in §12.1. Binding, outcome, original-source conformance, and audit
obligations apply to each supported contract with its own premises and semantic
version. A general Rego renderer is not a prerequisite for E1 or E2.

| ID  | Property                                                                                                                              | Method and scope                                                                             | What remains unchecked                                       |
| --- | ------------------------------------------------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------- | ------------------------------------------------------------ |
| V1  | Every admitted atom has the specified request meaning.                                                                                | Lean atom-case lemmas; complete profile-adapter fixtures.                                    | Rust parsing and source mapping remain trusted.              |
| V2  | `evalRequest p r = evalFacts p (α r)`.                                                                                                | Lean structural induction over every admitted IR policy.                                     | Full Rego semantics and actual runtimes.                     |
| V3  | Every fact vector occurs in `allFacts`; `α(γ(f)) = f`.                                                                                | Lean Boolean case analysis.                                                                  | JSON decoder correctness and actual attribute provenance.    |
| V4  | Finite checking implies each universal model claim.                                                                                   | Lean soundness theorem and per-policy kernel-reduced certificate.                            | Runtime refinement.                                          |
| V5  | A reported model counterexample violates the named claim.                                                                             | Lean witness proof plus concrete JSON replay in OPA and Regorus.                             | General runtime equivalence beyond observations.             |
| V6  | All six baseline requirements hold; deny-all fails availability.                                                                      | Checked model claims and independent truth-table acceptance fixtures.                        | Application-level availability or system state changes.      |
| V7  | Evidence names exactly the policy, domain, requirements, and environment checked.                                                     | Negative substitution fixtures and clean regeneration against explicit inputs.               | Hash collision assumptions and host compromise.              |
| V8  | Unsupported, malformed, incomplete, or timed-out work never passes.                                                                   | Adversarial state/result matrix; process-kill and corrupt-output injection.                  | General absence of implementation defects.                   |
| V9  | Rendering and re-import preserve admitted IR.                                                                                         | Property generation within profile bounds and exact structural comparison.                   | Formal parser/printer proof.                                 |
| V10 | Original and canonical source agree with model on required cases.                                                                     | Independent OPA/Regorus conformance observations.                                            | Universal source-runtime correspondence.                     |
| V11 | Acceptance implies kernel replay, the exact statement, exact root coverage, and only approved axioms.                                 | Verus proof of settlement; corpus at the real worker.                                        | The report's truthfulness; environment integrity (V12).      |
| V12 | The answering Lean environment is the one the evidence names: no shadowed module, forged privileged name, or altered trusted package. | Regression fixtures from the findings record; identity comparison against the 4.1.1 binding. | Crafted `.olean` files, host compromise, and kernel defects. |

Beside V7 and V9, the canonical-encoding proof establishes a property neither
row states: the map from a Polean policy to canonical IR bytes is injective. V7
binds evidence to those bytes; V9 concerns the Rego printer and its re-import.
The proof says that two policies with the same canonical bytes are the same
policy, so one byte sequence cannot silently encode a policy that was never
checked. A digest of those bytes names one policy only if the hash does not
collide; collision-freedom is a property of the hash, and V7's binding is what
ties the digest to the policy actually checked. It says nothing about whether
either policy belongs to the profile, whether the Rego printer round-trips, or
whether a runtime agrees.

The trust ledger must describe these boundaries even when every test passes.
Test success never upgrades `trusted_frontend` to `proved_translation`.

### 10.1 Counterexamples and interaction coverage

The independent v0 fixture expectations are:

| Mutation                          | Required failing claim                  |
| --------------------------------- | --------------------------------------- |
| Remove administrator tenant guard | Tenant isolation.                       |
| Remove owner lock guard           | Locked writes require an administrator. |
| Remove owner identity guard       | Administrator-or-owner authorization.   |
| Remove administrator action guard | Write-only access.                      |
| Remove all non-default rules      | Both availability requirements.         |
| Remove owner rule                 | Owner-write availability.               |

For v0, exercise all 32 fact vectors for each policy in model validation and
both source oracles.[^19] Add variants with empty strings, distinct Unicode
sequences, escaped JSON, mismatched identifiers, and long strings inside
limits. These variants test adapters; they are not additional premises in the
abstraction theorem.

Require targeted combinations rather than a random feature checklist:
unsupported syntax in a rule that never fires; false or missing oracle
decisions on a model allow; unchanged IR with changed source bytes; reordered
or omitted claims; valid evidence with an altered profile; timeout after some
claims prove; and malformed JSON that supplies `"false"` instead of `false`.

V0 property generation must retain the closed profile and shrink a mismatch
while preserving syntax validity and the disagreement. Oracle inputs and
expected requirements must not come solely from the frontend mapping under
test. The hand-authored source fixtures remain independent sentinels for
mapping mistakes.

## 11. Resource control and execution environment

Start with Linux local execution, one proof job at a time, no daemon, database,
remote solver, or mandatory async runtime. A synchronous Rust process
supervisor is sufficient for this workload. Split crates or add a service only
after a second consumer or measured concurrency need creates a concrete
boundary.

For v0, set proposed defaults of 64 KiB source/input, 16 rules, 16 atoms per
rule, 60 seconds per end-to-end verification, 2 GiB memory, and 1 MiB
structured output. The profile records these as initial budgets, not proven
performance. Propagate a single remaining deadline through all child
invocations; do not restart a full budget for each oracle input. Kill and reap
the process group on cancellation.

The general path declares its own measured operational limits. The v0 rule and
atom counts do not restrict its semantic model. Any finite bound needed for a
proof belongs in the visible domain contract in §5.1.

Use a private job directory, immutable input snapshots, a cleared environment,
explicit executable paths, a network-disabled sandbox, and bounded
stdout/stderr. Reject symlinks, path traversal, and artefact paths outside that
directory. Spawn argument arrays, never shell-concatenate policy paths. Missing
enforced isolation is an execution failure for the first public profile, not a
silently degraded security mode.

Roadmap 1.2.4 selected the mechanism and showed it enforceable on its probe
host: each child runs in a transient systemd user scope, which supplies cgroup
v2 memory, swap, and task limits and a whole-tree kill, and inside bubblewrap,
which supplies user, network, mount, PID, IPC, and UTS namespaces and an
allowlisted, read-only filesystem view.[^20][^21][^22][^23] The scope is
created with `systemd-run --user --scope` and the properties `MemoryMax=`,
`MemorySwapMax=0`, `TasksMax=`, `OOMPolicy=kill`, `KillSignal=SIGKILL`, and
`RuntimeMaxSec=`; bubblewrap binds `/usr`, the program, and the input snapshot
read-only, mounts `/proc` and `/dev` fresh and remounts `/dev` read-only
(`/proc` is a fresh procfs mount, not a host path, but it is not remounted
read-only), gives the job a private `--size`-bounded tmpfs scratch area, and
remounts the root read-only before executing. Teardown kills the process group,
records any survivor, writes `cgroup.kill`, reaps, and confirms the cgroup
empty. Standard output is capped at 1 MiB and standard error at a probe-chosen
64 KiB, each stream captured by the same bounded kernel. Address-space limits
are not a substitute for cgroup memory accounting: a Go runtime reserves
address space at start-up, so `RLIMIT_AS` bounds reservation rather than
committed memory.[^24]

The mechanism has enforcement prerequisites, not a supported platform: Linux
with cgroup v2; a systemd user manager reachable through `XDG_RUNTIME_DIR` that
delegates the `memory` and `pids` controllers; `systemd-oomd` inactive or
confirmed not to have caused a reported kill; bubblewrap 0.10.0 or later; and a
host policy that permits bubblewrap to create its namespaces. Ubuntu 24.04 and
later fail closed under their default AppArmor restriction, and a host without
a systemd user session or delegated controllers fails closed with a named
reason.
[ADR 0007](adrs/adr-0007-enforce-the-execution-boundary-with-a-user-scope-and-bubblewrap.md)
records the decision, its evidence, the alternatives, and the residual
trust.[^25] Roadmap 4.3.1 promotes the mechanism into the product, and 4.3.3
measures budgets on an agreed machine.

Provision the trusted Lean package and dependencies before jobs. A submitted
Lake file must never control a build. The tuple is pinned in
[ADR 0003](adrs/adr-0003-pin-the-e0-toolchain-tuple.md): the Rust toolchain
file and lockfile, Regorus `=0.13.0` with features `["ast", "std"]`, the Lean
release and its committed `lake-manifest.json`, and the OPA binary digest
recorded in `toolchain-pins.json`. `make tools` provisions the two downloadable
artefacts behind a digest check, and `make toolchain-smoke` replays them. That
tuple was tested on `x86_64-unknown-linux-gnu`; it is not tested on any other
platform, and the Lean archive's provenance is trust on first use.

Cache trusted build/toolchain artefacts. Defer proof-result caching until the
binding and replay path has passed adversarial checks. Build CI should stay
within a proposed 4 vCPU / 8 GiB envelope; non-build validation should fit 1
vCPU / 2 GiB. Measure warm verification wall time and peak resident memory. No
paid proving service or recurring background runner is required.

## 12. Vertical experiments and exit gates

A standalone syntax library or proof notebook is not an exit gate. Each
experiment adds an observable user workflow. These are scope boundaries, not a
separate full project roadmap.

| Experiment                                        | Hypothesis                                                                                    | Demonstrable slice                                                                                                                             | Evidence and stop condition                                                                                                                                                                                                 |
| ------------------------------------------------- | --------------------------------------------------------------------------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------- | --------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| E0: first source-bound claim                      | A tiny exact frontend and finite model are sufficient for a meaningful source-first workflow. | One development command reads baseline source, proves tenant isolation, and produces a checked witness for the cross-tenant mutation.          | Pin a working toolchain tuple; document source trust; inspect full AST coverage; V11 holds under the §2.1 input model. Stop rather than generalize if the frontend cannot enforce admission. E0 is not a public v0 release. |
| E1: reusable semantics and independent invariants | One semantic and proof interface can check different policies and user-authored requirements. | The tenant example and a second fact domain share the general pipeline; the frozen v0 path also completes its six-claim regression contract.   | Complete the generality test below before E2. Then V1–V6 and the v0 finite-domain lemmas pass Lean checking. New application vocabulary must not require verifier code or per-policy proof scripts.                         |
| E2: reviewer replay                               | Evidence can remain bound and reproducible across an untrusted artefact boundary.             | A clean invocation verifies explicit source, facts, domains, and invariant files, reconstructs evidence, and replays OPA/Regorus observations. | V7–V10, V12, hostile-input matrix, sandbox limits, and measured budgets pass for the accepted contracts. The v0 ToR criteria and E1 generality evidence remain distinct.                                                    |
| First user review                                 | The workflow improves an actual policy review.                                                | Sponsor and reviewer inspect meaningful changes and independent requirements across the accepted domains.                                      | Record a proceed/revise/stop decision under SC8 and assess generality separately. A failed review triggers a design correction, not another application-specific atom list.                                                 |

### 12.1 First post-E0 generality test

Start roadmap 3.3 immediately after E0, before the remaining v0 regression work
in 3.1–3.2 and before E2. Task numbers preserve existing references; dependency
order governs execution. Reuse E0's bounded supervision and proof-integrity
checks on trusted repository inputs. Portable evidence packaging, hostile
bundle replay, and production environment hardening do not gate this test.

Use a second example with a different fact schema and query, such as deployment
candidate selection. It reads a supplied collection of targets from `data`,
compares each target's capacity with an `input` requirement, checks region
membership, and returns a set of candidates. Independently written invariants
require every returned candidate to meet the capacity and region constraints,
and require eligible candidates to remain available. This exercises numeric
comparison, membership, variable binding, and a non-Boolean result. Roadmap
3.3.1 fixes the source, facts, domain, and invariant files before proof work;
the example is an acceptance fixture, not evidence of sponsor adoption.

The test passes only when:

1. The original tenant policy and the second policy use the same generic
   frontend, model, invariant interpreter, and proof-job interface. The frozen
   v0 path remains a separate compatibility and regression contract.
2. After implementing the generic constructs, a further variant changes field
   paths, constants, and an expressible invariant using only policy, fact,
   domain, and specification files. No application-specific Rust/Lean atom,
   claim case, evaluator branch, or hand-written policy proof is added.
3. Baselines have checked safety and positive evidence over the declared
   domain. A weakened policy has a checked concrete counterexample, replayed
   against the original source in OPA and Regorus. Finite bounds, if required,
   appear as premises; fixture enumeration alone is insufficient.
4. The development report binds §5.1's inputs and states the exact theorem,
   semantics, remaining source/runtime trust, and domain-consistency status.
   Changing a premise or invariant changes the checked proposition.
5. An admitted but unresolved obligation reports `unknown`; an unimplemented
   construct reports `unsupported`. Neither becomes a weaker success claim.

If the test fails, revise the semantic or invariant interface before E2. A
second hard-coded profile does not satisfy it. The next language increments
then expand the same semantics and specification surface towards arbitrary pure
Rego. Formal source translation and production-runtime refinement remain
separate assurance work; broader language coverage does not wait for them.

## 13. Alternatives and unresolved decisions

| Decision                 | Selected approach                                                                               | Alternative and reason for deferral                                                                                                                                |
| ------------------------ | ----------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------ |
| Orchestration            | Rust, one package with modules.                                                                 | Python or Go would add another language without removing Lean or the Regorus adapter. No concrete need justifies that boundary.                                    |
| Proof method             | Exact five-fact abstraction for v0; sound strategies over compositional semantics after E0.     | General SMT compilation adds no capability E0 needs. Later solver assistance must justify its trust and produce checked evidence rather than an unchecked verdict. |
| Policy representation    | Closed v0 data IR; a versioned language IR and independent invariant data after E0.             | More application-specific atom lists would repeat the spike's limitation. Arbitrary submitted Lean functions would break the generated-module boundary.            |
| Runtime                  | OPA remains the source oracle; Regorus supplies another observation.                            | A generated Rust evaluator would add a new preservation obligation before the policy workflow has demonstrated value.                                              |
| Input semantics          | Strict typed v0 requests; explicit facts, quantified domains, and structured outcomes after E0. | Full language coverage would expand E0 substantially. E1 implements the semantics its second example requires and exposes unsupported constructs without coercion. |
| Evidence consumption     | Regenerate fixed proofs from admitted data.                                                     | Importing arbitrary compiled proof artefacts creates an avoidable integrity and execution boundary.                                                                |
| Verification environment | Lean for language/model theorems.                                                               | SPARK may suit a later verified imperative runtime, but a second proof tool does not itself establish cross-language correspondence.                               |

The [SMT discovery spike](../validation/smt/README.md) supports retaining
enumeration. For both Z3 and cvc5, it recommends rejecting per-policy search
for proofs and witnesses in v0 and rejecting verdict-based settlement in every
profile. It defers core-guided discovery and reconstruction for reusable
proofs, and numeric witness search until a larger domain justifies it. Neither
production integration nor a roadmap change follows from the spike.

Cedar Analysis is adjacent authorization-analysis prior art; Polean does not
depend on it in v0.[^26]

The remaining prerequisites follow. E0 is an experiment on trusted repository
inputs: it needs a working toolchain and supervised local runs, not a sandbox.
The admission frontend delivered by 2.1.2 and the axiom-audit spike (1.2.3) no
longer gate semantics and supervisor work. The admission-only `check` command
(2.1.4) will report through that frontend without accepting a theorem, and the
source-bound E0 command (2.3.3) will call the delivered admission path and
accept its theorem only with the foundational axioms (2.2.4). The roadmap tasks
named in the last column track each item's state. Do not invent an upstream API
or silently weaken a prerequisite when a spike fails.

E1 inherits E0's development boundary and must establish the §12.1 result
before E2. Completed audit, encoding, and isolation work remains useful; its
existence does not make further custody machinery a prerequisite for semantic
generality. Roadmap 3.3 owns the new contracts and smallest sound proof
strategy; phase 6 expands their language coverage while release work proceeds.

| Prerequisite            | Role                   | E0 needs                                                                                                                                                                                                                                                                                                                                                                                         | Public release needs                                                                                       | Roadmap                           |
| ----------------------- | ---------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------------------------------------------------- | --------------------------------- |
| Toolchain tuple         | maintainer             | Met by ADR-003 and `make toolchain-smoke`                                                                                                                                                                                                                                                                                                                                                        | Lockfiles, Regorus features, and OPA digest pinned and replayed cleanly                                    | 1.2.1, 4.3.3                      |
| Admission coverage      | maintainer             | Met by 1.2.2 and the [feasibility record](admission-feasibility-record.md): a closed decode, a profile walk, a verified canonical-token recognizer, and a verified span derivation, delivered in `src/frontend/` by 2.1.2; the admission-only `check` command (2.1.4) will report through it, and the source-bound E0 command (2.3.3) will admit through it and fail closed on anything unmapped | Hostile-source coverage of the same fail-closed admission                                                  | 1.2.2, 2.1.2, 2.1.4, 2.3.3, 4.2.3 |
| Axiom audit             | maintainer             | 1.2.3 demonstrates the audit interface under the §2.1 input model; 2.2.4 accepts the E0 theorem only with the foundational axioms, rejecting `sorryAx` and native-computation axioms                                                                                                                                                                                                             | The same audit applied by `verify` to freshly regenerated jobs                                             | 1.2.3, 2.2.4, 4.1.3               |
| Environment integrity   | maintainer             | Not needed; generated modules stay inside the §2.1 input model, and reports name it                                                                                                                                                                                                                                                                                                              | Module provenance, a pinned replay base, and trusted-package identity enforced                             | 4.3.2                             |
| Execution environment   | maintainer             | Supervised local runs with a deadline, on trusted repository inputs; 1.2.4 selected the scope-and-bubblewrap mechanism and showed it enforceable on its probe host                                                                                                                                                                                                                               | Enforced offline sandbox with memory and output limits, process-group kill, and private storage            | 1.2.4, 4.3.1                      |
| Resource budgets        | maintainer             | Not needed; measurement is E2 evidence                                                                                                                                                                                                                                                                                                                                                           | Measured limits on an agreed machine                                                                       | 4.3.3                             |
| Assurance statement     | sponsor                | ADR 0002 accepted                                                                                                                                                                                                                                                                                                                                                                                | Profile-specific wording; ADR 0002 governs v0, and general claims name §5.1's premises and remaining trust | 1.1.1, 3.3.4, 5.2.1               |
| Dependency distribution | sponsor                | Not needed                                                                                                                                                                                                                                                                                                                                                                                       | Decision covering dependency licences; Polean's own ISC licence is already settled (ADR 0001)              | 5.2.2                             |
| First user review       | sponsor, policy author | Not needed                                                                                                                                                                                                                                                                                                                                                                                       | SC8 proceed, revise, or stop decision                                                                      | 5.1.1                             |
| Attribute provenance    | application owner      | Outside the theorem                                                                                                                                                                                                                                                                                                                                                                              | Still outside the theorem; integrator documents ingress (OQ3); not a release blocker                       | 5.1.1                             |
| Design transcript (OQ7) | sponsor                | Not needed                                                                                                                                                                                                                                                                                                                                                                                       | Not a blocker; the transcript is already excluded from acceptance evidence (ToR §8.3)                      | none                              |

## 14. Draft artefacts and provenance

The adjacent JSON schemas, source fixtures, mutations, and validation script
make the scope executable enough to inspect. They do not implement the Rust
orchestrator, Lean proof package, parser, or a certified translator. The
[validation record](../validation/README.md) states which checks ran and which
proof/runtime checks did not.

This document now lives in the `leynos/polean` repository. The repository
supplies the documented paths, contracts, examples, and design validation
fixtures, and roadmap 2.1.1 added bounded ingestion and the closed policy IR
with its verified canonical encoder. It does not implement the proposed Rust
orchestrator, Lean package, frontend, sandbox, or evidence verifier. Repository
presence must not be reported as proof completion.

The technical-design structure follows the df12 security-oriented pattern:
threats and trust boundaries before components, named verification obligations,
external contracts, explicit failure outcomes, and an editing pass. The terms
of reference define the first experiment and its longer-term ambition.
[ADR 0009](adrs/adr-0009-generalize-pure-rego-after-e0.md) records the proposed
post-E0 direction and sequencing. This revision changes no executable grammar,
contract, or proof claim.[^27][^28][^29]

Sources were inspected on 2026-10-04 unless their footnote records a later
date. Moving documentation URLs describe the inspected API, not a substitute
for release pins.

[^1]: [OPA time built-ins](https://www.openpolicyagent.org/docs/policy-reference/builtins/time):
   clock reads and query-local consistency do not constitute pure evaluation.
   Inspected 2026-12-03.

[^2]: [OPA v1.21.2 AST parser](https://github.com/open-policy-agent/opa/blob/v1.21.2/v1/ast/parser.go):
   metadata recognition and the parser's source limits. Inspected 2026-10-31.

[^3]: [OPA v1.21.2 scanner](https://github.com/open-policy-agent/opa/blob/v1.21.2/v1/ast/internal/scanner/scanner.go):
   lexical rules and byte handling compared against Regorus. Inspected
   2026-10-31.

[^4]: [OPA policy language](https://www.openpolicyagent.org/docs/policy-language).
   Rechecked 2026-12-03.

[^5]: [Lean elaboration and compilation](https://lean-lang.org/doc/reference/latest/Elaboration-and-Compilation/):
   separation of checking and execution.

[^6]: [OPA errors guide](https://www.openpolicyagent.org/docs/errors):
   compile-time and evaluation errors, undefined results, and runtime options.
   Inspected 2026-12-03.

[^7]: [Regorus 0.13.0 Engine API](https://docs.rs/regorus/0.13.0/regorus/struct.Engine.html):
   AST feature, source evaluation, and explicit error options. Inspected
   2026-10-21.

[^8]: [Regorus 0.13.0 changelog](https://github.com/microsoft/regorus/blob/regorus-v0.13.0/CHANGELOG.md):
   the breaking path changes from 0.12.0 and the baseline it supersedes.
   Inspected 2026-10-21.

[^9]: [Lean axioms](https://lean-lang.org/doc/reference/latest/Axioms/):
   foundational axioms, `sorryAx`, and additional trust from native computation.

[^10]: [Lean 4.35.0 release notes](https://lean-lang.org/doc/reference/latest/releases/v4.35.0/):
   the `lake check` facilities, their sandbox requirement, and the removal of
   `Lean.trustCompiler`. Inspected 2026-10-21.

[^11]: [Validating a Lean proof](https://lean-lang.org/doc/reference/latest/ValidatingProofs/):
   the escalating checks, `_native` axiom names, and the `.olean` attack
   surface. Inspected 2026-11-05.

[^12]: [leanprover/comparator](https://github.com/leanprover/comparator):
   statement comparison across environments, merged into core as
   `lake comparator`. Inspected 2026-11-05.

[^13]: [SafeVerify](https://github.com/GasStationManager/SafeVerify): replay
   followed by checks on the replayed environment, with JSON output. Inspected
   2026-11-05.

[^14]: [OPA CLI](https://www.openpolicyagent.org/docs/cli): explicit
   evaluation inputs, query output, and runtime options.

[^15]: [User-supplied shared discussion](https://chatgpt.com/share/6ac21ad3-64ec-83eb-96a2-7d459bac7164?ogimg=plain):
   direct fetch failed. A recovered summary identified lessons; the lean4-prod
   and Rust shift documentation supplied independently checked primary evidence
   for the concrete transpilation issue.

[^16]: [lean4-prod README](https://github.com/auser/lean4-prod/blob/main/README.md):
   inspected compiler route, proof erasure, and bounded natural-number contract.

[^17]: [Inspected lean4-prod code-generation source](https://github.com/auser/lean4-prod/blob/991956fe427bb646498fd0912c89b71be71e7beb/rust/prod-codegen/src/lib.rs):
   `checked_shl` lowering, corroborated by source-search excerpts at this
   commit.

[^18]: [Rust u64 checked shifts](https://doc.rust-lang.org/std/primitive.u64.html#method.checked_shl):
   shift-count checking does not guarantee lossless unbounded arithmetic.

[^19]: [OPA policy testing](https://www.openpolicyagent.org/docs/policy-testing).

[^20]: [Bubblewrap](https://github.com/containers/bubblewrap): the unprivileged
   sandbox and its namespace and filesystem options.

[^21]: [`systemd.resource-control(5)`](https://www.freedesktop.org/software/systemd/man/latest/systemd.resource-control.html):
   cgroup v2 properties, `OOMPolicy=kill`, and transient scopes.

[^22]: [Control Group v2](https://docs.kernel.org/admin-guide/cgroup-v2.html):
   `memory.max`, `memory.swap.max`, `pids.max`, `memory.oom.group`,
   `cgroup.kill`, and `cgroup.events`.

[^23]: [`namespaces(7)`](https://man7.org/linux/man-pages/man7/namespaces.html)
   and
   [`network_namespaces(7)`](https://man7.org/linux/man-pages/man7/network_namespaces.html):
   namespace isolation, including the abstract Unix socket namespace.

[^24]: [Go issue 38010](https://github.com/golang/go/issues/38010):
   `RLIMIT_AS` and the Go runtime's reserved address space.

[^25]: [ADR 0007](adrs/adr-0007-enforce-the-execution-boundary-with-a-user-scope-and-bubblewrap.md):
   the recorded execution-boundary decision, alternatives, and residual trust.

[^26]: [Cedar Analysis](https://aws.amazon.com/blogs/opensource/introducing-cedar-analysis-open-source-tools-for-verifying-authorization-policies/):
   adjacent authorization-analysis prior art; no dependency in v0.

[^27]: [df12 technical-design skill](https://github.com/leynos/df12-documentation-skills/blob/main/skills/tech-design-doc/SKILL.md).

[^28]: [df12 document anatomy](https://github.com/leynos/df12-documentation-skills/blob/main/skills/tech-design-doc/references/document-anatomy.md).
   Inspected blob: `c4b40c97bab445760d846fe5de33e324f44a5f17`.

[^29]: [df12 research protocol](https://github.com/leynos/df12-documentation-skills/blob/main/skills/tech-design-doc/references/research-protocol.md)
   and
   [editing checklist](https://github.com/leynos/df12-documentation-skills/blob/main/skills/tech-design-doc/references/editing-checklist.md).
