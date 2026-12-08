# 2.1.2 Implement complete Regorus admission with diagnostic source maps

This ExecPlan (execution plan) is a living document. Keep `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan`
current as work proceeds.

Status: DRAFT (revision 1; awaiting community-of-experts review and user
approval). No implementation may begin until the user approves this plan.

Branch: `2-1-2-regorus-admission-with-diagnostic-source-maps`.

Roadmap item: `2.1.2` in `docs/roadmap.md`. Its checkbox stays unchecked while
this plan is a draft and while implementation is under way. The implementer
ticks it only when the accepted deliverable and its evidence are complete.

## Purpose / big picture

Polean checks policies written in Rego, the policy language of Open Policy
Agent (OPA). Its first experiment, called E0, handles one deliberately tiny
dialect, the profile `polean.tenant-write.v0`. A policy in that profile is one
module: package `authz`, the import `rego.v1`, one `default allow := false`,
and zero to 16 `allow if { ... }` rules. Each rule body holds one to 16
comparisons, and each comparison must be one of six fixed forms called _atoms_,
such as `same_tenant`, written `input.subject.tenant == input.resource.tenant`.

_Admission_ is the decision that a source belongs to the profile. It is the
first of four claims Polean keeps separate: (1) the source belongs to an
admitted profile; (2) the model satisfies a requirement; (3) translation from
source to model corresponds to the submitted Rego; (4) a runtime corresponds to
the model. This plan delivers claim 1 only, as a library function. It proves
nothing about claims 2 to 4.

Today the library can read a source safely (`polean::source::PolicySource`) and
can represent an admitted policy (`polean::ir::Policy`), but nothing in `src/`
connects them. The only code that decides admission is a test-only feasibility
spike under `tests/admission/`. The spike uses a throwaway `Vec<Vec<String>>`
instead of `Policy`, matches atoms by comparing rendered text, attaches a
free-text `detail` string to each rejection, and reports no span at all for
some failures.

After this work a library caller can write:

```rust
use polean::frontend;
use polean::source::PolicySource;

let source = PolicySource::from_bytes(bytes)?;
match frontend::admit(&source) {
    Ok(admitted) => {
        let policy = admitted.policy();       // the semantic IR, unchanged
        let map = admitted.source_map();      // spans, in a separate sidecar
    }
    Err(rejection) => {
        // A closed reason code, the stage that refused, a byte span that is
        // always present, and a disposition: unsupported, invalid input, or
        // tool error. No attacker-chosen text.
    }
}
```

The observable outcomes are:

1. The baseline `examples/tenant-write/policy.rego` and all six committed
   mutations, including the weakened administrator rule in
   `examples/tenant-write/mutations/cross-tenant-admin/policy.rego`, are
   admitted, and each resulting `Policy` equals the committed `policy.json`
   beside it.
2. Each of the six comparisons maps to its atom by the parsed structure of its
   operands, confirmed by the exact canonical bytes. Reversing the operands of
   any of the six is rejected with reason `atom.unknown` and the span of that
   comparison.
3. Unsupported forms, a `METADATA` comment, and an AST node the decoder does
   not know all fail closed. Every rejection carries a byte span and says how
   precise that span is.
4. Byte spans live in a `SourceMap` sidecar. Two sources that differ only in
   spacing and comments give equal `Policy` values and equal canonical bytes,
   and different source maps.
5. The spike's decision path no longer exists as a second implementation: the
   `admission` integration tests exercise `polean::frontend`.

This is the production half of
[ADR 0005](../adrs/adr-0005-admit-by-ast-mapping-and-canonical-token-recognition.md),
which says roadmap 2.1.2 "owns production admission, diagnostics, and source
maps; it must carry the conjunction and the closed reason codes forward".

The command-line `check` command is roadmap 2.1.4 and is not delivered here. E0
is a development demonstration; nothing in this plan may present admission as a
successful public `prove` or `verify`.

## Constraints

Hard invariants. Violation requires escalation, not a workaround.

- C1. Admission stays the conjunction ADR 0005 fixes: a closed decode of the
  Regorus AST JSON, a profile walk, and a canonical-token recognizer. A source
  is admitted only when all three succeed. None may be skipped, reordered so
  that IR is produced by the recognizer, or made advisory.
- C2. The profile is not widened. No new atom, operand orientation, literal,
  reference form, trivia rule, or reason-code family that admits a source the
  1.2.2 corpus rejects. `contracts/profile.json` and every file under
  `contracts/` stay byte-identical. The versioned v0 contracts are immutable
  (technical design §1.1).
- C3. The semantic IR is unchanged.
  `polean::ir::{Atom, Rule, Policy, CanonicalIr}` gain no field, variant, trait
  implementation, or method. Spans never enter the IR or its canonical bytes.
- C4. No diagnostic may contain text taken from the source or from a Regorus
  error message. A rejection is a closed code, a stage, a span, and a span
  precision; its message is a `&'static str` chosen by the code. This carries
  forward the 2.1.1 rule that a diagnostic cannot echo attacker-chosen content.
- C5. The toolchain tuple of
  [ADR 0003](../adrs/adr-0003-pin-the-e0-toolchain-tuple.md) is unchanged:
  `regorus = "=0.13.0"`, `default-features = false`, features `["ast", "std"]`.
  Only the table it sits in changes (see D2). `toolchain-pins.json`,
  `rust-toolchain.toml`, `tools/`, and `lean/` are not edited. The open
  Dependabot branch for Regorus 0.14.0 is out of scope and must not be merged
  into this work.
- C6. Production admission uses `Engine::get_ast_as_json` only. It must not use
  `regorus::unstable` or the `#[doc(hidden)]` `Engine::get_modules`; those stay
  confined to the test-only inventory under `tests/admission/inventory/`.
- C7. The grammar is a bounded slice, not the end-state contract.
  Profile-neutral layers (span, diagnostic vocabulary, Regorus adapter, closed
  AST decoder) must not mention tenant-write atoms, and the closed decoder must
  continue to decode every AST node kind the pinned frontend produces, not only
  the kinds the profile admits. Profile-specific code lives under one module
  named for the profile. The `Atom` enumeration is not an extension point
  (technical design §6.1 and
  [ADR 0009](../adrs/adr-0009-generalize-pure-rego-after-e0.md), which is still
  `Proposed`; this plan must not foreclose it and does not depend on it).
- C8. Claim separation. Code, tests, diagnostics, and documentation must say
  that admission establishes profile membership only. An `Admitted` value is
  not evidence of a model theorem, of translation correspondence, of runtime
  correspondence, or of tenant isolation in any deployed system.
- C9. No `assume`, `admit`, `#[verifier::external_body]`,
  `external_fn_specification`, or other trusted proof body is introduced. The
  forbidden-construct scan in `scripts/check_verus_controls.py` must keep
  passing over every proof source, old and new.
- C10. Repository limits: every Rust module starts with `//!`; modules stay
  under 400 lines and ordinary functions under 70 (AGENTS.md); Clippy's
  thresholds in `clippy.toml` (70 lines, four arguments, nesting four) and
  Whitaker's cognitive-complexity limit of nine in `dylint.toml` apply to
  production code without the `allow-expect-in-tests` exemption. `unsafe` is
  forbidden. Lint suppressions use a scoped `#[expect(..., reason = "...")]`.
- C11. Authorized dependency change: `regorus` moves from `[dev-dependencies]`
  to `[dependencies]` at the same pin and features. No other dependency is
  added, removed, or changed. `thiserror` is not introduced; errors stay
  hand-written, matching `src/source/` and `src/ir/`.
- C12. No compatibility machinery. The crate is unpublished and pre-1.0, and
  the spike is test-only. Each milestone moves a layer and updates every caller
  in the same change. No alias, facade, deprecated entry point, or second
  implementation is kept to make a milestone look incremental.
- C13. Completed ExecPlans under `docs/execplans/` and the accepted text of
  ADRs 0001 to 0008 are historical. They are read as evidence and not edited,
  except that an accepted ADR may gain an `Amendments` entry pointing at the
  new ADR, following the precedent ADR 0008 set for ADR 0005.
- C14. This plan creates no CLI, no request decoder, no Lean change, no OPA
  invocation, no evidence format, and no exit-code mapping.
- C15. Implementation begins only after the user approves this plan.

## Tolerances (exception triggers)

Comparison base: `561ca1d` (`main` when this plan was written). Counting
commands, run from the repository root:

```bash
git diff --stat --find-renames=50% 561ca1d -- . ':!docs/execplans'
git diff --numstat --find-renames=50% 561ca1d -- 'src' 'tests' 'verus' \
  'scripts' 'Makefile' ':!tests/**/snapshots/**' ':!examples'
git diff --numstat 561ca1d -- 'Cargo.toml' 'Cargo.lock' '.github' '.config'
git diff --numstat 561ca1d -- 'docs' '*.md' ':!docs/execplans'
git diff --name-status --find-renames=50% 561ca1d -- . ':!docs/execplans' \
  | wc -l
```

Classification is whole-file by purpose. Code is `src/`, `tests/` (excluding
`snapshots/` directories, which are generated), `verus/`, `scripts/`, and the
`Makefile`. Configuration is `Cargo.toml`, `Cargo.lock`, `.github/`, and
`.config/`. Documentation is `docs/` and other Markdown outside
`docs/execplans/`. Fixtures under `examples/` and `insta` snapshots are counted
by file only. ExecPlan files, including this one, are excluded from every count.

This work is mostly promotion: about 5,000 lines of spike code move from
`tests/admission/` to `src/frontend/`. A rename that Git detects contributes
only its changed lines. Two measures are therefore enforced: net lines
(additions minus deletions) bound new work, and churn (additions plus
deletions) bounds how much of the moved code is rewritten.

- Code, net: stop above 6,500 net lines overall. Per milestone: `EP-M0` 300,
  `EP-M1` 900, `EP-M2` 1,300, `EP-M3` 1,100, `EP-M4` 900, `EP-M5` 2,300,
  `EP-M6` 200. A milestone may exceed its own figure by up to 10% without
  stopping, provided the overall limit still holds and the overrun is recorded
  in `Decision log`.
- Code, churn: stop above 15,000 lines of additions plus deletions with rename
  detection at 50%. Churn far above the net figure means moved code is being
  rewritten rather than promoted; that is a design signal, not a formatting
  detail.
- Configuration: stop above 150 net lines.
- Documentation: stop above 1,200 net lines, excluding ExecPlans.
- Files: stop above 120 changed non-ExecPlan paths, with a rename counted
  once, or above 20 new files under `examples/`.
- Interface: stop if a public item beyond those in
  `Interfaces and dependencies` is needed, or if any item of `polean::ir`,
  `polean::source`, `polean::bounded`, or `polean::profile` must change.
- Dependencies: stop if any dependency beyond C11 is needed, or if moving
  `regorus` changes the resolved feature set or adds a crate to `Cargo.lock`.
- Architecture: stop if any conjunct of C1 cannot be kept, if a source the
  profile excludes is admitted and cannot be refused by a bounded check, or if
  a refusal cannot be given a span under D6. Technical design §6.1 says to
  block the milestone in that case, not to widen the trust claim.
- Proof: stop if an existing Verus obligation fails after promotion and is not
  restored by path changes alone, if the verified obligation count falls, or if
  a new lemma in this plan cannot be proved after three distinct attempts. Do
  not weaken an `ensures`, strengthen a `requires`, or delete a negative
  control to get a pass.
- Iterations: stop if a focused test or gate still fails after three distinct
  fix attempts.
- Time: stop if one milestone takes more than two working days of effort.
- Ambiguity: stop and present options if two readings of technical design
  §§4.1 or 6.1 would admit or refuse different sources.

Each category is enforced independently. Spare capacity in one does not offset
another. The basis for these figures is in `Context and orientation`, under
"Budget survey".

## Risks

- R1. Production lints reject promoted spike code. The spike was written under
  `allow-expect-in-tests`; `src/` denies `expect_used`, `unwrap_used`,
  `indexing_slicing`, `string_slice`, and `missing_docs_in_private_items`.
  Severity: medium. Likelihood: high. Mitigation: `EP-M0` measures the lint
  delta on a scratch copy before any milestone budget is spent; the churn
  tolerance catches a rewrite.
- R2. Regorus reports parse failures only as an `anyhow` string. A precise
  span may not be recoverable without parsing third-party message text.
  Severity: medium. Likelihood: high. Mitigation: D6 makes span precision
  explicit and permits a whole-source span; `EP-M0` decides whether a
  line-and-column locus can be validated.
- R3. Moving the recognizer kernel breaks the Verus build, the negative
  controls, or the workflow path filters, so a proof silently stops running.
  Severity: high. Likelihood: medium. Mitigation: `EP-M4` changes the kernel's
  path and nothing else, records the obligation count before and after, and
  updates `verus/admission_recognizer.rs`, `scripts/check_verus_controls.py`,
  `.github/workflows/proofs.yml`, and `.github/workflows/toolchain.yml` in the
  same commit.
- R4. The new span lemmas exceed the solver budget or need a decomposition not
  foreseen here. Severity: medium. Likelihood: medium. Mitigation: the lemmas
  are stated over the existing `decomposes_at` predicate and an abstract group
  list, not over the renderer; the Proof tolerance stops the work rather than
  permitting a shortcut.
- R5. The structural atom table and the token table drift from
  `contracts/profile.json`. Severity: high. Likelihood: low. Mitigation: two
  independent contract tests tie each table to the contract, and a third
  asserts the tables agree (D4).
- R6. Linking Regorus into the library enlarges the production dependency
  graph and the audit surface. Severity: medium. Likelihood: certain.
  Mitigation: D2 isolates Regorus in one module; `cargo tree` before and after
  is recorded; `make audit` is run at `EP-M2`.
- R7. Regorus accepts or normalizes something that loses a policy distinction
  not yet in the corpus. Severity: high. Likelihood: low. Mitigation: the
  recognizer accounts for every byte, and the property test `INV-total` runs
  admission on arbitrary bounded UTF-8 with an independent witness as oracle. A
  discovered gap triggers the Architecture tolerance.
- R8. The mutation sweep and the nested-build guard make `make test` slow under
  a contended compiler queue. Severity: low. Likelihood: medium. Mitigation:
  keep the existing nextest groups and timeouts; do not add a nested build.
- R9. Reviewers read "source map" as translation evidence. Severity: medium.
  Likelihood: medium. Mitigation: C8 wording in Rustdoc, the users' guide, and
  the new ADR; the source map is described as diagnostic only.

## Progress

- [x] (2026-12-08 23:40Z) Branch renamed from `session/1adab0fb`; base
  confirmed as `561ca1d`; `origin` has no ref for this branch yet.
- [x] (2026-12-08 23:40Z) Wyvern reconnaissance of `src/`, the 1.2.2 spike,
  the gates, and the design documents completed.
- [x] (2026-12-08) Revision 1 drafted.
- [ ] Community-of-experts review applied.
- [ ] Plan approved by the user.
- [ ] `EP-M0` feasibility probe recorded.
- [ ] `EP-M1` span and diagnostic vocabulary.
- [ ] `EP-M2` Regorus adapter and closed AST decoder promoted.
- [ ] `EP-M3` profile walk with structural atom identity.
- [ ] `EP-M4` recognizer and its proof promoted.
- [ ] `EP-M5` `admit`, the source map, the span lemmas, and spike retirement.
- [ ] `EP-M6` documentation and delivery closure.

## Surprises & discoveries

- Observation: `docs/references.md`, which the task brief lists as a required
  reference, does not exist in the tree at `561ca1d`. Evidence: no file of that
  name under `docs/`; `docs/contents.md` does not list one. Impact: none on the
  design; this plan cites the references in `docs/technical-design.md`
  footnotes instead. The owner may wish to say whether the file is expected.
- Observation: the admission feasibility record §11 proposes that 2.1.2 own an
  exit-code mapping, while the 2.1.1 ExecPlan (D13) and roadmap 2.1.4 assign
  outcomes and exits to the CLI. Evidence:
  `docs/admission-feasibility-record.md` lines 294–310; `docs/roadmap.md` item
  2.1.4. Impact: resolved by D5.
- Observation: `verus/README.md` lists four canonical-encoding negative
  controls; `scripts/check_verus_controls.py` declares eight, and the
  developers' guide says twenty-seven in total. Evidence: Wyvern report on
  `verus/README.md` lines 146–155. Impact: `EP-M6` corrects the README when it
  adds the new controls.
- Observation: the spike's decoder faults carry no span, although roadmap
  2.1.2 requires unknown nodes to "fail closed with byte spans". Evidence:
  `tests/admission/admission/mod.rs`, `Rejection::from_fault` passes `None`.
  Impact: resolved by D6.

## Decision log

- D1. Decision: promote the spike's decision path into `src/frontend/` and
  delete the spike's copy in the same milestones; do not write a second
  implementation and do not keep the spike beside it. Rationale: ADR 0005 and
  the feasibility record say the kernel and its proof are intended for
  promotion and that the conjunction must be carried forward. A rewrite would
  discard 106 corpus entries' worth of evidence and a verified kernel; keeping
  both would be the dual implementation C12 forbids. The spike's throwaway IR,
  text-matched atom table, and `Rejection` are rebuilt, as the record requires.
  Date/Author: 2026-12-08, planning agent.
- D2. Decision: move `regorus` to `[dependencies]` at the unchanged pin, and
  confine every use of it to `src/frontend/regorus.rs`. Rationale: production
  admission cannot run without the frontend. One module keeps the trusted
  third-party boundary reviewable and makes C6 checkable by a text search. The
  rejected option, a separate crate, contradicts `docs/repository-layout.md`,
  which keeps implementation under `src/` until a vertical slice needs more.
  Date/Author: 2026-12-08, planning agent.
- D3. Decision: the adapter input remains the AST JSON, decoded by the closed
  decoder with fixed tag, key, type, and arity tables. Rationale: technical
  design §6.1 names `get_ast_as_json` as the adapter input and says unknown
  serialized variants are errors. The typed `regorus::unstable` AST is hidden
  API. Date/Author: 2026-12-08, planning agent.
- D4. Decision: atom identity is decided by parsed structure and confirmed by
  bytes. The walk matches a comparison against a typed table of operand shapes:
  the operator kind, each operand's node kind, the reference root and field
  path, and the literal's kind and decoded value. The recognizer then requires
  the source bytes to be the canonical spelling. The two tables (operand shapes
  for the walk, byte tokens for the renderer) are separate compiled constants,
  each tied to `contracts/profile.json` by its own contract test. Rationale:
  the roadmap requires mapping "by parsed identity", and technical design §4.1
  says to compare "the parsed token kind and the exact canonical spelling, not
  source substrings and not only the decoded literal value". The spike rendered
  each side to text and compared strings, which is neither. ADR 0005 says the
  renderer reads `contracts/profile.json` "and never from the walker's own
  table"; a library cannot read a repository file at run time, so the
  independence that sentence protects is kept by two tables and three tests
  instead. This refines ADR 0005 and is recorded in the new ADR (D9).
  Date/Author: 2026-12-08, planning agent.
- D5. Decision: the library classifies each rejection with a `Disposition` of
  `Unsupported`, `InvalidInput`, or `ToolError`, using the mapping the
  feasibility record proposes: walk and recognizer rejections are unsupported,
  frontend parse rejections are invalid input, and decoder or serialization
  failures are tool errors. Exit codes and the result JSON are not produced
  here. Rationale: the classification is a fact about the rejection and belongs
  with the closed codes; process exits belong to `check` in roadmap 2.1.4. This
  honours both hand-offs. Date/Author: 2026-12-08, planning agent.
- D6. Decision: every rejection carries a `ByteSpan`, and a `SpanPrecision` of
  `Exact`, `Enclosing`, or `WholeSource` says what the span means. A decoder
  fault reports the innermost enclosing node whose span was already validated,
  or the whole source if none was. A parse failure reports the whole source
  unless `EP-M0` shows a locus can be validated against the source. Rationale:
  the roadmap requires byte spans on unknown nodes, yet an unknown node has, by
  definition, no trustworthy span of its own. Reporting `None` fails the
  requirement; inventing precision would mislead. The rejected option was to
  trust whatever `span` key an undecodable node carries. Date/Author:
  2026-12-08, planning agent.
- D7. Decision: the source map of an admitted policy is computed from the
  recognizer's token offsets, not from Regorus spans. Rationale: the kernel's
  postcondition `decomposes_at` is proved, so spans derived from it inherit a
  stated meaning; Regorus spans are trusted and do not cover comments, `if`, or
  braces. Whether AST spans are also cross-checked at run time is decided by
  `EP-M0`. Date/Author: 2026-12-08, planning agent.
- D8. Decision: use Verus for the promoted kernel and for the new span
  derivation; use exhaustive enumeration, `rstest` tables, `proptest`, and
  fault injection for everything else; do not introduce Kani. Rationale: see
  `Formal verification decision`. Date/Author: 2026-12-08, planning agent.
- D9. Decision: record the production admission design in a new ADR 0010,
  "Promote admission to production with a diagnostic sidecar", and add an
  `Amendments` entry to ADR 0005 pointing at it. Rationale: a new production
  dependency, a public API, a diagnostic contract, and a refinement of ADR 0005
  are substantive and hard to reverse. Acceptance is conversational, by the
  owner, as for earlier ADRs. Date/Author: 2026-12-08, planning agent.
- D10. Decision: `Admitted` has private fields and one constructor, reached
  only through `frontend::admit`. The seam that lets tests replace the frontend
  is `pub(crate)`. Rationale: `Policy::new` is public, so a `Policy` alone says
  nothing about where it came from; `Admitted` is the value that does. A public
  injection point would let any caller mint one from invented AST JSON.
  Date/Author: 2026-12-08, planning agent.

## Outcomes & retrospective

Not yet started. At completion, record what was delivered against the five
observable outcomes, the final sizes against each tolerance, the verified
obligation count before and after, and every discovery reconciled with the
documents in `Conformance basis`.

## Context and orientation

Inspected base: `561ca1d` on `main`. Line numbers below are for that revision;
relocate a symbol with the CodeGraph `codegraph_symbol_search` tool or by
opening the named file.

### What exists in `src/`

The crate is one package, `polean`, edition 2024, unpublished. `src/lib.rs`
declares `pub mod bounded; pub mod ir; pub mod profile; pub mod source;` and a
`STATUS` constant whose value is `"design scaffold"`.

- `src/profile.rs` holds `PROFILE_ID`, `SOURCE_BYTES_MAX` (65,536),
  `INPUT_BYTES_MAX`, `RULES_MAX` (16), `BODY_ATOMS_MIN` (1), and
  `BODY_ATOMS_MAX` (16). `tests/ingestion/contracts.rs` ties them to
  `contracts/profile.json`.
- `src/source/mod.rs` defines `PolicySource(String)`. Its only constructors are
  `from_bytes(Vec<u8>)` and `read_from(impl Read)`. It rejects a source over
  the cap, malformed UTF-8, and a NUL byte, and keeps every other byte exactly.
  Its Rustdoc says admission "consumes this type rather than re-reading the
  stream".
- `src/ir/model/mod.rs` defines `Atom` (six variants, `Copy`, no `Hash` or
  `Ord`), `Rule`, and `Policy` inside a `verus!` block, with
  `Rule::new(Vec<Atom>) -> Result<Rule, RuleError>` and
  `Policy::new(Vec<Rule>) -> Result<Policy, PolicyError>` in
  `src/ir/model/interface.rs`. Order is preserved; duplicates are permitted;
  zero rules is the valid deny-all policy.
- Errors are hand-written enums with `Display` and `std::error::Error`. None
  is `#[non_exhaustive]`. `thiserror` is not a dependency.

`verus!` is a macro from the `vstd` crate, a normal dependency. Under ordinary
Cargo it erases specification and proof items, so the executable code compiles
as plain Rust. Verus is a tool that proves, with the Z3 solver, that such code
meets the `requires` and `ensures` clauses written beside it. A proof root under
`verus/` pulls a production file in with `#[path]`, so the verifier checks the
file that ships.

### What the spike does

`tests/admission/main.rs` is an auto-discovered integration test binary named
`admission`. Its decision path is:

1. `tests/admission/frontend/mod.rs` calls `regorus::Engine::new()`,
   `set_rego_v0(false)`, and `add_policy`; `tests/admission/admission/mod.rs`
   then calls `get_ast_as_json`.
2. `tests/admission/ast/` (about 2,600 lines) is the closed decoder. It turns
   the JSON into a Polean AST with validated spans, and returns a `Fault` with
   an `ast.*` code for an unknown tag, an unknown or missing key, a wrong type,
   a wrong arity, or a bad span.
3. `tests/admission/admission/walk/` (about 520 lines) is the profile walk. It
   checks package, import, default, order, limits, heads, bodies, literal
   kinds, modifiers, and operators, and names each atom by rendering both
   operands to text and looking the string up in a six-entry table.
4. `tests/admission/recognizer/` (about 1,700 lines) renders the canonical
   token sequence for the walk's result and calls
   `kernel::recognize(src, toks, needs_newline) -> Result<Vec<usize>, usize>`.
   `Ok` gives each token's start offset. `Err` gives the offset where
   recognition stopped, which an unverified classifier turns into
   `trivia.metadata`, `trivia.byte`, or `token.mismatch`.

The kernel under `tests/admission/recognizer/kernel/` (925 lines) is written
inside `verus!`. Its contract says that `Ok` implies
`decomposes_at(src, toks, offsets)`: the source is exactly the tokens, in
order, separated by permitted trivia. The proof root is
`verus/admission_recognizer.rs`, with specifications and lemmas in
`verus/admission_spec*.rs` and `verus/admission_lemmas/`.

The spike's vocabulary, in `tests/admission/corpus/manifest.rs`, is a `Stage` of
`Parse`, `Serialize`, `Decode`, `Profile`, or `Recognizer`, and a `ReasonCode`
with 28 variants in six families: `package.*`, `import.*`, and the other
profile-shape codes; `atom.unknown`; the limit codes; `trivia.*` and
`token.mismatch`; `parse.*`; and `ast.*`.

The corpus is `examples/admission/manifest.json`: 106 JSON lines, 21 admitted
and 85 rejected (11 at parse, 66 at the walk, 8 at the recognizer). Expected
outcomes name a stage and a code. They record no spans.

Supporting harnesses stay test-only: `inventory/` walks the typed Regorus AST
to show that all 46 node kinds are observed; `ast_mutations/` generates 79,181
structural mutants of the AST JSON, all of which the decoder refuses;
`compile_fail/` proves the exhaustive matches stop the build when a variant is
unhandled; `properties/` holds four property tests; `observations/` holds two
`insta` snapshots.

### Gates

The Makefile targets, verified at `561ca1d`:

- `make check-fmt` runs `cargo fmt --all -- --check` and `mdtablefix --check`.
- `make typecheck` runs `cargo check --all-targets --all-features` with
  warnings denied.
- `make lint` runs `interrogate`, `lint-whitaker`, `yamllint`, `actionlint`,
  `cargo doc` with warnings denied, and
  `cargo clippy --all-targets --all-features -- -D warnings`.
- `make test` runs a warm-up of the nested-build guard, then
  `cargo nextest run --all-targets --all-features`, then the doctests.
- `make markdownlint` runs `markdownlint-cli2 "**/*.md"`.
- `make verus` runs `verus-proof` over the four proof roots listed in
  `VERUS_PROOF_FILES`, then `verus-controls`, which runs
  `scripts/check_verus_controls.py`. A _negative control_ is a declared edit to
  a proof source that must make verification fail with a named message; it
  shows the proof can fail. There are 27 today. `make verus` needs
  `make install-verus` once, which downloads the pinned release. It is not in
  `make all`; `.github/workflows/proofs.yml` runs it on a path filter.
- `make test-scripts` runs `python3 -m pytest scripts/tests` and needs Python
  3.14.
- `make toolchain-smoke` needs `make tools`, Python 3.14, and the network.
- `make audit` runs `cargo audit`.

Kani, a bounded model checker for Rust, is not configured in this repository:
there is no `tools/kani`, no `cfg(kani)`, and no Makefile target.

Test conventions in use: `rstest` 0.27.0 for fixtures and tables; `rstest-bdd`
0.6.0 with `#[scenario(path = ..., name = ...)]`, a state struct deriving
`ScenarioState` with `Slot<T>` fields, and an `include_str!` of the feature
file so Cargo tracks it; `googletest` 0.14.3 matchers for structural assertions;
`pretty_assertions` 1.4.1 for equality; `insta` 1.49.0 for snapshots, reviewed
with `cargo insta review`; `proptest` 1.12.0 with explicit
`FileFailurePersistence::Direct` regression files.

### Documents and skills to read

- `docs/technical-design.md` §§1, 1.1, 4.1, 6, 6.1, 8, and 10.
- `docs/admission-feasibility-record.md`, all of it; §§7, 11, and 12 most.
- `docs/adrs/adr-0005-…`, `adr-0008-…`, `adr-0003-…`, `adr-0002-…`, and the
  proposed `adr-0009-…`.
- `docs/developers-guide.md`: "The production modules", "The `verus!` kernel
  pattern", "Test placement", "Registering a Verus proof", "Admission spike".
- `docs/context.md` for vocabulary; `docs/repository-layout.md` for ownership.
- `docs/reliable-testing-in-rust-via-dependency-injection.md` for the frontend
  seam; `docs/rust-testing-with-rstest-fixtures.md` for fixtures and tables;
  `docs/rust-doctest-dry-guide.md` for Rustdoc examples;
  `docs/complexity-antipatterns-and-refactoring-strategies.md` when a promoted
  function meets the complexity limit; `docs/scripting-standards.md` for the
  change to `scripts/check_verus_controls.py`;
  `docs/documentation-style-guide.md` for the ADR.
- Skills: `execplans`, `rust-router` (then `rust-errors`,
  `rust-types-and-apis`, `rust-unit-testing`, `rust-state-machines` as each
  applies), `rust-verification`, `verus`, `proptest`, `nextest`,
  `arch-decision-records`, `addressing-whitaker-findings`, `en-gb-oxendict`,
  `codegraph-mcp` for navigation, and `commit-message`. The `kani` skill was
  consulted and its "do not apply" rule is why Kani is not used (D8).

### Budget survey

Two earlier plans are comparable. Roadmap 1.2.2 budgeted 40 files and about
4,000 net lines and finished at 96 files and 14,072 lines, because the corpus,
the mutation sweep, and the proof were under-counted; the overrun was accepted
after the fact. Roadmap 2.1.1 surveyed first, budgeted 8,000 net code lines
with per-milestone figures, and finished near 7,100; its one breach was 5% on
the first milestone, from under-counted named behaviours. The lesson applied
here is to count named behaviours, not files.

Estimate of new work, in net lines: span and diagnostic types with tests, 700;
Regorus adapter and decoder adaptation, 900; structural atom table, walk
adaptation to `Policy`, and their tests, 800; kernel promotion and control
retargeting, 600; pipeline, source map, span lemmas and controls, behaviour
tests, properties, manifest spans, and spike retirement, 1,700; documentation
hooks in code, 100. The sum is 4,800. The 6,500 limit adds 35%, which is the
2.1.1 overrun ratio rounded up. Configuration is two manifest lines, the lock
file, and four path-filter entries. Documentation is one ADR of about 200 lines
and edits to seven live documents.

## Conformance basis

Upstream artefacts, all read at `561ca1d`:

- Terms of reference, `docs/terms-of-reference.md`: `G1` (state exactly which
  source forms the claim covers), `N1` (unsupported legal constructs receive
  explicit rejection, not approximation), `SC6` (unsupported syntax never
  produces a successful verdict), `A2` (the frontend is trusted), and `A5`
  (frontend APIs expose enough syntax for an exact allowlist; met for the
  pinned tuple).
- Technical design, `docs/technical-design.md`: §4.1 (`TD-4.1`), §6.1
  (`TD-6.1`), §8 for outcome names (`TD-8`), §2 row "Rego bytes to Polean IR"
  (`TD-2`), §1.1 for the general direction (`TD-1.1`), and obligation `V8` in
  §10.
- ADR 0005 (accepted, amended by 0008), ADR 0003 (accepted), ADR 0002
  (accepted), ADR 0008 (accepted), ADR 0009 (proposed).
- `contracts/profile.json` (`status: proposed`) and
  `contracts/result.schema.json`, whose diagnostic item has `code`, `message`,
  `source_start_byte`, and `source_end_byte`.
- Roadmap item 2.1.2 in `docs/roadmap.md`.

Requirements derived for this plan:

- `REQ-conjunction`: admission is decode, walk, and recognizer, all required
  (ADR 0005; `TD-6.1`).
- `REQ-identity`: each of the six comparisons maps to its atom by parsed
  structure and canonical spelling (roadmap; `TD-4.1`).
- `REQ-reverse`: reversed operands, and every other logically equivalent
  variant, are unsupported (`TD-4.1`).
- `REQ-metadata`: a metadata annotation is refused, not discarded (`TD-4.1`).
- `REQ-unknown`: an unknown serialized node is an error, never ignored
  (`TD-6.1`).
- `REQ-span`: every failure carries a byte span (roadmap; `TD-6.1`).
- `REQ-sidecar`: spans are separate from the semantic IR and cannot change the
  meaning of a policy (roadmap; `TD-6.1`).
- `REQ-closed`: reason codes are a closed set (ADR 0005; feasibility §11).
- `REQ-complete`: the frontend accounts for the whole module; nothing is
  ignored because it looks unreachable (`TD-4.1`; `TD-6.1`).
- `REQ-general`: profile-neutral layers stay profile-neutral (`TD-1.1`; C7).
- `REQ-claims`: admission is claim 1 only (`TD-2`; ADR 0002; C8).

Gaps between the tree and those requirements:

- `GAP-production`: no admission exists in `src/`.
- `GAP-ir`: the spike produces `Vec<Vec<String>>`, not `Policy`.
- `GAP-identity`: the spike matches atoms by rendered text.
- `GAP-span`: decoder faults and some refusals have no span.
- `GAP-echo`: the spike's `Rejection.detail` is free text.
- `GAP-map`: no source map exists for an admitted policy.
- `GAP-dup`: once production admission exists, the spike duplicates it.

Trace, from requirement through milestone to evidence:

```plaintext
N1, SC6 -> TD-6.1 -> REQ-conjunction -> EP-M5 -> frontend::tests::pipeline::each_stage_fault_rejects
TD-4.1  -> REQ-identity  -> EP-M3 -> frontend::tenant_write::atoms::tests::exactly_six_pairs_map
TD-4.1  -> REQ-reverse   -> EP-M3, EP-M5 -> admission corpus atom/reversed-*.rego; feature "reversed operands"
TD-4.1  -> REQ-metadata  -> EP-M4, EP-M5 -> feature "metadata annotation"; lemma_no_metadata_outside_tokens
TD-6.1  -> REQ-unknown   -> EP-M2 -> ast_mutations sweep; frontend::tests::pipeline::unknown_node_is_a_tool_error
TD-6.1  -> REQ-span      -> EP-M1, EP-M5 -> manifest spans for all rejected entries; INV-total
TD-6.1  -> REQ-sidecar   -> EP-M5 -> properties::trivia_changes_the_map_not_the_policy; L-span-*
ADR0005 -> REQ-closed    -> EP-M1 -> snapshot reason_code_table
TD-6.1  -> REQ-complete  -> EP-M2, EP-M4 -> inventory (46 kinds); lemma_no_hidden_bytes
TD-1.1  -> REQ-general   -> EP-M1, EP-M2 -> tests::layering::neutral_modules_name_no_atom
TD-2    -> REQ-claims    -> EP-M6 -> users-guide, ADR 0010, Rustdoc wording review
```

If a traced item changes, update this block, the milestone, and the evidence
name together, and record the change in `Decision log`.

## Verification plan

Verification is designed with the implementation. The contracts below were
written before the module layout, and the layout in
`Interfaces and dependencies` was chosen so that each obligation falls on one
small unit.

### Abstract model

Let `s` be the source, a finite sequence of bytes of length at most 65,536 that
is valid UTF-8 and contains no NUL. Let `P` be the set of `Policy` values.

`render : P -> (T, N, G)` is the canonical rendering of a policy: `T` is a
sequence of non-empty byte strings called tokens; `N` is a sequence of Booleans
of the same length, true where the gap before the token must contain a line
feed; and `G` is a sequence of _groups_. A group is a pair `(a, b)` of token
indices with `a <= b`, naming the tokens of one source construct: the package
clause, the import, the default rule, each rule, and each atom.

`decomposes_at(s, T, O)` is the existing kernel predicate: `O` gives one start
offset per token, token `j` occupies `s[O[j] .. O[j] + |T[j]|)`, the tokens
appear in order, and every byte between and around them is permitted trivia
with each inter-token gap non-empty.

The span of a group is `span(a, b) = [O[a], O[b] + |T[b]|)`, a half-open byte
range.

`admit : s -> Admitted(p, m) | Rejected(d)` where `p` is a policy, `m` a source
map, and `d` a rejection. The intended meaning is:

- `Admitted(p, m)` only if the AST JSON decodes under the closed tables, the
  walk maps the decoded module to `p`, and the kernel returns offsets `O` with
  `decomposes_at(s, T, O)` for `(T, N, G) = render(p)`; and then `m` is exactly
  the spans of `G` under `O`.
- Otherwise `Rejected(d)`, where `d.span` is a half-open range inside `s`.

A malformed input is not a precondition violation; it is a rejection.
`PolicySource` has already enforced the cap, UTF-8, and NUL rules, so `admit`
is total on its input type.

### Invariants and lemmas

Verus obligations already proved, to be preserved through promotion:

- `K-contract`: the `ensures` of `kernel::recognize`, unchanged.
- `K-no-hidden-bytes`: `lemma_no_hidden_bytes`.
- `K-no-metadata`: `lemma_no_metadata_outside_tokens`, whose premise is that
  no token contains `#`.
- `K-baseline`, `K-canonical-unique`: the baseline witness and uniqueness
  lemmas.

New lemmas, as hypotheses about the proof to be written. Statements may be
refined during `EP-M5`; they may not be weakened below what `REQ-span` and
`REQ-sidecar` need.

- `L-span-bounds`: if `decomposes_at(s, T, O)` and `0 <= a <= b < |T|`, then
  `span(a, b) = [x, y)` satisfies `0 <= x < y <= |s|`.
- `L-span-order`: for groups `(a, b)` and `(c, d)` with `b < c`, the end of
  the first span is strictly less than the start of the second. Sibling
  constructs never overlap or touch.
- `L-span-nesting`: for `c <= a <= b <= d`, `span(a, b)` lies within
  `span(c, d)`. An atom's span lies inside its rule's span.
- `L-span-spells`: `s` restricted to `span(a, b)` decomposes into exactly
  `T[a ..= b]` with offsets shifted by `O[a]`, with no leading or trailing
  trivia. The bytes a diagnostic points at are that construct's canonical
  tokens and the permitted trivia between them, and nothing else.
- `L-spans-exec`: the executable function that computes spans from offsets,
  token lengths, and groups returns `Some(spans)` only when every group is well
  formed, and then each returned pair equals `span(a, b)` and satisfies the
  four lemmas above; it returns `None` for an ill-formed group and never
  overflows.

Invariants established by tests:

- `INV-identity`: over the closed universe `U` of the eleven operand shapes
  the profile mentions, exactly six ordered pairs `(l, r)` map to an atom, the
  map is injective, and no pair `(r, l)` of an admitted `(l, r)` maps.
- `INV-tables`: the operand-shape table and the token table each agree with
  `contracts/profile.json`, and with each other.
- `INV-tokens`: every token in the token table is non-empty, is printable
  ASCII, and contains no `#`. This discharges the kernel's `requires` and the
  premise of `K-no-metadata` for every rendering, because a rendering contains
  only table tokens.
- `INV-layout`: for every policy, `render` yields one rule group per rule and
  one atom group per atom, in order, each atom group inside its rule group.
- `INV-fail-closed`: if any of the frontend, the serializer, the decoder, the
  walk, or the recognizer fails, the result is `Rejected` with that stage.
- `INV-total`: for every `PolicySource`, `admit` returns without panicking; a
  rejection's span satisfies `start <= end <= |s|` on character boundaries; an
  admission's offsets satisfy an independent witness.
- `INV-sidecar`: sources that differ only in permitted trivia yield equal
  `Policy` values and equal canonical bytes.
- `INV-no-echo`: no rendering of a rejection contains a byte sequence taken
  from the source.
- `INV-classifier`: the refusal classifier runs only after the kernel has
  refused and can only choose among recognizer reason codes.
- `INV-disposition`: `Disposition` is a function of `Stage` alone, and every
  `ReasonCode` belongs to exactly one stage family.
- `INV-neutral`: no profile-neutral module names a tenant-write atom.

### Axioms (trusted, not verified here)

- `AXIOM-regorus-parse`: Regorus 0.13.0 parses the source it is given and
  `get_ast_as_json` serializes the tree it parsed. Source: ADR 0003, ADR 0005
  "Trust retained". Boundary: `src/frontend/regorus.rs`.
- `AXIOM-regorus-span`: Regorus span `start` and `end` are byte offsets into
  the source. Source: reading of `lexer.rs` in the pinned crate; not documented
  upstream. Boundary: the decoder's span validation, which checks ordering,
  bounds, and character boundaries. D7 keeps the source map independent of this
  axiom.
- `AXIOM-translation-open`: nothing here shows that Regorus gives the admitted
  tokens the meaning the Polean model gives the IR. That is claim 3. It remains
  open and is stated as open.
- `AXIOM-verus`: the pinned Verus release, Z3, and `vstd` are sound for the
  constructs used. Source: ADR 0008.
- `AXIOM-std`: `core` and `alloc` behave as documented.

The decoder, walk, renderer, layout, classifier, and pipeline are repository
code and are tested, not assumed. The renderer and the walk are trusted in the
sense ADR 0005 states: tested, not proved.

### Methods per obligation

- Obligation: `K-contract`, `K-no-hidden-bytes`, `K-no-metadata`,
  `K-baseline`, `K-canonical-unique`. Method: existing Verus proof, re-run at
  the new path. Rationale: the property is over sources of any length; it is
  already proved. Domain: all byte sequences and token lists meeting the
  `requires`. Artefact: `verus/admission_recognizer.rs` and its lemma files,
  with `#[path]` pointing at `src/frontend/recognizer/kernel/mod.rs`. Evidence:
  `make verus` reports the same number of verified obligations for this root
  before and after `EP-M4`, with zero errors, and all five admission controls
  still fail for their named reasons. Non-vacuity: `K-baseline` is an inhabited
  instance; the existing controls are the mutations.
- Obligation: `L-span-bounds`, `L-span-order`, `L-span-nesting`,
  `L-span-spells`, `L-spans-exec`. Method: Verus proof over the executable span
  function. Rationale: the claim must hold for every source and policy, it
  builds directly on a proved predicate, and the function is small and pure. A
  property test would sample it; the roadmap's "with byte spans" is a contract
  every later diagnostic relies on. Domain: any `s`, `T`, `O` with
  `decomposes_at`, any group list. Artefact: `src/frontend/recognizer/spans.rs`
  inside `verus!`; lemmas in `verus/admission_spans.rs`, registered under the
  existing admission root. Evidence: red, the lemmas are stated and
  `make verus` reports them unproved; green, `make verus` verifies them with no
  `assume` or `admit`. Non-vacuity: a witness lemma instantiates the spans of
  the baseline source from `K-baseline` and asserts the concrete package span,
  so the antecedent is inhabited. Three new negative controls must fail:
  dropping `+ |T[b]|` from the end offset, replacing the well-formedness check
  `a <= b` with `true`, and returning the group's start for both ends.
- Obligation: `INV-identity`.
  Method: exhaustive enumeration in one `rstest`-driven test. Rationale: the
  domain is 121 ordered pairs; enumeration is complete and needs no solver.
  This is the evidence a bounded model checker would give. Domain: `U x U`, with
  `U` built by the test from the AST node kinds, not from the table under
  test. Artefact: `src/frontend/tenant_write/atoms_tests.rs`. Evidence: the
  test names the six expected pairs literally and asserts that the other 115
  map to `None`. Non-vacuity: seeded fault, making the lookup symmetric; the
  test must fail on the six reversed pairs. Revert after observing the failure.
- Obligation: `INV-tables`, `INV-tokens`.
  Method: contract tests reading `contracts/profile.json`. Domain: the six
  atoms and the fixed header tokens. Artefact: `tests/admission/contracts.rs`.
  Evidence: each atom text in the contract, split by the test's own whitespace
  rule, equals the token table's entry; the operand-shape table rendered by the
  test equals the same text. Non-vacuity: seeded fault, changing `"write"` to
  `"read"` in one table; both the contract test and the agreement test must
  fail.
- Obligation: `INV-layout`, `INV-sidecar`, `INV-total`, `INV-no-echo`.
  Method: `proptest`. Rationale: each ranges over generated policies or
  sources. Domain: for layout and sidecar, the existing generator in
  `tests/admission/properties/case.rs` (0 to 16 rules, 1 to 16 atoms, six gap
  kinds); for totality and no-echo, arbitrary UTF-8 up to 512 bytes mixed with
  mutated canonical sources. Report the proportion of generated cases that are
  admitted, rejected at each stage, and at each precision; fail the test if any
  class is empty. Artefact: `tests/admission/properties/`. Oracle:
  `recognizer::witness::confirm`, which shares no control flow with the kernel;
  for sidecar, policy equality and canonical-byte equality against the policy
  the generator started from. Evidence: red before `admit` exists; green after.
  Regression files are committed under `tests/admission/properties/` with
  `FileFailurePersistence::Direct`. Non-vacuity: the existing swapped-renderer
  fault must still be refused; a seeded fault that copies a source byte into a
  message must fail no-echo.
- Obligation: `INV-fail-closed`, `INV-classifier`.
  Method: fault injection through the `pub(crate)` frontend seam, in unit tests
  inside the crate. Domain: one injected failure per stage, on the baseline
  source. Artefact: `src/frontend/tests/pipeline.rs`. Evidence: five cases,
  each asserting the stage, the disposition, and that no `Admitted` is
  produced. Non-vacuity: the same harness admits the baseline with no fault
  injected.
- Obligation: `INV-disposition`, `REQ-closed`.
  Method: one `insta` snapshot of the full table of code, stage, disposition,
  and message, plus an exhaustive match the compiler checks. Artefact:
  `src/frontend/snapshots/` beside `diagnostic_tests.rs`. Non-vacuity: adding a
  variant without a table row fails to compile.
- Obligation: `INV-neutral`, C6.
  Method: a test that reads the neutral modules' sources and searches for the
  atom names and for `regorus::unstable`. Artefact:
  `tests/admission/layering.rs`. Non-vacuity: the same search finds the names
  in the profile module.

### Formal verification decision

Verus is warranted in two places. The recognizer kernel is already verified,
and promotion must not lose that. The span derivation is new contractual logic
with a universal claim, a pure kernel, and a proved premise to build on; its
correctness is what "fail closed with byte spans" and "explain a failed claim"
rest on.

Verus is not warranted for the rest. The atom mapping is a six-row table over a
121-pair domain, which enumeration covers completely. The token invariants are
finite. The decoder is table-driven control flow whose risk is an omitted case,
which the 46-kind inventory, the compile-fail guard, and the mutation sweep
address better than a specification that would restate the tables. The walk and
renderer are trusted by ADR 0005 and tested. Diagnostic formatting, the
adapter, and the pipeline are plumbing.

Kani is not introduced. Its natural target here, the atom table, is fully
enumerable by an ordinary test, and the span property is unbounded, which is
Verus's domain. Adding a second prover toolchain, pins, and a CI lane for no
additional guarantee would be disproportionate. `proptest` covers the remaining
ranges.

Proofs do not replace tests. The Verus results are about byte decomposition and
span arithmetic. They say nothing about whether the walk chose the right atom,
whether the renderer chose the right tokens, or whether Regorus parsed
correctly; the corpus, the properties, and the behaviour tests cover those
through the public function.

### Suggested BDD features

Proposed file: `tests/admission/features/policy_admission.feature`, bound in
`tests/admission/bdd.rs` with `rstest-bdd`. It replaces
`admission_feasibility.feature`, whose three scenarios are carried over.

```gherkin
Feature: Admission of polean.tenant-write.v0 sources

  Admission decides profile membership only. It proves no requirement and
  says nothing about translation or any runtime.

  Scenario: The baseline is admitted with its committed IR
    Given the baseline tenant-write source
    When the library admits it
    Then the policy equals examples/tenant-write/policy.json
    And the source map has one rule entry per rule and one span per atom

  Scenario: The weakened administrator rule is admitted
    Given the cross-tenant-admin mutation source
    When the library admits it
    Then the policy equals its committed policy.json
    And the first rule has no same_tenant atom

  Scenario Outline: Each comparison maps to its atom
    Given a one-rule source whose only comparison is <comparison>
    When the library admits it
    Then the only atom is <atom>
    And the atom span covers exactly <comparison>

  Scenario Outline: Reversed operands are unsupported
    Given a one-rule source whose only comparison is <reversed>
    When the library admits it
    Then it is rejected at the profile stage with code atom.unknown
    And the disposition is unsupported
    And the span covers exactly <reversed>

  Scenario: A metadata annotation is refused although the frontend drops it
    Given the baseline source preceded by a METADATA comment block
    When the library admits it
    Then it is rejected at the recognizer stage with code trivia.metadata
    And the span starts at the comment's first byte

  Scenario: An unsupported construct in an unreachable rule is refused
    Given the baseline source followed by a rule that uses not
    When the library admits it
    Then it is rejected at the profile stage with code literal.kind
    And the span lies inside the added rule

  Scenario: A syntax error is invalid input, not unsupported
    Given a source that is not Rego
    When the library admits it
    Then it is rejected at the parse stage
    And the disposition is invalid input

  Scenario: Spacing changes the source map and not the policy
    Given the baseline source and a copy with extra blank lines and comments
    When the library admits both
    Then the two policies and their canonical bytes are equal
    And the two source maps differ
```

The unknown-node case cannot be written against the public function, because
the real frontend never emits an unknown node. It is covered by the in-crate
pipeline test and by the mutation sweep, and is stated here so the gap in the
feature file is deliberate.

## Out of scope

- The `check` command, configuration, exit codes, and result JSON (2.1.4).
- The request decoder (2.1.3).
- Lean semantics, the finite checker, and fixed-data proof jobs (2.2.x).
- OPA or Regorus evaluation, replay, and the divergences recorded in the
  feasibility record §7 (2.3.2), and hostile-source coverage (4.2.3).
- Evidence binding and source digests (4.1).
- The Rego printer and `import(render(p)) = p` (technical design §7, `V9`).
- Any proof of translation correspondence (claim 3) or runtime correspondence
  (claim 4).
- The compositional IR and general pure Rego of technical design §5.1 and
  ADR 0009. This plan keeps their path open (C7) and builds none of it.
- A Regorus upgrade, and any change to a toolchain pin.
- Rewriting the 1.2.2 corpus. Entries gain expected spans; none is removed,
  and an entry's expected stage and code change only with a recorded decision.
- Completed roadmap items 1.2.2 and 2.1.1. Their evidence is reused, not
  repeated.

## What the owner alone must decide or run

1. Approve or revise this plan. Expected result: an explicit instruction to
   implement, or requested changes. Nothing is implemented before that.
2. Accept ADR 0010 when `EP-M6` presents it, in conversation, as for earlier
   ADRs. It asks for four decisions: Regorus as a production dependency (D2);
   two compiled tables with contract tests in place of a run-time read of
   `contracts/profile.json` (D4); the `Disposition` mapping without exits (D5);
   and span precision, including whole-source spans (D6).
3. Say whether `docs/references.md` is expected to exist.
4. Decide, under roadmap 2.1.4 and not here, whether
   `contracts/result.schema.json` should state that `source_end_byte` is
   exclusive. This plan fixes half-open spans in the library and leaves the
   contract untouched (C2).
5. Merge the pull request. The agent does not merge without authorization.

No step needs a human at a keyboard. `make verus` needs the pinned release,
installed once with `make install-verus`, which uses the network; the
`scrutineer` agent can run both.

## Plan of work

Each milestone follows Red-Green-Refactor: write the smallest test that states
the missing behaviour, run it and see it fail for the stated reason, make the
smallest change that passes it, then tidy with the focused test and gates
green. Commit after each milestone, and after each coherent step inside one,
with every gate that applies run first.

### `EP-M0` feasibility probe (prototype, not kept)

Purpose: settle three named uncertainties before budgets are spent. The probe
is a scratch test module, `tests/admission/probe_2_1_2.rs`, declared in
`tests/admission/main.rs`. It is deleted at the end of the milestone; only its
transcript, in `Artefacts and notes`, is kept. It changes nothing under `src/`.

- Q1 (R2, D6). For each of the 11 parse-rejected corpus entries, print whether
  the Regorus error text has a `--> file:line:col` line, and whether that line
  and column name a position inside the source. Decision: if all 11 do and the
  position converts to a byte offset on a character boundary, parse rejections
  use `Enclosing` precision with a one-character span and fall back to
  `WholeSource` when validation fails; otherwise they always use `WholeSource`.
  No other part of the message is ever read or kept.
- Q2 (D7). For each of the 21 admitted entries, compare the decoded AST span
  of every comparison with the span derived from recognizer offsets. Decision:
  if they agree on all, add the comparison as a run-time cross-check that
  rejects with `ast.source_mismatch`; if they differ, keep them independent,
  record why, and assert nothing at run time.
- Q3 (R1, R6). On a scratch copy outside the worktree's tracked files, move
  `regorus` to `[dependencies]` and record the `cargo tree -e features` and
  `Cargo.lock` differences. Copy `tests/admission/ast/` and
  `tests/admission/recognizer/kernel/` under `src/` and record the count of
  Clippy and Whitaker findings by lint. Decision: go if the lock file gains no
  crate and the findings can be cleared within the churn tolerance; otherwise
  stop and escalate with the measurements.

Acceptance: the three answers and their transcripts are in this plan, the probe
file is gone, and `git status` shows only this plan changed.

### `EP-M1` span and diagnostic vocabulary

Requirements: `REQ-span`, `REQ-closed`, `REQ-general`; gaps `GAP-span`,
`GAP-echo`. Decisions D5, D6.

Add `pub mod frontend;` to `src/lib.rs` and create `src/frontend/mod.rs`,
`src/frontend/span.rs`, and `src/frontend/diagnostic.rs`, with the types in
`Interfaces and dependencies`. Move the `Stage` and `ReasonCode` vocabulary from
`tests/admission/corpus/manifest.rs` into `diagnostic.rs`, keeping every wire
name, and re-point the manifest loader at the production types in the same
commit.

Red: unit tests in `src/frontend/span_tests.rs` and
`src/frontend/diagnostic_tests.rs` for span construction (ordered, bounded, on
character boundaries, refusing a range that splits a character), for the
wire-name bijection over all codes, for `INV-disposition`, and the snapshot
`reason_code_table`. They fail to compile because the module does not exist.
Green: the types. Refactor: Rustdoc with one example on `Rejection`.

The spike still compiles: it converts its own results into the production
`Stage` and `ReasonCode`. Its `Rejection` type remains until `EP-M5`.

### `EP-M2` Regorus adapter and closed AST decoder promoted

Requirements: `REQ-unknown`, `REQ-complete`, `REQ-general`; gap
`GAP-production`. Decisions D2, D3.

Move `regorus` to `[dependencies]` in `Cargo.toml`. Create
`src/frontend/regorus.rs` holding the only calls into the crate, and the
`pub(crate)` trait `AstProvider` with its production implementation. Move
`tests/admission/ast/` to `src/frontend/ast/` with `git mv`, excluding
`count.rs` and `expr_variants.rs`, which serve the test-only inventory and stay
in `tests/admission/`. Make decoder faults carry the innermost validated
enclosing span. Re-point `tests/admission/admission/`, `ast_mutations/`,
`inventory/`, and `compile_fail/` at `polean::frontend::ast`, and update the
protected path in `compile_fail/mod.rs`.

Red: a unit test that a decoder fault inside the first rule body reports that
rule's span with `Enclosing` precision, and one that a fault at module level
reports the whole source. Both fail, because faults carry no span. The mutation
sweep is extended to assert a span on every mutant. Green: thread the enclosing
span through the decoder. Refactor: clear the production lint findings measured
in Q3 without changing a table.

Run `make audit` and record the `cargo tree` difference.

### `EP-M3` profile walk with structural atom identity

Requirements: `REQ-identity`, `REQ-reverse`, `REQ-complete`; gaps `GAP-ir`,
`GAP-identity`. Decision D4.

Create `src/frontend/tenant_write/` with `mod.rs`, `walk.rs`, `body.rs`, and
`atoms.rs`. Move the walk from `tests/admission/admission/walk/`. Replace the
string table and `atom_name` with the typed operand-shape table and a lookup
returning `Option<Atom>`. Make the walk return `Policy`, built with `Rule::new`
and `Policy::new`, and a rejection carrying the span of the offending construct
with `Exact` precision.

Red: `exactly_six_pairs_map` (`INV-identity`) fails because the lookup does not
exist; a table test over the six tenant-write mutation sources fails because
the walk returns strings. Add five corpus fixtures so that each of the six
atoms has a reversed-operand entry, with manifest lines expecting
`atom.unknown`. Green: the table and the `Policy` result. Refactor: delete the
text renderer `text()` if nothing else uses it.

Seeded fault for non-vacuity: make the lookup try both operand orders, observe
the six reversed fixtures and the enumeration test fail, and revert.

### `EP-M4` recognizer and its proof promoted

Requirements: `REQ-metadata`, `REQ-complete`, `REQ-conjunction`. Risk R3.

Record the verified-obligation count for `verus/admission_recognizer.rs` from
`make verus` on the unmodified tree. Move `tests/admission/recognizer/` to
`src/frontend/recognizer/` with `git mv`: the kernel unchanged, `render.rs`
re-based on `&Policy` and the compiled token table, `witness.rs`, `lexer.rs`,
and the classifier. `faults.rs` and `tests.rs` stay as crate tests. Update the
`#[path]` in `verus/admission_recognizer.rs`, the tree path in
`scripts/check_verus_controls.py`, and the path filters in
`.github/workflows/proofs.yml` and `.github/workflows/toolchain.yml` from
`tests/admission/recognizer/kernel/**` to `src/frontend/recognizer/kernel/**`.

Red: `tests/admission/contracts.rs` for `INV-tables` and `INV-tokens` fails
because the token table does not exist; `make verus` fails because the proof
root's path is stale. Green: the table and the path updates. Refactor: none to
the kernel. Any kernel edit beyond `use` paths is a Proof-tolerance stop.

Acceptance includes `make verus` with the same obligation count and all 27
controls failing as declared, and `make test-scripts`.

### `EP-M5` `admit`, the source map, the span lemmas, and spike retirement

Requirements: `REQ-conjunction`, `REQ-span`, `REQ-sidecar`; gaps `GAP-map`,
`GAP-dup`, and the rest of `GAP-span`. Decisions D7, D10.

1. State `L-span-bounds`, `L-span-order`, `L-span-nesting`, `L-span-spells`,
   and `L-spans-exec` in `verus/admission_spans.rs` and write the executable
   span function in `src/frontend/recognizer/spans.rs`. Red: `make verus`
   reports the new obligations unproved. Green: prove them. Add the three
   negative controls and the baseline witness.
2. Add `src/frontend/source_map.rs` and the layout that turns a `Policy` into
   groups. Red: `INV-layout` property. Green: the layout.
3. Add `frontend::admit` and `pub(crate) fn admit_with`. Red: the pipeline
   fault-injection tests and the new feature file. Green: the pipeline.
4. Retire the spike's decision path: delete
   `tests/admission/admission/` and `tests/admission/frontend/`; re-point
   `corpus/`, `bdd.rs`, `properties/`, and `observations/` at
   `polean::frontend::admit`. Replace `admission_feasibility.feature` with
   `policy_admission.feature`.
5. Add an expected `span` and `precision` to every rejected manifest entry and
   assert them. Add `INV-total`, `INV-sidecar`, and `INV-no-echo` properties
   and the layering test. Snapshot the baseline source map.

The manifest's 85 expected spans are recorded from the first green run and then
reviewed by hand against each fixture before commit; a span is not accepted
because the code produced it.

### `EP-M6` documentation and delivery closure

Write ADR 0010 at
`docs/adrs/adr-0010-promote-admission-to-production-with-a-diagnostic-sidecar.md`
and add the `Amendments` entry to ADR 0005. Update:

- `docs/technical-design.md` §6 (the implemented-modules paragraph), §6.1 (the
  production design, structural identity, span precision, and that proof
  obligations fixed the source map's derivation from token offsets), and §4.1
  only where it says the spike decides admission.
- `docs/users-guide.md` "Available today": what `admit` does, what a rejection
  contains, and that admission is not a proof.
- `docs/developers-guide.md`: the production-modules table; a section
  replacing "Admission spike" that covers the frontend's layers, the re-use
  rule (the neutral layers are the shared abstraction for later profiles; a new
  profile adds a sibling of `tenant_write` and must not re-parse or re-decode),
  the two-table rule, and a proof inventory naming what each admission proof
  covers and does not cover.
- `docs/repository-layout.md`, `docs/context.md` ("Admitted policy", "Source
  map", "Rejection"), `docs/contents.md` (the new ADR, and the stale ADR 0007
  status note), `verus/README.md` (the control list), and the `src/lib.rs`
  crate documentation and `STATUS`.
- `docs/admission-feasibility-record.md`: one closing note that 2.1.2 has
  promoted the design, with a link; the record itself is not rewritten.

Search for stale claims with the CodeGraph documentation search and a text
search for "spike", "test-only", and "2.1.2" across live documents, excluding
`docs/execplans/`. Run every gate. Reconcile `Conformance basis`. Tick the
roadmap checkbox and add its `Recorded:` note only now.

## Milestones and plateaus

- `EP-M0`. Outcome: three uncertainties answered; tree unchanged apart from
  this plan. Requirements: none discharged. Evidence: transcripts. Conformance:
  no design change; no dependency change. Recovery: delete the probe file.
  Remaining: everything. Compatibility: none.
- `EP-M1`. Outcome: the crate exports span and diagnostic types; the spike
  uses them. Requirements: `REQ-closed`, part of `REQ-span`. Evidence:
  `reason_code_table` snapshot; span unit tests. Conformance: wire names
  unchanged; no atom named in a neutral module; no new dependency; no trust
  boundary moved. Recovery: revert the milestone commit. Remaining: admission
  still test-only. Compatibility: none.
- `EP-M2`. Outcome: the crate links Regorus and owns the closed decoder; every
  decoder fault has a span. Requirements: `REQ-unknown`, `REQ-complete` (decode
  half). Evidence: mutation sweep with spans; 46-kind inventory; compile-fail
  guard. Conformance: tuple unchanged; Regorus used in one module; decoder
  tables unchanged. Recovery: revert; the lock file returns to its prior state.
  Remaining: walk, recognizer, pipeline. Compatibility: none.
- `EP-M3`. Outcome: the production walk maps a decoded module to `Policy` by
  structure. Requirements: `REQ-identity`, `REQ-reverse`. Evidence:
  `exactly_six_pairs_map`; six reversed fixtures; six mutation sources equal
  their `policy.json`. Conformance: no atom added; IR unchanged. Recovery:
  revert. Remaining: recognizer, pipeline. Compatibility: none.
- `EP-M4`. Outcome: the verified kernel ships in the crate; proofs and
  controls run against the shipped file. Requirements: `REQ-metadata`,
  `REQ-complete` (bytes half). Evidence: `make verus` count unchanged; 27
  controls; contract tests. Conformance: kernel text unchanged; path filters
  updated. Recovery: revert; the proof root points back at the test tree.
  Remaining: pipeline, source map. Compatibility: none.
- `EP-M5`. Outcome: `frontend::admit` is the only admission implementation and
  returns a source map. Requirements: `REQ-conjunction`, `REQ-span`,
  `REQ-sidecar`. Evidence: feature file; corpus with spans; span lemmas and
  three controls; four properties. Conformance: IR unchanged; `Admitted` has
  one constructor; no public seam. Recovery: revert; the spike returns.
  Remaining: documentation. Compatibility: none.
- `EP-M6`. Outcome: documents, ADR, and roadmap agree with the code.
  Requirements: `REQ-claims`. Evidence: all gates; ADR accepted by the owner.
  Recovery: revert the documentation commit. Remaining: none. Compatibility:
  none.

No milestone keeps an old interface for the benefit of another. The answer to
"compatible with whom?" is nobody: the crate is unpublished and the spike is
test code.

## Concrete steps

Working directory: the repository root. Run gates one at a time, in this order,
with `pipefail` set so a failing gate cannot look green through `tee`.

```bash
set -o pipefail
B=$(git branch --show-current)
make check-fmt    2>&1 | tee "/tmp/check-fmt-polean-$B.out"
make typecheck    2>&1 | tee "/tmp/typecheck-polean-$B.out"
make lint         2>&1 | tee "/tmp/lint-polean-$B.out"
make test         2>&1 | tee "/tmp/test-polean-$B.out"
make markdownlint 2>&1 | tee "/tmp/markdownlint-polean-$B.out"
```

Run `make typecheck` before `make lint` on a fresh target directory; the
reverse order has previously left a cache marker that broke the type check.
Prefer delegating full gate runs to the `scrutineer` agent, which returns each
exit code and log path.

Additional gates by milestone:

```bash
make audit        2>&1 | tee "/tmp/audit-polean-$B.out"         # EP-M2
make verus        2>&1 | tee "/tmp/verus-polean-$B.out"         # EP-M4, EP-M5
make test-scripts 2>&1 | tee "/tmp/test-scripts-polean-$B.out"  # EP-M4, EP-M5
make design-check 2>&1 | tee "/tmp/design-check-polean-$B.out"  # EP-M6
```

`make toolchain-smoke` is run once at `EP-M2`, because `Cargo.toml` changes and
`.github/workflows/toolchain.yml` will run it. It needs `make tools`, Python
3.14, and the network; if the host lacks them, record that and rely on the
workflow, naming the run.

Focused commands:

```plaintext
EP-M1 red:   cargo nextest run --all-features --lib -E 'test(frontend::)'
             -> error[E0583]: file not found for module `frontend`
EP-M1 green: same command -> all frontend:: tests pass
EP-M3 red:   cargo nextest run --all-features --lib -E 'test(exactly_six_pairs_map)'
             -> fails to compile: no function `atom_for`
EP-M3 green: same command -> 1 passed
EP-M4 red:   make verus -> prover-tools reports the proof file's module path missing
EP-M4 green: make verus -> same verified count as the recorded baseline, 0 errors;
             verus-controls: 27 of 27 controls failed as declared
EP-M5 red:   cargo nextest run --all-features --test admission -E 'test(bdd::)'
             -> fails to compile: no function `admit` in `polean::frontend`
EP-M5 green: same command -> every scenario passes
             make verus -> baseline count plus the new span obligations;
             30 of 30 controls failed as declared
```

Record the actual counts here as each is observed; do not copy the expected
text as evidence.

## Validation and acceptance

Done means all of the following, each observed and recorded with its command,
exit code, and log path:

- Tests: `make test` passes. The `admission` binary's corpus test reports 111
  entries (106 existing and five new reversed-operand fixtures), each matching
  its expected outcome, stage, code, span, and precision. The six tenant-write
  sources are admitted with their committed IR. The new feature's scenarios
  failed before `EP-M5` and pass after.
- Verification: `make verus` passes with zero errors; the admission root's
  obligation count is the recorded baseline plus the new span obligations;
  every negative control fails as declared; the forbidden-construct scan passes.
  `INV-identity` enumerates 121 pairs. Each property reports non-empty
  classes. Each seeded fault was observed to fail and was reverted.
- Lint and type check: `make check-fmt`, `make typecheck`, `make lint`
  (including Whitaker), and `make markdownlint` pass.
- Security: `make audit` passes or its findings are recorded and unchanged
  from the base. No diagnostic contains source text (`INV-no-echo`).
- Performance: no threshold is set. Record the wall time of admitting the
  baseline and of `make test`, so a later regression has a reference.
- Conformance: at each milestone, the checks in `Milestones and plateaus` are
  recorded in `Progress`. A needed departure from ADR 0005 or technical design
  §§4.1 or 6.1 beyond D4 to D7 sets the status to `BLOCKED`.

## Idempotence and recovery

Every step can be repeated. `git mv` steps are re-runnable after a
`git restore` of the milestone. `cargo insta review` is interactive; in an
agent session use `cargo insta test --review` only to inspect, and accept a
snapshot by committing the reviewed `.snap` file. A seeded fault is made in the
working tree, observed, and reverted with `git restore`; confirm with
`git status` that nothing remains, and delete any `proptest` regression line
the fault produced.

Rollback is by milestone: each is one or more commits that revert cleanly,
because no milestone leaves a caller on an interface a later one removes. If
`EP-M4` must be reverted, revert the workflow path filters with it, or the
proof job stops watching the kernel.

If `/tmp` or the disk fills, stop and tell the user. Do not kill other agents'
processes. A build waiting for a compile slot is not hung.

## Artefacts and notes

Reconnaissance observations at `561ca1d`, obtained while planning:

```plaintext
git ls-remote --heads origin: no ref for
  2-1-2-regorus-admission-with-diagnostic-source-maps (tracking not yet set)
Cargo.toml: regorus is a dev-dependency; src/ contains no reference to it
examples/admission/manifest.json: 106 lines; 21 admitted, 85 rejected
contracts/result.schema.json diagnostics item: code, message,
  source_start_byte, source_end_byte (integer >= 0 or null)
regorus-0.13.0 src/lexer.rs: error text is
  "\n--> {file}:{line}:{col}\n ... {kind}: {msg}" and quotes the source line
```

The last line is why C4 forbids keeping any part of a Regorus message.

Prior art for the span convention: SARIF 2.1.0 §3.30.3 describes a binary
region by a zero-based `byteOffset` and a `byteLength`, which is the same
half-open byte range this plan uses, and `rustc` spans are half-open byte
ranges. Half-open ranges represent an empty span at end of input without a
special case.

`EP-M0` transcripts, red and green evidence, seeded-fault observations, and
measured sizes are added here as they are obtained.

## Interfaces and dependencies

Dependencies:
`regorus = { version = "=0.13.0", default-features = false,
features = ["ast", "std"] }`
under `[dependencies]`. No other change.

Module ownership and re-use policy:

- `polean::frontend::span` and `polean::frontend::diagnostic` are
  profile-neutral and are the shared vocabulary for every later frontend and for
  `check`. Callers must not define a second span or reason-code type.
- `polean::frontend::regorus` is the only module that names the `regorus`
  crate. It is private.
- `polean::frontend::ast` is the closed, profile-neutral Polean AST and its
  decoder. A later profile reuses it; it must not decode the JSON again.
- `polean::frontend::tenant_write` owns everything that mentions an atom.
- `polean::frontend::recognizer` owns the verified kernel, the renderer, the
  witness, the classifier, and the span function. The kernel is generic over
  tokens and knows no profile.

Public surface at the end of `EP-M5`:

```rust
// src/frontend/span.rs
/// A half-open byte range `[start, end)` into one policy source.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ByteSpan { /* private: start: u32, end: u32 */ }

impl ByteSpan {
    pub const fn start(self) -> u32;
    pub const fn end(self) -> u32;
    pub const fn is_empty(self) -> bool;
}

/// What a rejection's span denotes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanPrecision { Exact, Enclosing, WholeSource }

// src/frontend/diagnostic.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage { Parse, Serialize, Decode, Profile, Recognizer }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition { Unsupported, InvalidInput, ToolError }

/// The closed reason codes; 28 variants carried from the spike unchanged.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ReasonCode { /* PackageShape, ..., AstSerialize */ }

impl ReasonCode {
    pub const ALL: [Self; 28];
    pub const fn as_wire(self) -> &'static str;
    pub const fn stage(self) -> Stage;
    pub const fn message(self) -> &'static str;
}

impl Stage {
    pub const fn as_wire(self) -> &'static str;
    pub const fn disposition(self) -> Disposition;
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Rejection { /* private */ }

impl Rejection {
    pub const fn code(&self) -> ReasonCode;
    pub const fn stage(&self) -> Stage;
    pub const fn disposition(&self) -> Disposition;
    pub const fn span(&self) -> ByteSpan;
    pub const fn precision(&self) -> SpanPrecision;
}
// Display prints the wire code, the span, and the static message only.
// std::error::Error is implemented with no source.

// src/frontend/source_map.rs
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleMap { /* private */ }
impl RuleMap {
    pub const fn span(&self) -> ByteSpan;
    pub fn atoms(&self) -> &[ByteSpan];
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SourceMap { /* private */ }
impl SourceMap {
    pub const fn package(&self) -> ByteSpan;
    pub const fn import(&self) -> ByteSpan;
    pub const fn default_rule(&self) -> ByteSpan;
    pub fn rules(&self) -> &[RuleMap];
}

// src/frontend/mod.rs
/// A policy the frontend admitted, with its diagnostic sidecar.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Admitted { /* private: policy, source_map */ }
impl Admitted {
    pub const fn policy(&self) -> &Policy;
    pub const fn source_map(&self) -> &SourceMap;
    pub fn into_parts(self) -> (Policy, SourceMap);
}

/// Decide whether `source` belongs to `polean.tenant-write.v0`.
pub fn admit(source: &PolicySource) -> Result<Admitted, Rejection>;
```

`ReasonCode` is deliberately not `#[non_exhaustive]`, matching the crate's
other error types: adding a code is a contract change a caller should have to
handle. `SourceMap` indexes align with `Policy::rules()` and `Rule::atoms()` by
position; neither type refers to the other. `polean::frontend::ast` is public
for the test-only inventory, sweep, and guard, and is documented as an adapter
type, not a stable interface.

Crate-internal seam, following
`docs/reliable-testing-in-rust-via-dependency-injection.md`:

```rust
// src/frontend/regorus.rs
pub(crate) enum FrontendFault { Parse(ParseLocus), Number(ParseLocus), Serialize }
pub(crate) trait AstProvider {
    fn ast_json(&self, source: &PolicySource) -> Result<String, FrontendFault>;
}
pub(crate) struct Pinned; // the Regorus 0.13.0 implementation

// src/frontend/mod.rs
pub(crate) fn admit_with(
    provider: &impl AstProvider,
    source: &PolicySource,
) -> Result<Admitted, Rejection>;
```

Verified span function, inside `verus!`:

```rust
// src/frontend/recognizer/spans.rs
pub struct Group { pub first: usize, pub last: usize }

pub fn spans(offsets: &[usize], lens: &[usize], groups: &[Group])
    -> (r: Option<Vec<(usize, usize)>>)
    // requires: none beyond slice validity.
    // ensures: on Some, one pair per group, each equal to the specification
    // span and satisfying L-span-bounds whenever the caller's offsets satisfy
    // decomposes_at; on None, some group was ill formed.
```

The pipeline treats `None` as an internal inconsistency and rejects with a
tool-error disposition; it cannot occur for a layout the renderer produced, and
`INV-layout` tests that it does not.

## Revision note

- 2026-12-08: revision 1. Initial draft from reconnaissance at `561ca1d`.
  Nothing is implemented. Awaiting expert review and user approval.
