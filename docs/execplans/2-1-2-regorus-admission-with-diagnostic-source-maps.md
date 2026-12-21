# 2.1.2 Implement complete Regorus admission with diagnostic source maps

This ExecPlan (execution plan) is a living document. Keep `Constraints`,
`Tolerances`, `Risks`, `Progress`, `Surprises & discoveries`, `Decision log`,
`Outcomes & retrospective`, `Conformance basis`, and `Verification plan`
current as work proceeds.

Status: COMPLETE (revision 3; community-of-experts review applied; the owner's
decisions of 2026-12-17 recorded; approved by the user on 2026-12-17;
implementation completed 2026-12-19; the owner approved both D25 delivery
departures on 2026-12-20).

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
nothing about claims 2 to 4, and nothing about how any deployed system isolates
tenants or executes a policy.

Today the library can read a source safely (`polean::source::PolicySource`) and
can represent an admitted policy (`polean::ir::Policy`), but nothing in `src/`
connects them. The only code that decides admission is a test-only feasibility
spike under `tests/admission/`. The spike uses a throwaway `Vec<Vec<String>>`
instead of `Policy`, matches atoms by comparing rendered text, attaches a
free-text `detail` string to each rejection, and reports no span at all for
some failures.

After this work a library caller can write:

```rust
use polean::frontend::tenant_write;
use polean::source::PolicySource;

let source = PolicySource::from_bytes(bytes)?;
match tenant_write::admit(&source) {
    Ok(admitted) => {
        let policy = admitted.policy();       // the semantic IR, unchanged
        let map = admitted.source_map();      // spans, in a separate sidecar
    }
    Err(rejection) => {
        // A closed reason code, the stage that refused, a byte span that is
        // always present with the basis it rests on, and a disposition:
        // unsupported, invalid input, or tool error. No source text.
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
   operands. The recognizer then requires the whole source to be the canonical
   token sequence of the resulting policy. Reversing the operands of any of the
   six is rejected with reason `atom.unknown` and the span of that comparison.
3. Unsupported forms, a `METADATA` comment, and an AST node the decoder does
   not know all fail closed. Every rejection carries a byte span and names the
   basis of that span.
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
  is admitted only when all three succeed. None may be skipped, made advisory,
  or reordered so that the recognizer produces IR.
- C2. The profile is not widened. No new atom, operand orientation, literal,
  reference form, or trivia rule is added, and no change admits a source the
  1.2.2 corpus rejects. Every file under `contracts/` stays byte-identical. The
  versioned v0 contracts are immutable (technical design §1.1).
- C3. The semantic IR is unchanged.
  `polean::ir::{Atom, Rule, Policy, CanonicalIr}` gain no field, variant, trait
  implementation, or method. Spans never enter the IR or its canonical bytes.
- C4. No diagnostic may contain text taken from the source, from the AST JSON,
  or from a Regorus error message. A rejection is a closed code, a stage, a
  span, and a span basis; its message is a `&'static str` chosen by the code.
  Exactly one read of a Regorus message is permitted, in
  `src/frontend/regorus.rs`: its final line is compared for equality with
  static strings recorded in `EP-M0`, to choose between `parse.number` and
  `parse.syntax`. No other part of a message is read, parsed, stored, logged,
  or returned.
- C5. The toolchain tuple of
  [ADR 0003](../adrs/adr-0003-pin-the-e0-toolchain-tuple.md) is unchanged:
  `regorus = "=0.13.0"`, `default-features = false`, features `["ast", "std"]`.
  Only the manifest table it sits in changes (D2). `toolchain-pins.json`,
  `rust-toolchain.toml`, `tools/`, and `lean/` are not edited. The open
  Dependabot branch for Regorus 0.14.0 is out of scope and must not be merged
  into this work.
- C6. Code under `src/` uses `regorus::Engine` only: a fresh `Engine::new()`
  for every call, `set_rego_v0(false)`, `add_policy`, and `get_ast_as_json`,
  and no other setter or method. It must not use `regorus::unstable` or the
  `#[doc(hidden)]` `Engine::get_modules`. Those stay in test code under
  `tests/admission/`, where the inventory and the lexer cross-check use them.
- C7. A panic inside Regorus is not caught. It propagates to the caller and
  can never produce an `Admitted` value. `catch_unwind` is not used.
- C8. The grammar is a bounded slice, not the end-state contract.
  Profile-neutral modules (`span`, `regorus`, `ast`, and `recognizer`) must not
  name a tenant-write atom or import from `tenant_write`, and the closed
  decoder must keep decoding every AST node kind the pinned frontend produces,
  not only the kinds the profile admits. Everything that knows the profile
  lives under `frontend::tenant_write`, which is the frozen v0 adapter and not
  a template for further profiles. Technical design §12.1 says a second
  hard-coded profile does not satisfy the generality test, and
  [ADR 0009](../adrs/adr-0009-generalize-pure-rego-after-e0.md), still
  `Proposed`, rejects a bespoke profile per application. This plan must not
  foreclose that direction and does not depend on it.
- C9. Claim separation. Code, tests, diagnostics, and documentation must say
  that admission establishes profile membership only. An `Admitted` value is
  in-process provenance: it shows that some source passed admission in this
  process. It is not bound to particular source bytes, and it is not evidence
  of a model theorem, of translation or policy equivalence, of runtime
  correspondence, or of tenant isolation or safe execution in any system.
- C10. No `assume`, `admit`, `assume_new`, `#[verifier::external_body]`,
  `external_fn_specification`, or other trusted proof body is introduced. The
  forbidden-construct scan in `scripts/check_verus_controls.py` must cover and
  pass over every proof source, old and new.
- C11. The recognizer kernel's executable code and contracts are not changed.
  The only edits permitted under `recognizer/kernel/` are `use` and `#[path]`
  paths, documentation comments, `#[cfg(verus_keep_ghost)]` gating of its
  specification modules, and the visibility of those modules. No function body,
  `requires`, `ensures`, or loop invariant may change.
- C12. Repository limits: every Rust module starts with `//!`; modules stay
  under 400 lines and ordinary functions under 70 (AGENTS.md); Clippy's
  thresholds in `clippy.toml` (70 lines, four arguments, nesting four) and
  Whitaker's cognitive-complexity limit of nine in `dylint.toml` apply.
  `unsafe` is forbidden. Lint suppressions use a scoped
  `#[expect(..., reason = "...")]`. Public items need Rustdoc and `#[must_use]`
  where Clippy asks for it.
- C13. Authorized dependency change: `regorus` moves from `[dev-dependencies]`
  to `[dependencies]` at the same pin and features. No other dependency is
  added, removed, or changed. `thiserror` is not introduced; errors stay
  hand-written, matching `src/source/` and `src/ir/`. For the 2026-12-19
  delivery repair, D25 records the security-only exception raising `serde_json`
  to 1.0.157 and the locked `tokio` to 1.54.1; the owner approved it on
  2026-12-20, limited to this exception.
- C14. No compatibility machinery. The crate is unpublished and pre-1.0, and
  the spike is test-only. Each milestone moves a layer and updates every caller
  in the same change. No alias, facade, deprecated entry point, shim, or second
  implementation is kept to make a milestone look incremental.
- C15. Completed ExecPlans under `docs/execplans/` and the accepted text of
  ADRs 0001 to 0008 are historical. They are read as evidence and not edited,
  except that ADR 0005 gains an `Amendments` entry pointing at the new ADR,
  following the precedent ADR 0008 set.
- C16. This plan creates no CLI, no request decoder, no Lean change, no OPA
  invocation, no evidence format, and no exit-code mapping.
- C17. Implementation begins only after the user approves this plan.

## Tolerances (exception triggers)

Comparison base: `561ca1d` (`main` when this plan was written). Sizes are
counted from commits, so untracked files cannot be missed. Record the commit
that ends each milestone in `Progress`; a milestone's figure is the difference
between two consecutive recorded commits. Run from the repository root:

```bash
BASE=561ca1d   # or the commit that ended the previous milestone
git diff --numstat --find-renames=50% "$BASE"...HEAD -- \
  src tests verus scripts Makefile ':!**/snapshots/**'
git diff --numstat "$BASE"...HEAD -- Cargo.toml Cargo.lock .github .config
git diff --numstat "$BASE"...HEAD -- docs '*.md' ':!docs/execplans'
git diff --name-status --find-renames=50% "$BASE"...HEAD -- \
  . ':!docs/execplans' | wc -l
git diff --name-status --diff-filter=A "$BASE"...HEAD -- examples | wc -l
```

Classification is whole-file by purpose. Code is `src/`, `tests/`, `verus/`,
`scripts/`, and the `Makefile`, excluding every `snapshots/` directory, which
holds generated `insta` files. Configuration is `Cargo.toml`, `Cargo.lock`,
`.github/`, and `.config/`. Documentation is `docs/` and other Markdown outside
`docs/execplans/`. Fixtures under `examples/` and snapshots are counted by file
only. ExecPlan files, including this one, are excluded from every count.

This work is mostly promotion: about 5,500 lines of spike code move from
`tests/admission/` to `src/frontend/`. A rename that Git detects contributes
only its changed lines. Two measures are therefore enforced: net lines
(additions minus deletions) bound new work, and churn (additions plus
deletions) bounds how much moved code is rewritten.

- Code, net: stop above 6,500 net lines overall. Per milestone: `EP-M0` 0,
  `EP-M1` 800, `EP-M2` 1,300, `EP-M3` 800, `EP-M4` 1,700, `EP-M5` 1,600,
  `EP-M6` 300. A milestone may exceed its own figure by up to 10% without
  stopping, provided the overall limit holds and the overrun is recorded in
  `Decision log`; the EP-M5 overrun beyond that allowance is recorded in D21,
  and D25 records the owner's 2026-12-20 approval of it, together with the C13
  exception.
- Code, churn: stop above 16,000 lines of additions plus deletions with rename
  detection at 50%. Churn far above the net figure means moved code is being
  rewritten instead of promoted.
- Configuration: stop above 150 net lines.
- Documentation: stop above 1,300 net lines, excluding ExecPlans.
- Files: stop above 140 changed non-ExecPlan paths, with a rename counted
  once, or above 20 new files under `examples/`.
- Interface: stop if a public item beyond those in
  `Interfaces and dependencies` is needed, or if any item of `polean::ir`,
  `polean::source`, `polean::bounded`, or `polean::profile` must change.
- Dependencies: stop if any dependency beyond C13 is needed, or if moving
  `regorus` changes its resolved feature set or adds a crate to `Cargo.lock`.
- Architecture: stop if any conjunct of C1 cannot be kept, if a source the
  profile excludes is admitted and cannot be refused by a bounded check, or if
  a refusal cannot be given a span under D6. Technical design §6.1 says to
  block the milestone in that case, not to widen the trust claim.
- Proof: stop if an existing Verus obligation fails after promotion and is not
  restored by the edits C11 permits, if the verified obligation count for the
  admission root falls, or if a required lemma in this plan cannot be proved
  after three distinct attempts. Do not weaken an `ensures`, strengthen a
  `requires`, or delete a negative control to get a pass.
- Iterations: stop if a focused test or gate still fails after three distinct
  fix attempts.
- Time: stop if one milestone takes more than two working days of effort.
- Ambiguity: stop and present options if two readings of technical design
  §§4.1 or 6.1 would admit or refuse different sources.

Each category is enforced independently. Spare capacity in one does not offset
another. The basis for these figures is in `Context and orientation`, under
"Budget survey".

## Risks

- R1. Promoted code meets lints it did not meet as test code. The lint table
  in `Cargo.toml` already applies to `tests/`, but `allow-expect-in-tests`
  exempts `expect` there, and newly public items need Rustdoc, `#[must_use]`,
  and `const fn` where Clippy asks. Severity: medium. Likelihood: high.
  Mitigation: `EP-M0` Q3 measures the findings on a scratch copy; the churn
  tolerance catches a rewrite.
- R2. Moving the recognizer kernel breaks the Verus build, the negative
  controls, or the workflow path filters, so a proof silently stops running.
  Severity: high. Likelihood: medium. Mitigation: `EP-M0` Q3 runs `make verus`
  on the scratch copy first; `EP-M3` records the obligation count before and
  after and updates the proof root, the control script, and both workflows in
  one commit.
- R3. The span module cannot see the kernel's specification, or a new lemma
  exceeds the solver budget. Severity: medium. Likelihood: medium. Mitigation:
  `EP-M0` Q4 probes the module wiring; the lemmas are stated in place over the
  existing predicate, not over a sub-range; the Proof tolerance stops the work
  instead of permitting a shortcut.
- R4. The operand-shape table and the token table drift from
  `contracts/profile.json`, or from each other. Severity: high. Likelihood:
  low. Mitigation: `INV-tables`, and the recognizer itself, which refuses any
  source whose bytes are not the rendering of the walk's result.
- R5. Linking Regorus into the library puts a parser and its dependencies,
  including `rand`, in-process on attacker-chosen bytes. Severity: medium.
  Likelihood: certain. Mitigation: D2 isolates Regorus in one module; `EP-M2`
  records the dependency inventory and asserts the resolved features;
  `make audit` runs at `EP-M2`, and `EP-M2` adds a workflow that runs it (D15);
  no workflow runs it today.
- R6. Regorus accepts or normalizes something that loses a policy distinction
  not yet in the corpus. The feasibility record already lists one: Regorus
  treats an embedded NUL as end of input. Severity: high. Likelihood: low.
  Mitigation: `PolicySource` refuses NUL before admission; the recognizer
  accounts for every byte; `INV-total` and the frontend-limit fixtures probe
  the boundary. A discovered gap triggers the Architecture tolerance.
- R7. A source that is legal Rego for OPA is refused by the pinned frontend
  (a byte-order mark, a bare carriage return, a line over 1,024 columns) and is
  reported as invalid input. Severity: low. Likelihood: certain. Mitigation:
  the static message says the pinned frontend refused to parse the source, not
  that the source is invalid Rego; the owner accepted that disposition on
  2026-12-17 (D14).
- R8. The mutation sweep and the nested-build guard make `make test` slow
  under a contended compiler queue. Severity: low. Likelihood: medium.
  Mitigation: keep the existing nextest groups and timeouts; add no nested
  build.
- R9. Reviewers read "source map" or `Admitted` as translation evidence.
  Severity: medium. Likelihood: medium. Mitigation: C9 wording in Rustdoc, the
  users' guide, and the new ADR.

## Progress

- [x] (2026-12-08 23:40Z) Branch renamed from `session/1adab0fb`; base
  confirmed as `561ca1d`; `origin` had no ref for this branch.
- [x] (2026-12-08 23:40Z) Wyvern reconnaissance of `src/`, the 1.2.2 spike,
  the gates, and the design documents completed.
- [x] (2026-12-09 00:10Z) Revision 1 drafted and committed as `b2f7ebd`.
- [x] (2026-12-09) Community-of-experts review received from four reviewers;
  revision 2 applies it.
- [x] (2026-12-17) The owner accepted ADR 0010's five decisions, withdrew
  `docs/references.md`, and asked for an audit workflow (D14, D15). The owner
  also said not to start implementation yet.
- [x] (2026-12-17) Plan approved by the user; implementation authorized.
- [x] (2026-12-18) `EP-M0` feasibility probe recorded: Q1 final lines and
  D16, Q2 span comparison (7 agree, 14 differ), Q3 dependency inventory and go,
  Q4 proof-root and control-script wiring. Probe file and scratch copy removed.
- [x] (2026-12-18) `EP-M1` complete in `c05d9e2`: `polean::frontend`
  exports `ByteSpan`, `SpanBasis`, `Stage`, `Disposition`, `ReasonCode`, and
  `Rejection`; the corpus manifest uses the production types; ADR 0010 is
  accepted (D14). Measured against `83e894d`: code net 619 (limit 800), churn
  1,025, configuration net 0, documentation net 176, 12 files, 0 new
  `examples/` fixtures. Conformance: 28 wire names unchanged and one added; no
  atom named in a neutral module; no dependency change; no trust boundary
  moved. Gates: `make check-fmt`, `make typecheck`, `make lint`, `make test`,
  `make markdownlint` green on the candidate.
- [x] (2026-12-18) `EP-M2` complete in `3318372`: Regorus is a production
  dependency at the unchanged `=0.13.0` pin with `default-features = false` and
  `features = ["ast", "std"]`, `Cargo.lock` is byte-identical to `7b7e0ee`, and
  `polean::frontend::regorus` is the only module under `src/` that names the
  crate. `polean::frontend::parse_module` and its crate-private
  `parse_module_with` seam are added; `src/frontend/ast/` holds the
  `#[doc(hidden)]` decoder with `ByteSpan` node spans and a text-free
  `Fault { code, span, basis }`; the admission, mutation, inventory, and
  compile-fail harnesses use the production frontend. Measured against
  `7b7e0ee`: code net 709 (limit 1,300), churn 2,615, configuration net 59
  (limit 150), documentation net 0, 44 non-ExecPlan files (limit 140), 2 new
  `examples/` fixtures (limit 20). Overall from `561ca1d`: code net 1,328
  (limit 6,500), churn 3,608, configuration net 59, documentation net 176, 52
  files, 2 new fixtures. Conformance: tuple unchanged; Regorus named only in
  `src/frontend/regorus.rs`; decoder tables unchanged; ADR 0010 accepted; the
  corpus has 109 entries, three added (`engine/v1-literal-body.rego`,
  `generated/over_line_count`, `limits/nesting-depth.rego`). Gates:
  `make check-fmt`, `make typecheck`, `make lint`, `make test` (513 passed, 44
  skipped, doctests green), `make markdownlint`, `make design-check`, and
  `make toolchain-smoke` (`PYTHON=` 3.14.7; 22 passed) green; `make audit`
  reports four vulnerabilities and seven warnings unchanged from the base,
  recorded in `Artefacts and notes`.
- [x] (2026-12-19) `EP-M3` complete in `d3d2679`: the verified kernel, the
  independent witness, and the refusal classifier now live in
  `polean::frontend::recognizer`, which exports `classify`, `METADATA`,
  `baseline_is_recognised`, `WitnessFault`, `confirm`, and `recognize`; the
  kernel bodies and contracts are unchanged. `verus/admission_recognizer.rs`,
  `scripts/check_verus_controls.py` (`KERNEL_DIR`), the `proofs` and
  `toolchain` workflow path filters (`src/frontend/recognizer/**`), and
  `tools/verus/README.md` point at the promoted files; the spike's renderer,
  lexer cross-check, and harness helpers stay under
  `tests/admission/recognizer/` until `EP-M4`. Measured against `02508f0`: code
  net 133 (limit 800), churn 659, configuration net 0 (limit 150),
  documentation net 0, 19 non-ExecPlan files (limit 140), 0 new `examples/`
  fixtures. Overall from `561ca1d`: code net 1,461 (limit 6,500), churn 4,265,
  configuration net 59, documentation net 176, 69 files, 2 new fixtures.
  Conformance: kernel bodies and contracts unchanged; `make verus` reports the
  same root count as the baseline at `02508f0` (admission root 89 verified, 0
  errors; all 27 negative controls rejected); no atom added; IR unchanged; no
  public item beyond the planned recognizer surface. Gates green on `d3d2679`:
  `make check-fmt` (3s), `make typecheck` (1,566s), `make lint` (838s;
  `interrogate`, `lint-whitaker`, `yamllint`, `actionlint`, `cargo doc`, and
  Clippy, after a `missing_const_for_fn` repair in `witness.rs`), `make test`
  (1,530s; warm-up guard 577.5s; 513 passed, 44 skipped; 7 doctests green),
  `make markdownlint` (43 files, 0 issues), `make design-check`,
  `make design-properties` (8 properties), `make design-boundary` (11 tests),
  `PYTHON=` 3.14 `make toolchain-smoke` (22 passed), `make test-scripts` (197
  passed), and `make verus` (89 verified, 0 errors; 27 controls). The first
  `make test` attempt reached the warm-up guard's 2,400s bound behind a
  saturated compile-admission queue; the re-run passed, and the cause was
  queueing, not a test defect.
- [x] (2026-12-19) `EP-M4` complete in `8b2ed4e`:
      `polean::frontend::tenant_write`
  holds the token constants, operand-shape table, profile walk, total canonical
  renderer, and the `admit`/crate-private `admit_with` pipeline; `Admitted`
  exposes only the policy at this milestone. The spike's
  `tests/admission/admission/`, `admission_feasibility.feature`, and recognizer
  renderer are deleted, and the corpus, mutation, property, observation, and
  BDD harnesses call production admission; five reversed-operand fixtures are
  added. Measured against `325ec22` (identical to `592a321` for the counted
  paths): code net 1,523 (limit 1,700), churn 5,711, configuration net 0 (limit
  150), documentation net 0, 48 non-ExecPlan files (limit 140), 5 new
  `examples/` fixtures (limit 20). Overall from `561ca1d`: code net 2,984
  (limit 6,500), churn 9,366, configuration net 59, documentation net 176, 96
  files, 7 new fixtures. Conformance: no atom added; IR unchanged; `Admitted`
  has one constructor; no public seam; the corpus has 114 entries (21 admitted,
  93 rejected), not the 111 forecast (109 after EP-M2 plus five reversed
  fixtures). The observation snapshot was updated for 114 entries and
  whole-source spans on absent constructs; the mutation snapshot records 100
  parsed fixtures and 81,401 mutants; both diffs were reviewed. Red/green:
  `atoms_tests::exactly_six_pairs_map` and the contract tests failed to compile
  (`E0432`), then passed (5 table tests); the pipeline stub faults failed 8 of
  11 targeted tests, then the pipeline and walk tests passed (34); the BDD
  feature scenarios passed (22); the non-compile-fail admission suite passed
  (60). Seeded faults were observed and reverted: reversed operand order and
  bracket-reference kind (`exactly_six_pairs_map`), and a token-table
  write/read swap (`token_table_matches_the_contract_atom_text` and
  `the_two_atom_tables_agree`). Gates green on `8b2ed4e`: `make check-fmt` (3s),
  `make typecheck` (30s), `make lint` (71s; interrogate 100%, after Clippy and
  Whitaker repairs including `mod.rs` module layout), `make test` (1,137s;
  warm-up 1/1, 555 passed, 44 skipped, doctests green), `make markdownlint` (43
  files, 0 issues), `make design-check`, `make design-properties` (8
  properties), and `make design-boundary` (11 tests).
- [x] (2026-12-19) `EP-M5` complete in `e265d10`:
  `polean::frontend::recognizer` exports `Group`, `Refusal`, and the
  crate-private `recognize_with_spans`; `spans.rs` and the new `span_checks.rs`
  are compiled by Cargo and verified through `verus/admission_recognizer.rs`,
  with the span specification, lemmas, and witnesses in
  `verus/admission_spans.rs`. `tenant_write::admit` returns an `Admitted`
  holding the `Policy` and a `SourceMap` sidecar aligned by position with rules
  and atoms; a malformed token, flag, or group list, or a span that does not
  fit, reports `internal.inconsistency` with a whole-source span. Every
  rejected manifest entry now asserts a span and basis (17 `whole`, 76
  `needle`, for 93 rejected entries; 21 admitted), and the baseline source map
  is snapshotted. Measured against `370b0df`: code net 3,048 (limit 1,600;
  overrun recorded in D21), churn 3,254, configuration net 0 (limit 150),
  documentation net 24, 35 non-ExecPlan files (limit 140), 0 new `examples/`
  fixtures. Overall from `561ca1d`: code net 6,032 (limit 6,500), churn 12,508,
  configuration net 59, documentation net 200, 110 files, 7 new fixtures.
  Conformance: IR and contracts unchanged; no atom added; the manifest,
  source-map snapshot, BDD feature, layering test, layout tests, and four
  sidecar properties plus `INV-total` cover the new surface; source maps derive
  from token offsets with no run-time cross-check of trusted spans. Red/green:
  `make verus` on the stub contracts reported 91 verified and 7 errors
  (`L-spans-exec` and `L-admitted-bytes` postconditions and the span lemmas);
  after the proofs and witnesses it reports 105 verified in the first layout
  and 107 after `span_checks.rs` (settlement 64, capture 29, canonical 106),
  with 34 negative controls all rejected, including the seven new admission
  controls. A full admission-suite run exposed one property-generator defect: a
  CRLF gap in the rectangular case put permitted trivia that a literal
  space-and-tab collapse did not erase inside an atom span. The initial repair
  narrowed the generator to `Space`/`Tab` and the targeted property passed 5/5;
  the 2026-12-19 assessment repair replaced that collapse with a
  permitted-trivia oracle and restored the full six-class generator. The final
  gate repair split `spans.rs` for Whitaker's `module_max_lines`, grouped
  recognizer inputs, documented render constants, and cleared Clippy findings
  without removing evidence. Gates green on `e265d10` (all eleven, sequential):
  `make check-fmt` (3s), `make markdownlint` (2s, 43 files, 0 issues),
  `make typecheck` (45s), `make lint` (46s; interrogate, Whitaker, yamllint,
  actionlint, cargo doc, Clippy), `make test` (310s; warm-up 1/626, 583 passed,
  44 skipped, doctests 10 passed, compile-fail 1 passed), `make test-scripts`
  (11s; 218 passed, Python 3.14.7), `make toolchain-smoke` (42s; 22 passed),
  `make design-check` (1s), `make design-properties` (6s; 8 properties),
  `make design-boundary` (6s; 11 tests), and `make verus` (448s; 107/64/29/106
  verified, 0 errors; 34 controls rejected).
- [x] (2026-12-19) `EP-M6` complete in `2bbfd2d`: the ADR 0005 amendment,
  technical design §§4.1, 6, 6.1, and 13, users' and developers' guides,
  vocabulary, repository layout, contents index, README, AGENTS orientation,
  `.config/nextest.toml`, `src/lib.rs` crate docs and `STATUS`,
  `tests/stub.rs`, feasibility record, validation README, and roadmap 2.1.2
  tick and `Recorded:` note are updated; `Conformance basis` names the
  delivered evidence and its gaps are closed. `src/lib.rs`'s `STATUS` is now
  `"admission frontend"`. Measured against `cd6ec0f`: code net 4 (limit 300),
  churn 42, configuration net 0 (limit 150), documentation net 180 (limit
  1,300), 15 non-ExecPlan files, 0 new `examples/` fixtures. Overall from
  `561ca1d`: code net 6,036 (limit 6,500), churn 12,550 (limit 16,000),
  configuration net 59, documentation net 380, 123 non-ExecPlan files, 7 new
  fixtures; EP-M5's per-milestone overrun was accepted in D21 and every overall
  tolerance holds. Gates green on `2bbfd2d`, all eleven sequential:
  `make check-fmt` (6s; 42 files unchanged), `make markdownlint` (11s; 43
  files, 0 issues), `make typecheck` (487s), `make lint` (988s; interrogate
  395/395, Clippy under `-D warnings`, Whitaker, yamllint, actionlint),
  `make test` (1,182s after one queued attempt was terminated by the harness
  limit; 583 run, 583 passed, 44 skipped, 2 compile-fail cases, 10 doctests,
  stub test 1 passed), `make test-scripts` (9s; 218 passed, Python 3.14.7),
  `make toolchain-smoke` (248s; 22 passed), `make design-check`,
  `make design-properties` (8 properties), `make design-boundary` (11 tests),
  and `make verus` (629s; admission 107, settlement 64, capture 29, canonical
  106 verified, 0 errors; 34 controls rejected, 12 admission).
- [x] (2026-12-19) Delivery repair. Rebased the branch onto main `04846f5`
  (three inherited commits: Dependabot schedule, redundant homepage, and
  toolchain-schedule documentation) with no conflicts, then fixed the hosted
  `audit` failure: `audit.yml` requested `cargo-audit@0.23.0`, which the pinned
  `taiki-e/install-action` commit does not list in its bundled manifest, so the
  job failed before installation. The workflow now pins `cargo-audit@0.22.0`,
  the newest version in that manifest; its release binary was downloaded and
  reported `cargo-audit 0.22.0`. This adds 2 net configuration lines for
  `EP-M6` (3 additions, 1 deletion), making the overall configuration net 61
  and churn 4; all other totals are unchanged. All eleven gates are green on
  the rebased candidate: `make check-fmt` (2s; 42 files unchanged),
  `make markdownlint` (2s; 43 files, 0 issues), `make typecheck` (675s),
  `make lint` (2,730s; interrogate 395/395, Clippy, Whitaker, yamllint,
  actionlint), `make test` (1,434s; 583 passed, 44 skipped, 10 doctests, 1
  compile-fail), `make test-scripts` (10s; 218 passed), `make toolchain-smoke`
  (47s; 22 passed), `make design-check`, `make design-properties` (8),
  `make design-boundary` (11), and `make verus` (462s; 107/64/29/106 verified,
  0 errors; 34 controls rejected).
- [x] (2026-12-19) Delivery repair after hosted CI and CodeScene review. The
  hosted `audit` job on `3ba76ba` failed on four advisories in the unchanged
  base lockfile: `serde_json` 1.0.154 (RUSTSEC-2026-0649, 2026-0650, 2026-0659)
  and `tokio` 1.54.0 (RUSTSEC-2026-0384). The repair pins
  `serde_json = "=1.0.157"` and updates the lockfile to `serde_json` 1.0.157 and
  `tokio` 1.54.1, with no API or behaviour change; D25 records the
  owner-approved C13 exception, and the developers' guide documents the audit
  workflow's triggers and pinned `cargo-audit` 0.22.0. Local CodeScene delta
  `04846f5..3ba76ba` (CLI 1.0.56, no repository configuration) reported
  findings in 16 files; all 16 were refactored without directives or rule
  overrides and each now reviews at code health 10.0. All gates passed on the
  repair candidate: `make check-fmt`, `make markdownlint` (43 files, 0 issues),
  `make typecheck` (172s), `make lint` (220s; interrogate 395/395, Clippy,
  Whitaker, yamllint, actionlint), `make test` (355s; 581 passed, 44 skipped,
  10 doctests, 1 compile-fail), `make test-scripts` (10s; 218 passed),
  `make toolchain-smoke` (60s; 22 passed), `make design-check`,
  `make design-properties` (8 properties), `make design-boundary` (11 tests),
  `make verus` (1019s; 107/64/29/106 verified, 0 errors; 34 controls rejected),
  and `make audit` (2s; 0 vulnerabilities, 6 allowed warnings).
- [x] (2026-12-19) Delivery repair after ExecPlan assessment. Restored ADR 0008
  to its accepted base text, as C15 requires. Replaced the narrowed span-text
  oracle with token-by-token matching that permits spaces, tabs, line feeds,
  blank lines, comments, and CRLF between tokens, and restored the full
  six-class generator. Seeding a production-layout off-by-one (`atom_last` one
  token early) made `atom_spans_match_the_contract_text` fail with "the atom
  span [63..84) does not spell admin_role" (`/tmp/span-text-seeded-red.out`);
  the fault was reverted. D25 records the owner's 2026-12-20 approval of the
  C13 security exception and the D21 overrun; the `INV-span-text` and oracle
  wording now match the delivered evidence. All twelve gates passed on the
  settled repair tree: `make check-fmt` (42 files unchanged),
  `make markdownlint` (43 files, 0 issues), `make typecheck`, `make lint`
  (interrogate 395/395, Clippy, Whitaker, yamllint, actionlint), `make test`
  (581 passed, 44 skipped, 10 doctests, 1 compile-fail), `make test-scripts`
  (218 passed), `make toolchain-smoke` (22 passed), `make design-check`,
  `make design-properties` (8 properties), `make design-boundary` (11 tests),
  `make verus` (107/64/29/106 verified, 0 errors; 34 controls rejected), and
  `make audit` (0 vulnerabilities, 6 allowed warnings).

- [x] (2026-12-20) Assessment repair for named control diagnostics. In
  `verus/admission_spans/lemmas.rs`, `lemma_span_bounds` binds the
  token-presence premise as a term and omits the redundant non-empty assertion
  ahead of the bounds checks, so `empty-token-clause-dropped` reports
  `assertion failed` at `verus/admission_spans/lemmas.rs:58:16` on
  `assert(span_start(offsets, a) < span_end(offsets, toks, b));` and
  `token-presence-clause-dropped` reports `assertion failed` at `:56:12` on
  `assert((offsets[b] as int) + toks[b]@.len() <= (s.len() as int));`.
  `scripts/check_verus_controls.py` requires those assertion texts, and
  `tools/verus/README.md` records the updated required failures. The
  reversed-group iff and wrapper no-`#` failures are demonstrated separately:
  returning `Some(out)` for a reversed group reports
  `postcondition not satisfied` at `src/frontend/recognizer/spans.rs:71:9` and
  `:72:9`, while weakening `permitted_token_byte` to admit `#` makes
  `recognize_with_spans` fail at `spans.rs:291:29`; the declared controls still
  fail at `spans.rs:127:20` (staged line) and `span_checks.rs:43:20` in
  `check_token` (D22, D27). Baseline and all four proof trees report
  107/64/29/106 verified with 0 errors; all 34 controls reject. All twelve
  gates pass on the settled candidate: `make check-fmt`, `make markdownlint`
  (43 files, 0 issues), `make typecheck`, `make lint` (interrogate 395/395,
  Clippy, Whitaker, yamllint, actionlint), `make test` (581 passed, 44 skipped,
  10 doctests, 1 compile-fail), `make test-scripts` (218 passed),
  `make toolchain-smoke` (22 passed), `make design-check`,
  `make design-properties` (8 properties), `make design-boundary` (11 tests),
  `make verus` (107/64/29/106 verified, 0 errors; 34 controls rejected), and
  `make audit` (0 vulnerabilities, 6 allowed warnings).

- [x] (2026-12-20) Formal-review repair round on `d49b5e1`. Repaired all eight
  CodeRabbit Minor findings without changing profile semantics: corrected the
  GitHub Actions `synchronized` spelling; made the ExecPlan v1-fixture
  description match the observed rejection at `profile/import.shape`; separated
  the admission-only `check` command (2.1.4) from the source-bound E0 command
  (2.3.3) in the technical design; aligned the `WitnessFault::Shape` message
  with its guard; retained `BASELINE` in the `over_line_count` corpus fixture;
  separated atom and adapter counters in the layering non-vacuity test; rejected
  `regorus` dev-dependency subtables with a regression test; and split
  `verus/admission_spans.rs` into `spec.rs`, `lemmas.rs`, and `witnesses.rs`
  (`admission_spans.rs` is now 29 lines, the children 187, 191, and 105),
  updating the control expectations to the new assertion paths
  (`verus/admission_spans/lemmas.rs:58:16` and `:56:12`). All twelve gates
  passed on the repair tree: `make check-fmt` (42 files unchanged),
  `make markdownlint` (43 files, 0 issues), `make typecheck`, `make lint`
  (interrogate 395/395, Clippy, Whitaker, yamllint, actionlint), `make test`
  (582 passed, 44 skipped, 10 doctests, 1 compile-fail), `make test-scripts`
  (218 passed), `make toolchain-smoke` (22 passed), `make design-check`,
  `make design-properties` (8 properties), `make design-boundary` (11 tests),
  `make verus` (107/64/29/106 verified, 0 errors; 34 controls rejected), and
  `make audit` (0 vulnerabilities, 6 allowed warnings).

- [x] (2026-12-20) Assessment repair for the manifest dependency guard. The
  candidate-bound ExecPlan follow-up replies 7881943954 and 7882592846 on
  `2623cf4` and `2d09ce1` found that valid TOML headers with trailing comments
  and quoted inline dependency keys escaped the guard.
  `tests/toolchain/manifest.rs` now parses TOML headers into quoted segments,
  accepts empty or `#` comment tails and whitespace around dots, and
  `is_regorus` inspects the key identifier so quoted keys and dotted forms such
  as `regorus.version` are recognized. The regression test covers commented
  inline and subtable headers, quoted table segments, whitespace around dots,
  single- and double-quoted inline keys, and dotted dev-dependency keys. The
  proof assessment replies 7881969596 and 7882603849 remained clear. All twelve
  gates pass on this repair tree: `make check-fmt` (42 files unchanged),
  `make markdownlint` (43 files, 0 issues), `make typecheck`, `make lint`
  (interrogate 395/395, Clippy, Whitaker, yamllint, actionlint), `make test`
  (582 passed, 44 skipped, 10 doctests, 1 compile-fail), `make test-scripts`
  (218 passed), `make toolchain-smoke` (22 passed), `make design-check`,
  `make design-properties` (8 properties), `make design-boundary` (11 tests),
  `make verus` (107/64/29/106 verified, 0 errors; 34 controls rejected), and
  `make audit` (0 vulnerabilities, 6 allowed warnings).

- [x] (2026-12-21) The owner authorized replacing the handwritten manifest
  parser after `be046e1` reached 6,547 net code lines against `561ca1d`. The
  Rust tests now use Python's standard `tomllib` and valid standalone fixtures.
  They retain the existing cases and cover escaped keys, target tables and
  renamed dependencies. The repair brings the total to 6,437 net lines and
  13,343 lines of churn without adding a Cargo dependency or changing
  production admission. The original 6,500 limit still applies.

- [x] (2026-12-21) The compile-time review added five privacy doctests and
  a separate build that requires two E0004 errors from the diagnostic wire
  matches. The combined repair measures 6,493 net lines and 13,415 lines of
  churn against `561ca1d`.

- [x] (2026-12-21) The overall testing review added exact witness fault,
  scalar kind and range, and invalid UTF-8 offset assertions. Iterator-based
  seeded kernels retain the four existing fault scenarios. The combined change
  measures 6,491 net code lines and 13,411 lines of churn against `561ca1d`.
  D26 now records the prospective migration guide.

## Surprises & discoveries

- Observation: `docs/references.md`, which the task brief lists as a required
  reference, does not exist at `561ca1d`. Evidence: no file of that name under
  `docs/`; `docs/contents.md` lists none. Impact: none on the design; this plan
  cites the footnotes of `docs/technical-design.md` instead. The owner
  confirmed on 2026-12-17 that it was listed by mistake and is to be ignored.
- Observation: the admission feasibility record §11 proposes that 2.1.2 own an
  exit-code mapping, while the 2.1.1 ExecPlan (D13) and roadmap 2.1.4 assign
  outcomes and exits to the CLI. Evidence:
  `docs/admission-feasibility-record.md` §11; `docs/roadmap.md` item 2.1.4.
  Impact: resolved by D5.
- Observation: `tools/verus/README.md` lists four canonical-encoding negative
  controls; `scripts/check_verus_controls.py` declares eight, and the
  developers' guide says twenty-seven in total. Evidence:
  `tools/verus/README.md` lines 115–143. Impact: `EP-M5` corrects the README
  when it adds controls.
- Observation: the spike reports no span for decoder faults or for a missing
  import, a missing default, or a wrong module target, although roadmap 2.1.2
  requires byte spans. Evidence: `tests/admission/admission/mod.rs`
  (`Rejection::from_fault` passes `None`);
  `tests/admission/admission/walk/mod.rs` lines 115, 141, and 157. Impact:
  resolved by D6.
- Observation: the spike reports an internal renderer failure as
  `atom.unknown` at the profile stage, which would read as `unsupported`.
  Evidence: `tests/admission/admission/mod.rs`, the `Refusal::Harness` arm.
  Impact: resolved by D11.
- Observation: the production `PolicySource` refuses the
  `generated/nul_in_comment` fixture at ingestion
  (`SourceError::Nul { offset: 188 }`), before the frontend runs. Evidence:
  `src/source/mod.rs`; `tests/admission/corpus/generated.rs`. Impact: resolved
  by D18; the manifest row stays `recognizer.trivia.byte`.
- Observation: Regorus enables Rego v1 parsing, including the future keywords,
  whenever a source imports `rego.v1`, regardless of `Engine::set_rego_v0`.
  Evidence: `regorus-0.13.0/src/parser.rs` `parse_imports` calls
  `turn_on_rego_v1`. Impact: no profile-admitted fixture can be refused only by
  a v0-configured engine; D19 substitutes a v1-parsed, v0-refused fixture.
- Observation: the spike's independent lexer cross-check,
  `tests/admission/recognizer/lexer.rs`, uses `regorus::unstable`. Evidence:
  its line 18. Impact: it cannot be promoted under C6 and stays test-only (D12).
- Observation: the review of revision 1 found that its milestone order left
  crate-private layers unused until the last milestone, which fails
  `make typecheck` with warnings denied, and left the spike calling a walk
  whose result type had changed. Evidence: delivery and architecture reviews,
  2026-12-09. Impact: milestones reordered in revision 2; see `Revision note`.
- Observation: Regorus's string-token span excludes the quotation marks, so
  the frontend span of a comparison whose first operand is a string starts one
  byte after the opening quote and one whose second operand is a string ends
  before the closing quote. Evidence: the BDD reversed-operand cases for
  `"admin" == input.subject.role` and `"write" == input.action` failed until
  `tests/admission/bdd/then.rs` used the quote-aware `frontend_comparison_span`
  helper. Impact: the feature step asserts the frontend's actual span
  convention, not the raw comparison width.
- Observation: the corpus manifest has 114 entries (21 admitted, 93 rejected),
  not the 111 the milestone note forecast: EP-M2's three added fixtures were
  not in the plan's 106-entry baseline, so 109 + 5 = 114. Evidence:
  `examples/admission/manifest.json`;
  `tests/admission/snapshots/admission__observations__corpus.snap`. Impact: the
  observation snapshot (114 entries) and mutation snapshot (100 parsed
  fixtures, 81,401 mutants) were reviewed and accepted; later plan prose should
  use the actual count.
- Observation: `make test`'s compile-fail guard requires Cargo's canonical
  `CACHEDIR.TAG` in the untracked `target/` root; a `target/` created by
  `make lint` before the guard runs lacks it. Evidence:
  `tests/admission/compile_fail/tests.rs:129` failed with
  `cannot find the build's target directory` until `target/CACHEDIR.TAG` was
  restored. Impact: environment-only repair, no tracked change; `make test`
  then passed.
- Observation: the `INV-span-text` property's collapse removes runs of spaces
  and tabs, while the recognizer permits comments and other trivia inside an
  atom's span; a generator placing a comment or CRLF in an atom span therefore
  failed the text comparison although admission was correct. Evidence: the
  rectangular `Case` with `Gap::Crlf` failed
  `a_shifted_atom_span_fails_the_text_check`'s precondition on the first full
  admission run. Impact: the initial repair narrowed the property to `Space` and
  `Tab` gaps; the 2026-12-19 assessment repair replaced the collapse with a
  token-and-trivia oracle that covers all six classes and restored the full
  generator. A seeded production-layout off-by-one is caught by the property;
  the delivery repair records that red run. `INV-sidecar` also covers comment
  and line-feed trivia.
- Observation: Whitaker's `module_max_lines` counts the whole source file and
  does not exempt a documented exception; `spans.rs` at 430 lines failed even
  though its module documentation stated the reason. Evidence: `make lint`,
  `lint-whitaker` finding at `src/frontend/recognizer/mod.rs:20`. Impact: the
  run-time token checks moved to `span_checks.rs` (D22); the proof root gained
  two verified obligations, and the admission root report rose from 105 to 107.

- Observation: Verus reports the first failed assertion or invariant in a
  function body before its postcondition, and verifies callees modularly.
  Evidence: the two `L-span-bounds` controls previously stopped at premise
  assertions in `lemma_span_bounds`; the reversed-group control stops at the
  in-body `group.first <= group.last` assertion; and the hash-token control
  fails in the extracted `check_token` helper while `recognize_with_spans`
  remains locally verified. Impact: `lemma_span_bounds` keeps its
  token-presence premise as a proof term so its controls report the literal
  bounds assertions, and the reversed-group postcondition and wrapper no-`#`
  obligation are demonstrated separately (D27).

## Decision log

- D1. Decision: promote the spike's decision path into `src/frontend/` and
  delete the spike's copy; do not write a second implementation and do not keep
  the spike beside it. Rationale: ADR 0005 and the feasibility record say the
  kernel and its proof are intended for promotion and that the conjunction must
  be carried forward. A rewrite would discard a verified kernel and the
  evidence of 106 corpus entries; keeping both is the dual implementation C14
  forbids. The spike's throwaway IR, text-matched atom table, and `Rejection`
  are rebuilt, as the record requires. Date/Author: 2026-12-08, planning agent.
- D2. Decision: move `regorus` to `[dependencies]` at the unchanged pin, and
  confine every use under `src/` to `src/frontend/regorus.rs`. Rationale:
  production admission cannot run without the frontend. One module keeps the
  trusted third-party boundary reviewable and makes C6 checkable by a text
  search. The rejected option, a separate crate, contradicts
  `docs/repository-layout.md`. Date/Author: 2026-12-08, planning agent.
- D3. Decision: the adapter input remains the AST JSON, decoded by the closed
  decoder with fixed tag, key, type, and arity tables. Rationale: technical
  design §6.1 names `get_ast_as_json` as the adapter input and says unknown
  serialized variants are errors. Date/Author: 2026-12-08, planning agent.
- D4. Decision: the walk decides atom identity by parsed structure, and the
  recognizer then checks the bytes. The walk matches a comparison against a
  typed table of operand shapes: the operator kind, each operand's node kind (a
  quoted string, never a raw string; a dot reference, never a bracket
  reference), the reference root and field path, and the literal's decoded
  value. The renderer then produces the canonical token sequence of the whole
  resulting policy from a separate byte-token table, and the kernel requires
  the source to be exactly those tokens and permitted trivia. The two tables
  are separate compiled constants. Rationale: the roadmap requires mapping "by
  parsed identity", and technical design §4.1 says to compare "the parsed token
  kind and the exact canonical spelling, not source substrings and not only the
  decoded literal value". The spike rendered each side to text and compared
  strings. ADR 0005 says the renderer reads `contracts/profile.json` "and never
  from the walker's own table"; a library cannot read a repository file at run
  time, so the independence that sentence protects is kept by two tables, each
  tied to the contract by a test. The byte check confirms the whole token
  sequence through a renderer that is tested, not proved; it does not confirm
  each AST node separately. This refines ADR 0005 and is recorded in ADR 0010
  (D9). Date/Author: 2026-12-08, planning agent; wording tightened after review.
- D5. Decision: the library classifies each rejection with a `Disposition` of
  `Unsupported`, `InvalidInput`, or `ToolError`, as a function of its stage:
  walk and recognizer rejections are unsupported; a frontend parse refusal is
  invalid input; serialization, decoding, and internal failures are tool errors.
  `InvalidInput` means that the pinned frontend refused to parse the source,
  not that the source is invalid Rego. Exit codes and the result JSON are not
  produced here. Rationale: the classification is a fact about the rejection
  and belongs with the closed codes; process exits belong to `check` in roadmap
  2.1.4. This honours both hand-offs. Date/Author: 2026-12-08, planning agent.
- D6. Decision: every rejection carries a `ByteSpan` and a `SpanBasis` that
  says what the span rests on:
  - `Recognizer`: the character at the offset where the verified kernel
    stopped. The offset is proved to lie within the source.
  - `Frontend`: a span the pinned frontend reported and the decoder validated
    for order, bounds, and character boundaries. For a walk rejection it is
    the offending node's span. For a decoder fault it is the innermost
    enclosing node whose span had already been validated.
  - `WholeSource`: `[0, len)`. Used when there is no locus: every parse
    refusal, a serialization failure, a decoder fault before any span was
    validated, an absent construct (no import, no default, a wrong module
    target), and an internal failure.
  Rationale: the roadmap requires byte spans on unknown nodes, yet an unknown
  node has no trustworthy span of its own, and an absent construct has no
  position. Reporting `None` fails the requirement; a precise-looking span
  would mislead. Parsing a line and column out of a Regorus message was
  considered and rejected: the message quotes the source, only its first line
  is free of attacker bytes, and whether the column counts characters or bytes
  is undocumented. Date/Author: 2026-12-08, planning agent; revised after
  review.
- D7. Decision: the source map of an admitted policy is computed from the
  recognizer's token offsets, not from Regorus spans, and there is no run-time
  cross-check between the two. Rationale: the kernel's postcondition
  `decomposes_at` is proved, so spans derived from it inherit a stated meaning;
  Regorus spans are trusted and do not cover comments, `if`, or braces. A
  run-time comparison would bring the trusted spans back into the admitted
  path. The comparison is kept as a test observation. Date/Author: 2026-12-08,
  planning agent; settled after review.
- D8. Decision: use Verus for the promoted kernel and for the new span
  derivation and its verified wrapper; use exhaustive enumeration, `rstest`
  tables, `proptest`, and fault injection for everything else; do not introduce
  Kani. Rationale: see `Formal verification decision`. Date/Author: 2026-12-08,
  planning agent.
- D9. Decision: record the production admission design in a new ADR 0010,
  "Promote admission to production with a diagnostic sidecar". Its text is
  written in `EP-M1`; D14 records its acceptance. ADR 0005 gains an
  `Amendments` entry pointing at it. Rationale: a production dependency, a
  public API, a diagnostic contract, a new reason code, and a refinement of ADR
  0005 are substantive and hard to reverse; they should be accepted before they
  are built on. Acceptance is conversational, as for earlier ADRs. Date/Author:
  2026-12-08, planning agent; sequencing changed after review.
- D10. Decision: `Admitted` has private fields and one constructor, reached
  only through `tenant_write::admit`. The seam that lets tests replace the
  frontend is `pub(crate)`. Rationale: `Policy::new` is public, so a `Policy`
  alone says nothing about where it came from. `Admitted` says only that some
  source passed admission in this process. It holds no source bytes or digest;
  binding a policy to its source is roadmap 4.1. A public injection point would
  let any caller mint one from invented AST JSON. Date/Author: 2026-12-08,
  planning agent.
- D11. Decision: add one stage, `Internal`, and one reason code,
  `internal.inconsistency`, with a tool-error disposition, for a failure that
  indicates a defect in Polean: the verified wrapper refusing its own tokens or
  groups, or a span that does not fit a `ByteSpan`. Make the other internal
  failures unrepresentable: the renderer is total over `&Policy`, so the spike's
  `Refusal::Harness` is deleted; `Rule::new` and `Policy::new` are the limit
  checks, and their errors map to `rule.body`, `body.limit`, and `rule.limit`.
  The closed set becomes 29 codes in six stages. Rationale: the spike reported
  a defect in itself as `atom.unknown`, which would tell a policy author that a
  valid source was unsupported. A closed vocabulary needs an honest name for
  "this should not happen". Adding a code changes the closed set, so ADR 0010
  records it; the owner accepted it on 2026-12-17 (D14). Date/Author:
  2026-12-09, planning agent, from the architecture and security reviews.
- D12. Decision: the following stay test-only under `tests/admission/`: the
  typed inventory and `count.rs`, the mutation sweep, the compile-fail guard,
  the lexer cross-check, the seeded kernel faults, the corpus loader, the
  properties, and the observations. They reach production through the public
  items listed in `Interfaces and dependencies`. `tests/admission/frontend/`
  stays, because the inventory needs an `Engine`. Rationale: each is evidence
  about admission, not part of it; several need `regorus::unstable`.
  Date/Author: 2026-12-09, planning agent.
- D13. Decision: expected spans in the corpus manifest are stated as a needle
  and an occurrence index, or as `whole`, and the test computes the expected
  byte range by searching the fixture text. Rationale: recording the spans the
  code first produced, and then reviewing 85 pairs of numbers by hand, would be
  a circular oracle. A needle is written by a person reading the fixture and is
  independent of the frontend. Date/Author: 2026-12-09, planning agent, from
  the security review.
- D14. Decision: the owner accepted ADR 0010's five decisions in conversation
  on 2026-12-17, before the ADR's text exists: Regorus as a production
  dependency (D2); two compiled tables in place of a run-time read of
  `contracts/profile.json` (D4); the disposition mapping without exit codes,
  including invalid input for a source the pinned frontend refuses to parse
  although OPA would accept it (D5); span basis, including whole-source spans
  (D6); and `internal.inconsistency` with a sixth stage (D11). `EP-M1`
  therefore writes the ADR with status `Accepted`, dated 2026-12-17, and the
  ADR must decide no more than those five points. If writing it, or `EP-M0`,
  shows that any of the five must change, that point goes back to the owner,
  the plan is set to `BLOCKED`, and `EP-M2` waits. Rationale: acceptance in
  advance covers what was put to the owner, not whatever the ADR later says.
  Date/Author: 2026-12-17, the owner; recorded by the planning agent.
- D15. Decision: add a workflow that runs `make audit`, as the owner asked on
  2026-12-17. It is `.github/workflows/audit.yml`: on a pull request or a push
  to `main` that changes `Cargo.toml` or `Cargo.lock`, weekly on a schedule,
  and on manual dispatch. It installs `cargo-audit` at a pinned version, pins
  every action by commit as the other workflows do, and runs `make audit`. It
  lands in `EP-M2`, the milestone that makes Regorus a production dependency.
  Rationale: the library will link a parser and its dependencies and run them
  on attacker-chosen bytes (R5); a weekly run catches an advisory published
  after the last change to the lock file. A `deny.toml` stays out of scope.
  Date/Author: 2026-12-17, the owner; recorded by the planning agent.
- D16. Decision: the static strings C4 permits are the two whole final lines
  `"error: invalid number"` and
  `"error: invalid number. serde_json cannot parse number: out of range"`,
  compared by equality against the message's final line. Malformed numbers whose
  `serde_json` message carries a source-derived column (`1e`, `1e+`) map to
  `parse.syntax`; the line-count and nesting-depth lines are syntax refusals
  too. No manifest entry changes: the one `parse.number` fixture,
  `limits/number-overflow.rego`, ends with the out-of-range line and every
  other parse-rejected entry ends with a syntax line. Rationale: `EP-M0` Q1
  showed that neither static line contains source text or a file name, and that
  a whole-line equality lets no keyword or number in the source steer the
  choice. The EOF lines embed a column equal to the token length plus one, so
  they cannot be static; failing closed to `parse.syntax` still rejects the
  source. Date/Author: 2026-12-18, implementation agent, from `EP-M0` Q1.
- D17. Decision: proceed from `EP-M0` Q3 and Q4 (go). The lock file gains no
  crate when `regorus` moves to `[dependencies]`; the moved kernel keeps the
  admission root's verified count (89 without the Q4 probes, 91 with them) and
  all 27 controls reject; every Clippy and Whitaker finding can be cleared
  under C11 by `use`, visibility, and doc edits alone. The Q4 wiring
  (`#[path] mod kernel;` and `mod spans;` at the proof root,
  `pub(super) mod spec;` in the kernel, `use super::recognize` in `spans.rs`)
  is adopted for `EP-M5`, together with widening the control script's staged
  sources to include `spans.rs`. Date/Author: 2026-12-18, implementation agent.
- D18. Decision: `PolicySource` refuses a NUL byte at ingestion, so production
  admission never sees one, while the `generated/nul_in_comment` manifest entry
  stays `recognizer/trivia.byte` (D16 makes no manifest change and the closed
  six stages and 29 codes cannot name ingestion). The corpus harness ingests
  first; on `SourceError::Nul { offset }` it classifies the prefix before the
  NUL through `frontend::parse_module` and the walk, runs the recognizer on the
  full source, and records `Frontend::NotIngested { offset }` with that
  rejection. The fixture leaves the AST mutation sweep because the production
  parser refuses it at ingestion, and a dedicated test asserts the ingestion
  refusal, the prefix parse divergence, and the recognizer refusal. Rationale:
  the production pipeline fails closed before the frontend, and recording a
  stage or code for ingestion would widen the closed vocabulary for a fixture
  that documents the recognizer's raw-byte boundary. Date/Author: 2026-12-18,
  implementation agent.
- D19. Decision: the v0-sensitive corpus fixture is
  `examples/admission/engine/v1-literal-body.rego`, which omits
  `import rego.v1` and uses a single-literal `allow if input.action == "write"`
  body. The production v1 frontend parses it and the walk then rejects it at
  `profile/import.shape`, while a v0-configured engine fails to parse it. A
  test asserts that divergence and the manifest outcome. Rationale: the profile
  requires exactly `import rego.v1`, and Regorus turns on v1 parsing and the
  future keywords when it reads that import regardless of `set_rego_v0`, so no
  profile-admitted fixture can be refused as v0; the fixture still pins the
  engine configuration to Rego v1. Date/Author: 2026-12-18, implementation
  agent.
- D20. Decision: the trace block names `EP-M4`'s actual evidence:
  `pipeline_tests::frontend_faults_map_to_their_stage_and_code`,
  `pipeline_tests::decoder_faults_reject_at_the_decode_stage`, and
  `pipeline_tests::walk::a_lying_frontend_is_refused`, replacing the
  placeholder names `every_stage_fault_rejects` and
  `unknown_node_is_a_tool_error` that never matched a test. Rationale: the
  trace must point at executable evidence; the planned coverage is unchanged.
  Date/Author: 2026-12-19, implementation agent.
- D21. Decision: accept the `EP-M5` code-net overrun of 3,048 against the
  milestone figure 1,600 (10% allowance 1,760) and record it rather than drop
  evidence or change the limit; every overall tolerance holds from `561ca1d`
  (code net 6,032 of 6,500, churn 12,508 of 16,000, configuration 59 of 150,
  documentation 200 of 1,300, 110 of 140 files, 7 of 20 fixtures). Rationale:
  the milestone's own requirements — the seven span obligations with witness
  lemmas and seven controls, the verified wrapper and span derivation, the
  layout and source map with their tests, the manifest spans, and the five
  properties — account for the growth; the initial 1,600 forecast was too low,
  and no test or proof was removed. The implementation agent's acceptance is
  recorded in D25, and the owner approved the overrun on 2026-12-20, limited to
  this departure and the C13 exception. Date/Author: 2026-12-19, implementation
  agent.
- D22. Decision: split the run-time token checks out of `spans.rs` into
  `src/frontend/recognizer/span_checks.rs` and include it in the admission
  proof root with `#[path]`, keeping `spans.rs` below the 400-line module bound
  while both files remain compiled by Cargo and verified by Verus.
  `check_token` and `check_tokens` return `bool` with postconditions
  `r ==> token_permitted(token)` and
  `r ==> (equal lengths and tokens_permitted(toks@))`; `spans.rs` names
  `RecognizedSpans` as a type alias, and the span call sites use `let ... else`
  instead of nested matches. The `hash-token-check-dropped` control now targets
  `span_checks.rs`. Rationale: `spans.rs` reached 430 lines and failed
  Whitaker's `module_max_lines`; extracting the checks keeps the verified unit
  coherent and raises the admission root to 107 verified obligations.
  Date/Author: 2026-12-19, implementation agent.
- D23. Decision: clear the strict lint findings without suppression where the
  code can change cleanly: `RecognizerInput` groups the recognizer's three
  rendered lists for `finish_admission`; the two private renderer constants
  gain docs; `layout_tests` and `support` use `let ... else`,
  `ExpectedRejection`, `std::slice::from_ref`, and `replace_first`; and the two
  verified span functions carry documented `#[expect(clippy::too_many_lines)]`
  matching the kernel's precedent. Rationale: `make lint` runs Whitaker and
  Clippy with `-D warnings`, and the verified loops cannot be split without
  separating the proof from the code. Date/Author: 2026-12-19, implementation
  agent.
- D24. Decision: reconcile `Conformance basis` with the delivered names: the
  layering evidence is
  `layering::neutral_modules_name_no_atom_or_profile_adapter` (the plan's
  shortened name did not exist), the metadata scenario is "A metadata
  annotation is refused although the frontend drops it", and the sidecar
  property carries its harness path. Rationale: the plan requires a traced item
  to name actual evidence; every named gap is now closed. Date/Author:
  2026-12-19, implementation agent.
- D25. Decision: record the owner's explicit approval, given on 2026-12-20, of
  the two delivery-time departures below. The approval applies only to these
  two departures and nothing else. (a) The security-only exception to C13 raises
  `serde_json` to 1.0.157 and the locked `tokio` to 1.54.1, clearing
  RUSTSEC-2026-0649, 2026-0650, 2026-0659, and 2026-0384 for the
  owner-requested audit workflow (D15), with no API or behaviour change. (b)
  D21 records the implementation agent's acceptance of the EP-M5 code-net
  overrun (3,048 against the 1,760 allowance, an excess of 1,288). Extra work:
  the audit repair also pinned `cargo-audit` 0.22.0 in the workflow to match
  its install action and documented the audit triggers and pinned tool in the
  developers' guide; local CodeScene delta findings in 16 files were refactored
  to code health 10.0 without directives or rule overrides; the ExecPlan
  assessment repair widened the span-text property oracle to token-by-token
  matching over every permitted trivia class, restored the six-class generator
  with a seeded off-by-one red run, and restored ADR 0008 to its accepted base
  text. Why needed: the unchanged base lockfile failed the owner-requested
  audit workflow on four RUSTSEC advisories; the CodeScene delta reported 19
  introduced and 2 unchanged findings across 16 files; and the ExecPlan
  assessment found the narrowed property, edited ADR historical text, and
  unreconciled departures. Additional expenditure: two patch-level dependency
  changes (`serde_json` 1.0.154 to 1.0.157, `tokio` 1.54.0 to 1.54.1), and the
  EP-M5 overrun of 1,288 code-net lines; overall tolerances from `561ca1d`
  still hold (code net 6,351 of 6,500, churn 13,257 of 16,000, configuration
  net 67 of 150, documentation net 388 of 1,300, 125 of 140 files, 7 of 20
  fixtures). Mitigations: the dependency update is the minimum security patch
  clearing those advisories with no API or behaviour change; all 16 refactored
  files preserve behaviour at code health 10.0 with no suppressions or rule
  overrides and stay within module bounds; the ADR historical text is
  preserved; the widened span-text oracle is backed by a seeded-layout red run;
  and all twelve gates passed on the settled tree (including 581 tests,
  107/64/29/106 verified obligations with 34 controls rejected, and
  `make audit` with 0 vulnerabilities). Date/Author: 2026-12-19, implementation
  agent; owner approval recorded 2026-12-20.
- D26 (superseded 2026-12-21). The 2026-12-20 decision deferred the v0.1.0 to
  v0.2.0 migration guide to release time. The current PR review requires the
  guide before merge, so the deferral is withdrawn. Add
  `docs/v0-2-0-migration-guide.md`, link it from `docs/users-guide.md` and
  `docs/contents.md`, and limit it to the v0.1.0-to-v0.2.0 library API change.
  The guide signposts `polean::frontend::parse_module`,
  `polean::frontend::tenant_write::admit`, `Admitted`, `Rejection`, and
  `SourceMap`, and states that admission establishes profile membership only.
  The crate remains unpublished at version 0.1.0 (Cargo.toml); this prospective
  guide makes no claim that a release has been cut. Date/Author: 2026-12-21,
  implementation agent.
- D27. Decision: keep the declared reversed-group and hash-token negative
  control edits and demonstrate their named failures separately, while
  adjusting the proof body of `lemma_span_bounds` so the two `L-span-bounds`
  specification controls report the literal `x < y` and `y <= |s|` assertions.
  `lemma_span_bounds` binds `token_at(s, offsets[b] as int, toks[b])` as a
  proof term and omits the redundant non-empty-token assertion ahead of the
  bounds checks, so `empty-token-clause-dropped` fails at
  `verus/admission_spans/lemmas.rs:58:16` on
  `assert(span_start(offsets, a) < span_end(offsets, toks, b))` and
  `token-presence-clause-dropped` fails at `:56:12` on
  `assert((offsets[b] as int) + toks[b]@.len() <= (s.len() as int))`;
  `scripts/check_verus_controls.py` requires those assertion texts, and
  `tools/verus/README.md` records the same required failures. A separate
  demonstration that returns `Some(out)` for a reversed group reports
  `postcondition not satisfied` at `src/frontend/recognizer/spans.rs:71:9` and
  `:72:9`; weakening `permitted_token_byte` to drop `byte != b'#'` makes
  `recognize_with_spans` fail at `spans.rs:291:29`. Rationale: Verus reports
  the first failed assertion in a function body before its postcondition, and
  D22's extraction makes `check_token` the failing obligation; the declared
  controls still reject at `spans.rs:127:20` (staged line) and
  `span_checks.rs:43:20` (staged line). No `requires`/`ensures` clause, runtime
  behaviour, control mutation, or control count changed; baseline and all four
  proof trees report 107/64/29/106 verified with 0 errors, and all 34 controls
  reject. Date/Author: 2026-12-20, implementation agent.

## Outcomes & retrospective

Completed 2026-12-19 with all eleven gates green. The five observable outcomes
are delivered:

1. The baseline and all six tenant-write mutations are admitted with their
   committed `policy.json` rule lists (`tenant_write::contract_tests`, the
   corpus, and the BDD scenarios "The baseline is admitted with its committed
   IR" and "The weakened administrator rule is admitted").
2. Atom identity is decided by parsed operand structure
   (`atoms_tests::exactly_six_pairs_map` and `contract_tests`); the recognizer
   requires the canonical token sequence; reversed operands are refused with
   `profile.atom.unknown` and the comparison span (`atom/reversed-*.rego` and
   the feature's six examples).
3. Unsupported forms, `METADATA`, unknown AST variants, and decoder faults
   fail closed with a text-free rejection carrying a `ByteSpan`, `SpanBasis`,
   closed stage and code, and disposition. The 114-entry manifest (21 admitted,
   93 rejected) asserts stage, code, span, and basis for every entry; internal
   faults report `internal.inconsistency`.
4. The `SourceMap` sidecar is derived from the verified kernel's token offsets.
   The sampled property `trivia_changes_the_map_not_the_policy` gives equal
   `Policy` and canonical bytes with different maps, and the baseline map is
   snapshotted.
5. The spike decision path is deleted: `tenant_write::admit` is the only
   admission path, and `tests/admission` exercises `polean::frontend`.

Sizes, measured against `cd6ec0f`: `EP-M6` is code net 4 (limit 300), churn 42,
configuration net 0, documentation net 180, 15 non-ExecPlan files, and 0 new
`examples/` fixtures. Overall from `561ca1d`: code net 6,036 (limit 6,500),
churn 12,550 (limit 16,000), configuration net 59 (limit 150), documentation
net 380 (limit 1,300), 123 non-ExecPlan files (limit 140), and 7 new
`examples/` fixtures (limit 20). `EP-M5`'s code net of 3,048 against its 1,600
milestone figure (10% allowance 1,760) was accepted in D21 and approved by the
owner on 2026-12-20 (D25), limited to that overrun and the C13 exception; every
overall tolerance holds and no evidence was removed. The delivery repairs left
overall totals at code net 6,351, churn 13,257, configuration net 67,
documentation net 388, 125 files, and 7 fixtures.

Proof: `make verus` reports 107 admission, 64 settlement, 29 capture, and 106
canonical-encoding verified obligations, 0 errors, and all 34 negative controls
rejected (12 admission). The admission count rose from the 89 baseline through
the executable baseline, completeness, span, and token-check obligations; no
`ensures` was weakened, no `requires` strengthened, and no control deleted.

Retrospective: the promotion stayed close to its plan because the recognizer
kernel and span arithmetic are compiled from the same files Verus checks, so
the proof and shipped code cannot drift. The surprises were the span-basis
rules (whole-source spans where the spike reported none, and frontend string
spans excluding quotes), the CRLF gap in the generated span-text property,
Whitaker's 400-line bound forcing `span_checks.rs`, and the frontend's
20,000-line limit, which the pinned OPA did not impose on a padded valid
module. The documents now state claim 1 only; claims 2-4 remain later roadmap
items. No unresolved work remains in 2.1.2; pull-request review, CI, and merge
are the delivery hand-off.

## Context and orientation

Inspected base: `561ca1d` on `main`. Line numbers below are for that revision;
relocate a symbol with the CodeGraph `codegraph_symbol_search` tool or by
opening the named file.

### What exists in `src/`

The crate is one package, `polean`, edition 2024, unpublished. `src/lib.rs`
declares `pub mod bounded; pub mod ir; pub mod profile; pub mod source;` and a
`STATUS` constant whose value, `"design scaffold"`, `tests/stub.rs` asserts.

- `src/profile.rs` holds `PROFILE_ID`, `SOURCE_BYTES_MAX` (65,536),
  `INPUT_BYTES_MAX`, `RULES_MAX` (16), `BODY_ATOMS_MIN` (1), and
  `BODY_ATOMS_MAX` (16). `tests/ingestion/contracts.rs` ties them to
  `contracts/profile.json`. It has no constant for the package name, the
  import, the rule name, or the default value.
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
`verus/` pulls a source file in with `#[path]`, so the verifier checks the
file that ships. `src/ir/model/mod.rs` gates its specification-only modules with
`#[cfg(verus_keep_ghost)]`, a flag only the Verus driver sets.

### What the spike does

`tests/admission/main.rs` is an auto-discovered integration test binary named
`admission`. Its decision path is:

1. `tests/admission/frontend/mod.rs` calls `regorus::Engine::new()`,
   `set_rego_v0(false)`, and `add_policy`; `tests/admission/admission/mod.rs`
   then calls `get_ast_as_json`. A parse failure is an `anyhow` error whose
   text has the form `"\n--> {file}:{line}:{col}\n ... {kind}: {msg}"` and
   quotes the offending source line. The spike chooses `parse.number` when the
   text contains `invalid number`, and `parse.syntax` otherwise.
2. `tests/admission/ast/` (about 2,600 lines) is the closed decoder. It turns
   the JSON into a Polean AST with validated spans, and returns a `Fault` with
   an `ast.*` code for an unknown tag, an unknown or missing key, a wrong type,
   a wrong arity, or a bad span. `expr_variants.rs` is the decoder's own
   expression tag and key table. `count.rs` is not part of the decoder; it
   counts the decoded tree for the inventory. The AST keeps a quoted string
   distinct from a raw string, and a dot reference distinct from a bracket
   reference. `ast.source_mismatch` means the `contents` the frontend echoed
   differ from the source.
3. `tests/admission/admission/walk/` (about 520 lines) is the profile walk. It
   reads the package, import, rule name, and default from a `Profile` loaded
   from `contracts/profile.json` at run time. It checks package, import,
   default, order, limits, heads, bodies, literal kinds, modifiers, and
   operators, and names each atom by rendering both operands to text and
   looking the string up in a six-entry table.
4. `tests/admission/recognizer/` (about 2,000 lines) renders the canonical
   token sequence for the walk's result and calls
   `kernel::recognize(src, toks, needs_newline) -> Result<Vec<usize>, usize>`.
   `Ok` gives each token's start offset. `Err` gives the offset where
   recognition stopped, which an unverified classifier turns into
   `trivia.metadata`, `trivia.byte`, or `token.mismatch`.

The kernel under `tests/admission/recognizer/kernel/` (925 lines; `mod.rs` is
399) is written inside `verus!`. Its `requires` says every token is non-empty
and there is one line-feed flag per token; nothing checks that for a caller
outside `verus!`. Its `ensures` says that `Ok` implies
`decomposes_at(src, toks, offsets)`. The specification, in
`verus/admission_spec.rs`, defines that predicate as: one offset per token;
every token non-empty and present at its offset; permitted trivia before the
first token; for each later token, the previous token's end strictly less than
its start with permitted trivia between; and permitted trivia after the last
token. The predicate `trivia` is opaque and context-sensitive: whether a byte
is permitted can depend on the bytes after it. The proof root is
`verus/admission_recognizer.rs`, which includes `kernel/mod.rs` by `#[path]`;
the kernel in turn includes `verus/admission_spec.rs`,
`verus/admission_spec_completeness.rs`, and `verus/admission_lemmas.rs` by
`#[path]`, without `cfg` gating. `scripts/check_verus_controls.py` stages the
proof directory and the kernel directory (`KERNEL_DIR`) for each control.
`lemma_no_hidden_bytes` and `lemma_no_metadata_outside_tokens` are proved but
are not called from any executable path; the second assumes no token contains
`#`.

The spike's vocabulary, in `tests/admission/corpus/manifest.rs`, is a `Stage` of
`Parse`, `Serialize`, `Decode`, `Profile`, or `Recognizer`, and a `ReasonCode`
with 28 variants: `package.shape`, `import.shape`, `default.shape`, `rule.head`,
`rule.body`, `literal.kind`, `with.modifier`, `expr.kind`, `operator.kind`,
`atom.unknown`, `rule.limit`, `body.limit`, `module.target`, `order.shape`,
`trivia.metadata`, `trivia.byte`, `token.mismatch`, `parse.syntax`,
`parse.number`, `ast.unknown_tag`, `ast.unknown_key`, `ast.missing_key`,
`ast.type`, `ast.arity`, `ast.span`, `ast.module_count`, `ast.source_mismatch`,
and `ast.serialize`.

The corpus is `examples/admission/manifest.json`: 106 JSON lines, 21 admitted
and 85 rejected (11 at parse, 66 at the walk, 8 at the recognizer). Expected
outcomes name a stage and a code. They record no spans.

Supporting harnesses: `inventory/` walks the typed Regorus AST to show that all
46 node kinds are observed; `ast_mutations/` generates 79,181 structural
mutants of the AST JSON, all of which the decoder refuses; `compile_fail/`
copies the repository under the target directory and proves that two protected
exhaustive matches, named by path in its `PROTECTED` list, stop the build when
a variant is unhandled; `properties/` holds four property tests, one of which
swaps the renderer's profile to show a wrong rendering is refused;
`observations/` and `ast_mutations/` each hold one `insta` snapshot. Several
spike test files use helpers from the test binary: `crate::corpus::read_text`,
`crate::corpus::BASELINE`, and `crate::support::profile`.

### Gates

The Makefile targets, verified at `561ca1d`:

- `make check-fmt` runs `cargo fmt --all -- --check` and `mdtablefix --check`.
- `make typecheck` runs `cargo check --all-targets --all-features` with
  warnings denied, so unused crate-private code fails it.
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
  shows the proof can fail. There are 27 today, five for admission.
  `make verus` needs `make install-verus` once, which downloads the pinned
  release. It is not in `make all`; `.github/workflows/proofs.yml` runs it when
  a path in its filter changes, and the filter names
  `tests/admission/recognizer/kernel/**`. `.github/workflows/toolchain.yml` has
  the same entry.
- `make test-scripts` runs `python3 -m pytest scripts/tests` and needs Python
  3.14.
- `make toolchain-smoke` needs `make tools`, Python 3.14, and the network.
- `make audit` runs `cargo audit`. No workflow runs it, and there is no
  `deny.toml`.

Kani, a bounded model checker for Rust, is not configured in this repository:
there is no `tools/kani`, no `cfg(kani)`, and no Makefile target.

Test conventions in use: unit tests beside their module in a `tests` submodule
or a `*_tests.rs` file; `rstest` 0.27.0 for fixtures and tables; `rstest-bdd`
0.6.0 with `#[scenario(path = ..., name = ...)]`, a state struct deriving
`ScenarioState` with `Slot<T>` fields, and an `include_str!` of the feature
file so Cargo tracks it (a `Scenario Outline` must have an `Examples` table);
`googletest` 0.14.3 matchers for structural assertions; `pretty_assertions`
1.4.1 for equality; `insta` 1.49.0 for snapshots, reviewed with
`cargo insta review`; `proptest` 1.12.0 with explicit
`FileFailurePersistence::Direct` regression files.

### Documents and skills to read

- `docs/technical-design.md` §§1, 1.1, 4.1, 5.1, 6, 6.1, 8, 10, and 12.1.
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
  `arch-decision-records`, `arch-supply-chain`, `addressing-whitaker-findings`,
  `en-gb-oxendict`, `codegraph-mcp` for navigation, and `commit-message`. The
  `kani` skill was consulted and its "do not apply" rule is why Kani is not
  used (D8).

### Budget survey

Two earlier plans are comparable. Roadmap 1.2.2 budgeted 40 files and about
4,000 net lines and finished at 96 files and 14,072 lines, because the corpus,
the mutation sweep, and the proof were under-counted; the overrun was accepted
after the fact. Roadmap 2.1.1 surveyed first, budgeted 8,000 net code lines
with per-milestone figures, and finished near 7,100; its one breach was 5% on
the first milestone, from under-counted named behaviours. The lesson applied
here is to count named behaviours, not files.

Estimate of new work, in net lines: span and diagnostic types with tests, 600;
Regorus adapter, decoder spans, and their tests, 1,000; recognizer promotion
and control retargeting, 600; operand-shape table, token and header tables,
walk adaptation to `Policy`, renderer, pipeline, fault injection, feature file
and steps, and spike retirement, 1,300; source map, layout, span module,
lemmas, controls, properties, and manifest needles, 1,200; code documentation,
100. The sum is 4,800. The 6,500 limit adds 35%, the 2.1.1 overrun ratio
rounded up.

About 30 tracked files sit in the spike directories that move or are deleted,
and `tests/admission/` has 53 in all. With new sources, tests, at most 20
fixtures, documents, and configuration, the estimate is 110 to 120 changed
paths; the limit is 140. Configuration is the manifest, the lock file, the
audit workflow of about 40 lines, and two path-filter entries in each of two
workflows. Documentation is one ADR of about 250 lines and edits to ten live
documents.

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
  (`TD-2`), §§1.1 and 12.1 for the general direction (`TD-1.1`), and obligation
  `V8` in §10.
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
- `REQ-general`: profile-neutral layers stay profile-neutral, and nothing
  presents the v0 adapter as the extension point (`TD-1.1`; C8).
- `REQ-claims`: admission is claim 1 only (`TD-2`; ADR 0002; C9).

Gaps between the tree and those requirements:

- `GAP-production`: no admission exists in `src/`.
- `GAP-ir`: the spike produces `Vec<Vec<String>>`, not `Policy`.
- `GAP-identity`: the spike matches atoms by rendered text.
- `GAP-span`: decoder faults, absent constructs, and internal failures have
  no span.
- `GAP-echo`: the spike's `Rejection.detail` and `Fault` text are free text
  that interpolates JSON keys and tags.
- `GAP-internal`: an internal failure is reported as `atom.unknown`.
- `GAP-map`: no source map exists for an admitted policy.
- `GAP-dup`: once production admission exists, the spike duplicates it.

Trace, from requirement through milestone to evidence:

```plaintext
N1, SC6 -> TD-6.1 -> REQ-conjunction -> EP-M4 ->
  pipeline_tests::{frontend_faults_map_to_their_stage_and_code,
  decoder_faults_reject_at_the_decode_stage};
  pipeline_tests::walk::a_lying_frontend_is_refused
TD-4.1  -> REQ-identity  -> EP-M4 -> atoms_tests::exactly_six_pairs_map; feature "Each comparison maps to its atom"
TD-4.1  -> REQ-reverse   -> EP-M4 -> corpus atom/reversed-*.rego; feature "Reversed operands are unsupported"
TD-4.1  -> REQ-metadata  -> EP-M3, EP-M5 -> feature "A metadata annotation is refused although the frontend drops it"; L-admitted-bytes
TD-6.1  -> REQ-unknown   -> EP-M2, EP-M4 -> ast_mutations sweep with spans;
  pipeline_tests::decoder_faults_reject_at_the_decode_stage
TD-6.1  -> REQ-span      -> EP-M1, EP-M2, EP-M5 -> manifest needles for all rejected entries; INV-total
TD-6.1  -> REQ-sidecar   -> EP-M5 -> tests/admission/properties/source_map.rs::trivia_changes_the_map_not_the_policy; L-span-*
ADR0005 -> REQ-closed    -> EP-M1 -> snapshot reason_code_table
TD-6.1  -> REQ-complete  -> EP-M2, EP-M3 -> inventory (46 kinds); K-contract
TD-1.1  -> REQ-general   -> EP-M1..EP-M4 -> layering::neutral_modules_name_no_atom_or_profile_adapter
TD-2    -> REQ-claims    -> EP-M1, EP-M6 -> ADR 0010; users' guide; Rustdoc wording review
```

Reconciled at `EP-M6` (2026-12-19): `GAP-production`, `GAP-ir`, `GAP-identity`,
and `GAP-dup` closed by `EP-M4`; `GAP-span` by `EP-M1`, `EP-M2`, and `EP-M5`;
`GAP-echo` by `EP-M1`, `EP-M2`, and `EP-M4`; `GAP-internal` by `EP-M1` and
`EP-M5`; and `GAP-map` by `EP-M5`. The layering test's actual name is
`neutral_modules_name_no_atom_or_profile_adapter`, and the metadata scenario's
actual name is "A metadata annotation is refused although the frontend drops
it"; both trace entries were updated (D24).

If a traced item changes, update this block, the milestone, and the evidence
name together, and record the change in `Decision log`.

## Verification plan

Verification is designed with the implementation. The contracts below were
written before the module layout, and the layout in
`Interfaces and dependencies` was changed twice to fit them: the span function
sits behind a verified wrapper so that a proof, not a convention, connects the
kernel's offsets to the spans; and the renderer is total so that one class of
internal failure cannot be written.

### Abstract model

Let `s` be the source, a finite sequence of bytes of length at most 65,536 that
is valid UTF-8 and contains no NUL. Let `P` be the set of `Policy` values.

`render : P -> (T, N, G)` is the canonical rendering of a policy. `T` is a
sequence of byte strings called tokens. `N` is a sequence of Booleans of the
same length, true where the gap before the token must contain a line feed. `G`
is a sequence of _groups_; a group is a pair `(a, b)` of token indices with
`a <= b < |T|`, naming the tokens of one source construct: the package clause,
the import, the default rule, each rule, and each atom.

`decomposes_at(s, T, O)` is the existing kernel predicate, described in
`Context and orientation`.

The span of a group is `span(a, b) = [O[a], O[b] + |T[b]|)`, a half-open byte
range.

`admit : s -> Admitted(p, m) | Rejected(d)`, where `p` is a policy, `m` a
source map, and `d` a rejection. The intended meaning is:

- `Admitted(p, m)` only if the AST JSON decodes under the closed tables, the
  walk maps the decoded module to `p`, and the kernel returns offsets `O` with
  `decomposes_at(s, T, O)` for `(T, N, G) = render(p)`; and then `m` is exactly
  the spans of `G` under `O`.
- Otherwise `Rejected(d)`, where `d.span` is a half-open range inside `s`.

A malformed input is not a precondition violation; it is a rejection.
`PolicySource` has already enforced the cap, UTF-8, and NUL rules, so `admit`
is total on its input type, apart from a panic inside Regorus (C7).

What profile membership rests on. Because the kernel is proved, an admitted
source is, byte for byte, the rendering of `p` with permitted trivia. So claim
1 depends on the kernel proof, on `render` being correct and injective, on the
token table matching the profile, and on `PolicySource`. It does not depend on
Regorus parsing correctly: a frontend that returned the AST of a different
policy would produce a `p` whose rendering the source does not spell, and the
recognizer would refuse. What does depend on Regorus is whether the tokens mean
what the IR says, which is claim 3 and is not addressed here.

### Invariants and lemmas

Verus obligations already proved, to be preserved through promotion:

- `K-contract`: the `requires` and `ensures` of `kernel::recognize`.
- `K-no-hidden-bytes`: `lemma_no_hidden_bytes`.
- `K-no-metadata`: `lemma_no_metadata_outside_tokens`.
- `K-baseline`, `K-canonical-unique`: the baseline witness and uniqueness
  lemmas.

New lemmas, as hypotheses about the proof to be written. Statements may be
refined during `EP-M5`; they may not be weakened below what `REQ-span` and
`REQ-sidecar` need. All are stated in place over `s`, not over a sub-range,
because `trivia` is context-sensitive.

- `L-offsets-monotone` (helper): if `decomposes_at(s, T, O)` and `i < j < |T|`
  then `O[i] + |T[i]| < O[j]`. The definition gives this for adjacent tokens
  only; the lemma is an induction on `j - i`.
- `L-span-bounds`: if `decomposes_at(s, T, O)` and `0 <= a <= b < |T|`, then
  `span(a, b) = [x, y)` satisfies `0 <= x < y <= |s|`.
- `L-span-order`: for groups `(a, b)` and `(c, d)` with `b < c`, the end of
  the first span is strictly less than the start of the second.
- `L-span-nesting`: for `c <= a <= b <= d`, `span(a, b)` lies within
  `span(c, d)`.
- `L-span-partition`: `x` is the start of token `a` and `y` is the end of
  token `b`; and every index `i` with `x <= i < y` lies inside a token `j` with
  `a <= j <= b`, or in the gap before such a token with `a < j`, a gap the
  decomposition already shows to be permitted trivia. A span therefore begins
  and ends on a token and contains that construct's tokens and the trivia
  between them, and nothing else.
- `L-spans-exec`: the executable `spans(offsets, toks, groups)` returns `Some`
  if and only if `offsets` and `toks` have equal length and every group
  satisfies `first <= last < |toks|` with `offsets[last] + |toks[last]|` not
  overflowing; on `Some`, the result has one pair per group and each pair
  equals the specification `span_of` for that group. This is pure arithmetic
  and mentions neither the source nor `decomposes_at`.
- `L-admitted-bytes`: the verified wrapper `recognize_with_spans` checks at
  run time that the token and flag lists have equal length and that every token
  is non-empty, printable ASCII, and free of `#`. If it returns `Ok` then
  `decomposes_at` holds for the returned offsets, every returned span satisfies
  `L-span-bounds`, sibling and nested spans satisfy `L-span-order` and
  `L-span-nesting` for the groups given, `no_metadata_annotation(s)` holds, and
  every byte of `s` is permitted. The last two are today's `K-no-metadata` and
  `K-no-hidden-bytes`, which no executable path invokes; the wrapper makes them
  consequences of the shipped call.

A stretch lemma, outside the Proof tolerance and not required for acceptance:
`s` restricted to `span(a, b)` itself decomposes into `T[a ..= b]`. It needs a
locality induction through the opaque trivia predicates that does not exist.

Invariants established by tests:

- `INV-identity`: over a universe `U` of operand shapes, exactly six ordered
  pairs map to an atom, the map is injective, and no reversed pair maps. `U`
  holds the eleven shapes the profile mentions and near-misses of each kind: a
  bracket reference with a string index for each path segment position, a raw
  string with an admitted value, a `data` root, a path one segment shorter and
  one longer, the string `"true"`, and a wrong literal value.
- `INV-tables`: the operand-shape table, the token table, and the header
  constants (package, import, rule name, default) each agree with
  `contracts/profile.json`, and the two atom tables agree with each other.
- `INV-render-injective`: distinct policies render to distinct token
  sequences.
- `INV-layout`: for every policy, `render` yields the three header groups,
  one rule group per rule, and one atom group per atom, in order, each atom
  group inside its rule group, and `recognize_with_spans` never refuses the
  tokens or groups `render` produces.
- `INV-fail-closed`: every `Err` arm of the pipeline yields `Rejected` with
  the stage named for it, and none yields `Admitted`. The arms are: frontend
  parse refusal; number refusal; serialization failure; each decoder fault
  class; each walk rejection; `Rule::new` and `Policy::new` errors; kernel
  refusal; wrapper refusal of tokens or groups; and span narrowing failure.
- `INV-lying-frontend`: given the AST JSON of policy A and the canonical
  source of a different policy B, admission rejects.
- `INV-total`: for every `PolicySource`, `admit` returns without panicking; a
  rejection's span satisfies `start <= end <= |s|` on character boundaries; an
  admission's offsets satisfy an independent witness.
- `INV-sidecar`: sources that differ only in permitted trivia yield equal
  `Policy` values and equal canonical bytes.
- `INV-span-text`: for an admitted source, each atom span spells that atom's
  text in `contracts/profile.json` with only permitted trivia between its
  tokens and nothing outside them.
- `INV-no-echo`: `Rejection` is `Copy` and holds only a code, a span, and a
  basis, so it cannot own source text; its `Display` output is a function of
  those three values alone.
- `INV-parse-code`: the choice between `parse.number` and `parse.syntax`
  cannot be steered by source text.
- `INV-disposition`: `Disposition` is a function of `Stage` alone, and every
  `ReasonCode` belongs to exactly one stage.
- `INV-neutral`: no profile-neutral module names a tenant-write atom or
  `tenant_write`, and nothing under `src/` names `regorus::unstable` or
  `get_modules`.
- `INV-engine`: admission parses as Rego v1.

### Axioms (trusted, not verified here)

- `AXIOM-verus`: the pinned Verus release, Z3, and `vstd` are sound for the
  constructs used. Source: ADR 0008. Boundary: every Verus obligation.
- `AXIOM-std`: `core` and `alloc` behave as documented.
- `AXIOM-regorus-terminates`: `Engine::add_policy` and `get_ast_as_json`
  return or panic; they do not corrupt memory. Source: Regorus is safe Rust at
  the API used. Boundary: `src/frontend/regorus.rs`.
- `AXIOM-regorus-span`: Regorus span `start` and `end` are byte offsets into
  the source. Source: reading of `lexer.rs` in the pinned crate; not documented
  upstream. Boundary: only the spans of walk rejections and decoder faults,
  labelled `Frontend`. D7 keeps admitted source maps independent of it.
- `AXIOM-translation-open`: nothing here shows that Regorus, or OPA, gives the
  admitted tokens the meaning the Polean model gives the IR. That is claim 3.
  It remains open and is stated as open.

Regorus parsing the source faithfully is deliberately not an axiom of claim 1;
see "What profile membership rests on". It is known to be false in one case, an
embedded NUL, which `PolicySource` excludes.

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
  before and after `EP-M3`, with zero errors, and all five admission controls
  still fail for their named reasons. Non-vacuity: `K-baseline` is an inhabited
  instance; the existing controls are the mutations.
- Obligation: `L-offsets-monotone`, `L-span-bounds`, `L-span-order`,
  `L-span-nesting`, `L-span-partition`, `L-spans-exec`, `L-admitted-bytes`.
  Method: Verus proof. Rationale: the claims hold for every source and policy,
  build on a proved predicate, and concern a small pure function. The roadmap's
  "with byte spans" is a contract every later diagnostic relies on, and the
  wrapper is the only thing that ties the kernel's offsets to the spans by
  proof. Domain: any `s`, `T`, `O` with `decomposes_at`; any group list.
  Artefact: `src/frontend/recognizer/spans.rs` inside `verus!`; lemmas in
  `verus/admission_spans.rs` and its `spec`, `lemmas`, and `witnesses` child
  modules. The proof root gains a second `#[path]` module for `spans.rs`;
  `KERNEL_DIR` in the control script and the workflow filters widen to
  `src/frontend/recognizer/**`, so the new file is staged, scanned for
  forbidden constructs, and watched. The kernel's `mod spec` becomes visible to
  its sibling (C11 permits this). `EP-M0` Q4 confirms the wiring. Evidence:
  red, the lemmas are stated with empty bodies and `make verus` reports
  "postcondition not satisfied" for each; green, `make verus` verifies them,
  and the admission root's count rises above the `EP-M3` baseline. Non-vacuity:
  witness lemmas instantiate, from `K-baseline`, the package span `[0, 13)`, a
  rule group with a nested atom group, and two sibling atoms, so the
  antecedents of bounds, nesting, and order are inhabited. An executable unit
  test exercises the `Some` and each `None` path of `spans`. New negative
  controls, each of which must fail with a named message:
  - in the specification, weaken the strict `<` between adjacent tokens to
    `<=`; `L-span-order` must fail;
  - in the specification, drop the non-empty-token clause; `L-span-bounds`
    must fail on `x < y`;
  - in the specification, drop the token-presence clause; `L-span-bounds`
    must fail on `y <= |s|`;
  - in `spans`, drop `+ |toks[last]|`; `L-spans-exec` must fail;
  - in `spans`, replace the `first <= last` check with `true`; the "if and
    only if" must fail;
  - in `spans`, return `None` always; the "if and only if" must fail;
  - in the wrapper, drop the `#` check; `L-admitted-bytes` must fail.
- Obligation: `INV-identity`.
  Method: exhaustive enumeration in one `rstest`-driven unit test. Rationale:
  the domain is a few hundred ordered pairs; enumeration is complete and needs
  no solver. This is the evidence a bounded model checker would give. Domain:
  `U x U`, with `U` built by the test from AST node constructors, not from the
  table under test. Artefact: `src/frontend/tenant_write/atoms_tests.rs`, test
  `atoms_tests::exactly_six_pairs_map`. Evidence: the test names the six
  expected pairs literally and asserts that every other pair maps to `None`.
  Non-vacuity: seeded fault, making the lookup try both operand orders; the
  test must fail on the six reversed pairs. Second seeded fault, ignoring the
  reference kind; it must fail on the bracket near-misses. Revert both.
- Obligation: `INV-tables`.
  Method: unit tests that read `contracts/profile.json` with `include_str!`.
  Domain: the six atoms and the four header values. Artefact:
  `src/frontend/tenant_write/contract_tests.rs`. Evidence: each atom text in
  the contract, split by the test's own whitespace rule, equals the token
  table's entry; the operand-shape table rendered by the test's own printer
  equals the same text; the header constants equal the contract's `package`,
  `import`, `entrypoint`, and `default`. Non-vacuity: seeded fault, changing
  `"write"` to `"read"` in one table; the contract test and the agreement test
  must both fail.
- Obligation: `INV-render-injective`, `INV-layout`, `INV-sidecar`,
  `INV-span-text`, `INV-total`. Method: `proptest`. Domain: for the first four,
  the existing generator in `tests/admission/properties/case.rs` (0 to 16
  rules, 1 to 16 atoms, six gap kinds). For totality, three generators:
  arbitrary UTF-8 up to 512 bytes; canonical sources with one token-level
  mutation (delete, duplicate, swap, or replace a token; insert a byte into a
  gap); and canonical sources unchanged. Each run counts outcomes and fails
  unless it saw at least one admission, one parse rejection, one walk
  rejection, and one recognizer rejection. Decode, serialize, and internal
  stages are unreachable through the public function and are covered by fault
  injection instead. Artefact: `tests/admission/properties/`. Oracle:
  `recognizer::confirm`, which shares the kernel's rules and none of its
  control flow; for sidecar, the policy the generator started from; for span
  text, the contract file, matched token by token with permitted trivia between
  the tokens. Evidence: red before `admit` exists; green after. Regression
  files are committed beside the tests with `FileFailurePersistence::Direct`.
  Non-vacuity: the swapped-renderer property is kept in a new form, the tokens
  of a policy `q` different from `p` never recognize a source of `p`; a seeded
  off-by-one in the layout must fail `INV-span-text` (the 2026-12-19 delivery
  repair records that red run).
- Obligation: `INV-fail-closed`, `INV-lying-frontend`, `INV-parse-code`.
  Method: fault injection through the `pub(crate)` frontend seam, in unit tests
  inside the crate. Domain: one case per `Err` arm listed under
  `INV-fail-closed`; one lying frontend; and, for the parse code, a
  syntax-error source whose offending line contains the text `invalid number`.
  Artefact: `src/frontend/tenant_write/pipeline_tests.rs` and
  `src/frontend/regorus_tests.rs`. Evidence: each case asserts the stage, the
  code, the disposition, the span basis, and that the result is `Err`.
  Non-vacuity: the same harness admits the baseline with no fault injected; the
  planted-phrase case must yield `parse.syntax` and would yield `parse.number`
  under the spike's substring rule.
- Obligation: `INV-disposition`, `INV-no-echo`, `REQ-closed`.
  Method: one `insta` snapshot of the full table of code, stage, disposition,
  and message; an exhaustive match the compiler checks; and a unit test that
  two rejections equal in code, span, and basis display identically. Artefact:
  `src/frontend/diagnostic_tests.rs`, snapshot under `src/frontend/snapshots/`.
  Non-vacuity: adding a variant without a table row fails to compile.
- Obligation: `INV-neutral`, `INV-engine`, C6.
  Method: an integration test that reads the neutral modules' sources and
  searches for the atom names, `tenant_write`, `regorus::unstable`, and
  `get_modules`; and a corpus fixture that parses as Rego v1 and is rejected by
  the profile walk for its missing import, while a v0-configured engine refuses
  to parse it. Artefact: `tests/admission/layering.rs`; one fixture under
  `examples/admission/`. Non-vacuity: the same search finds the atom names under
  `tenant_write`.

### Formal verification decision

Verus is warranted in two places. The recognizer kernel is already verified,
and promotion must not lose that. The span derivation and its wrapper are new
contractual logic with a universal claim, a pure kernel, and a proved premise
to build on; their correctness is what "fail closed with byte spans" rests on,
and the wrapper turns two lemmas that were proved but unused into properties of
the shipped call.

Verus is not warranted for the rest. The atom mapping is a six-row table over a
small finite domain, which enumeration covers completely. The token invariants
are checked at run time inside the verified wrapper, which is stronger than a
test. The decoder is table-driven control flow whose risk is an omitted case,
which the 46-kind inventory, the compile-fail guard, and the mutation sweep
address better than a specification that would restate the tables. The walk and
renderer are trusted by ADR 0005 and tested; the recognizer bounds what a wrong
walk can do, and `INV-render-injective` and `INV-tables` bound what a wrong
renderer can do. Diagnostic formatting, the adapter, and the pipeline are
plumbing.

Kani is not introduced. Its natural target here, the atom table, is fully
enumerable by an ordinary test, and the span property is unbounded, which is
Verus's domain. A second prover toolchain, with pins and a CI lane, would add
no guarantee.

Proofs do not replace tests. The Verus results are about byte decomposition and
span arithmetic. They say nothing about whether the walk chose the right atom,
whether the renderer chose the right tokens, or what Rego means by them; the
corpus, the properties, and the behaviour tests cover the first two through the
public function, and the third is out of scope.

### Suggested BDD features

Proposed file: `tests/admission/features/policy_admission.feature`, bound in
`tests/admission/bdd.rs` with `rstest-bdd`. It replaces
`admission_feasibility.feature`. The baseline, metadata, and parenthesis
scenarios carry over. The spike's step "the AST walk alone admits it" does not,
because the public function does not expose the walk on its own; the fact it
showed, that the recognizer and not the walk catches those sources, is now
shown by the rejection's stage.

```gherkin
Feature: Admission of polean.tenant-write.v0 sources

  Admission decides profile membership only. It proves no requirement and
  says nothing about translation, any runtime, or tenant isolation.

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
    And the atom span covers exactly the comparison

    Examples:
      | comparison                                    | atom          |
      | input.subject.tenant == input.resource.tenant | same_tenant   |
      | input.action == "write"                       | write_action  |
      | input.subject.role == "admin"                 | admin_role    |
      | input.subject.id == input.resource.owner      | owns_resource |
      | input.resource.locked == true                 | locked        |
      | input.resource.locked == false                | unlocked      |

  Scenario Outline: Reversed operands are unsupported
    Given a one-rule source whose only comparison is <reversed>
    When the library admits it
    Then it is rejected at the profile stage with code atom.unknown
    And the disposition is unsupported
    And the span covers exactly the comparison on a frontend basis

    Examples:
      | reversed                                      |
      | input.resource.tenant == input.subject.tenant |
      | "write" == input.action                       |
      | "admin" == input.subject.role                 |
      | input.resource.owner == input.subject.id      |
      | true == input.resource.locked                 |
      | false == input.resource.locked                |

  Scenario: A metadata annotation is refused although the frontend drops it
    Given the baseline source preceded by a METADATA comment block
    When the library admits it
    Then it is rejected at the recognizer stage with code trivia.metadata
    And the span starts at the comment's first byte on a recognizer basis

  Scenario: A parenthesized comparison is refused although the frontend drops it
    Given the baseline source with one comparison wrapped in parentheses
    When the library admits it
    Then it is rejected at the recognizer stage with code token.mismatch
    And the span starts at the opening parenthesis

  Scenario: A byte the profile does not permit is refused
    Given the baseline source with a non-ASCII character in a comment
    When the library admits it
    Then it is rejected at the recognizer stage with code trivia.byte
    And the span covers the whole character

  Scenario: An unsupported construct in an unreachable rule is refused
    Given the baseline source followed by a rule that uses not
    When the library admits it
    Then it is rejected at the profile stage with code literal.kind
    And the span lies inside the added rule

  Scenario: A seventeenth rule is refused
    Given a source with seventeen admitted rules
    When the library admits it
    Then it is rejected at the profile stage with code rule.limit

  Scenario: A missing default has no locus
    Given the baseline source without its default rule
    When the library admits it
    Then it is rejected at the profile stage with code default.shape
    And the span is the whole source

  Scenario: A source the pinned frontend cannot parse is invalid input
    Given a source that is not Rego
    When the library admits it
    Then it is rejected at the parse stage with code parse.syntax
    And the disposition is invalid input
    And the span is the whole source

  Scenario: Spacing changes the source map and not the policy
    Given the baseline source and a copy with extra blank lines and comments
    When the library admits both
    Then the two policies and their canonical bytes are equal
    And the two source maps differ
```

Three cases cannot be written against the public function, because the real
frontend never produces them: an unknown AST node, a serialization failure, and
an internal inconsistency. They are covered by the in-crate fault injection
tests and the mutation sweep, and are named here so that their absence from the
feature file is deliberate.

## Out of scope

- The `check` command, configuration, exit codes, and result JSON (2.1.4).
- The request decoder (2.1.3).
- Lean semantics, the finite checker, and fixed-data proof jobs (2.2.x).
- OPA or Regorus evaluation, replay, and the divergences recorded in the
  feasibility record §7 (2.3.2), and hostile-source coverage (4.2.3).
- Evidence binding and source digests (4.1). `Admitted` is not bound to its
  source.
- The Rego printer and `import(render(p)) = p` (technical design §7, `V9`).
- Any proof or test of translation correspondence or policy equivalence
  (claim 3), of runtime correspondence (claim 4), or of execution isolation.
- The compositional IR and general pure Rego of technical design §5.1 and
  ADR 0009. This plan keeps their path open (C8) and builds none of it.
- A Regorus upgrade, any change to a toolchain pin, and a `deny.toml`. The
  audit workflow is in scope (D15).
- Rewriting the 1.2.2 corpus. Entries gain expected spans; none is removed,
  and an entry's expected stage and code change only with a recorded decision.
- Completed roadmap items 1.2.2 and 2.1.1. Their evidence is reused, not
  repeated.

## What the owner alone must decide or run

1. Approve or revise this plan. Expected result: an explicit instruction to
   implement, or requested changes. Nothing is implemented before that.
2. Decide, under roadmap 2.1.4 and not here, whether
   `contracts/result.schema.json` should state that `source_end_byte` is
   exclusive. This plan fixes half-open spans in the library and leaves the
   contract untouched (C2).
3. Merge the pull request. The agent does not merge without authorization.

Decided on 2026-12-17, and no longer open:

- ADR 0010's five decisions are accepted (D14).
- `docs/references.md` was listed in the brief by mistake; ignore it.
- A workflow that runs `make audit` is wanted (D15).
- The two D25 departures — the C13 security-only dependency exception and the
  EP-M5 overrun — were approved on 2026-12-20, limited to those departures.

No step needs a human at a keyboard. `make verus` needs the pinned release,
installed once with `make install-verus`, which uses the network; the
`scrutineer` agent can run both.

## Plan of work

Each milestone follows Red-Green-Refactor: write the smallest test that states
the missing behaviour, run it and see it fail for the stated reason, make the
smallest change that passes it, then tidy with the focused test and gates
green. Commit after each coherent step, with every applicable gate run first.
At the end of each milestone, record its commit in `Progress`, measure it
against `Tolerances`, and record the conformance check.

Every milestone must leave `make typecheck`, `make lint`, and `make test`
green. That is why each promoted layer is public or has a production caller
from the moment it lands: warnings are denied, so unused crate-private code
does not compile.

### `EP-M0` feasibility probe (prototype, not kept)

Purpose: settle named uncertainties before budgets are spent. The probe is a
scratch test module, `tests/admission/probe_2_1_2.rs`, declared in
`tests/admission/main.rs`, plus a scratch copy of the repository under
`target/probe-2-1-2/`, made the way the compile-fail guard makes its copy.
`target/` is ignored by Git and by CodeGraph, and the copy uses the shared
Cargo cache. Both are deleted at the end; only transcripts, recorded in
`Artefacts and notes`, are kept. Nothing under `src/` changes in the worktree.

- Q1 (C4, `INV-parse-code`). For each of the 11 parse-rejected corpus entries
  and for one fixture per frontend limit (a line over 1,024 columns, the
  line-count limit, the nesting-depth limit), print only the final line of the
  Regorus error text. Decision: record the exact final lines that mean a number
  refusal as the static strings C4 permits. If any final line contains source
  text, there is no safe rule; drop the distinction, map every parse refusal to
  `parse.syntax`, and record the change to the two affected manifest entries as
  a decision.
- Q2 (D7, observation only). For each of the 21 admitted entries, compare the
  decoded AST span of every comparison with the span derived from recognizer
  offsets, and record whether they agree. No decision depends on it; it tells
  later readers whether `Frontend` spans and recognizer spans coincide.
- Q3 (R1, R2, R5). In the scratch copy, move `regorus` to `[dependencies]`;
  record `cargo tree -e no-dev -e features` and the `Cargo.lock` difference.
  Move `tests/admission/ast/` (without `count.rs`) and
  `tests/admission/recognizer/kernel/` under `src/frontend/`, make the minimum
  edits to compile, and record the Clippy and Whitaker findings by lint,
  whether the kernel's ungated specification modules compile in the library
  target, and the result of `make verus` with the proof root and control script
  re-pointed. Decision: go if the lock file gains no crate, the proof count is
  unchanged, and the findings can be cleared within the churn tolerance using
  only the edits C11 permits; otherwise stop and escalate with the measurements.
- Q4 (R3). In the scratch copy, add an empty `spans.rs` beside the kernel
  with one verified function whose `ensures` mentions `decomposes_at`, wire it
  into the proof root, and run Verus. Decision: record the working `#[path]`
  and visibility arrangement for `EP-M5`; if none works without changing a
  kernel body or contract, stop and escalate.

Acceptance: the answers and transcripts are in this plan; the probe file and
scratch copy are gone; `git status` shows only this plan changed.

### `EP-M1` span and diagnostic vocabulary; ADR 0010 written

Requirements: `REQ-span`, `REQ-closed`, `REQ-general`, `REQ-claims`; gaps
`GAP-echo`, `GAP-internal`. Decisions D5, D6, D9, D11.

Add `pub mod frontend;` to `src/lib.rs` and create `src/frontend/mod.rs`,
`src/frontend/span.rs`, and `src/frontend/diagnostic.rs` with the types in
`Interfaces and dependencies`. Move the `Stage` and `ReasonCode` vocabulary out
of `tests/admission/corpus/manifest.rs`, keep all 28 wire names, add the
`Internal` stage and `internal.inconsistency`, and re-point the manifest loader
at the production types in the same commit. The spike still compiles: its own
`Rejection`, with `detail`, holds production `Stage` and `ReasonCode` values
until `EP-M4` deletes it.

Red: add `pub mod frontend;` first, then unit tests in
`src/frontend/span_tests.rs` and `src/frontend/diagnostic_tests.rs` for span
construction (ordered, bounded, on character boundaries, refusing a range that
splits a character, refusing an offset above `u32::MAX`), for the wire-name
round trip over all 29 codes, for `INV-disposition`, for `INV-no-echo`, and the
snapshot `reason_code_table`. They fail to compile because the types do not
exist. Green: the types. Refactor: Rustdoc with one example on `Rejection`.

Write
`docs/adrs/adr-0010-promote-admission-to-production-with-a-diagnostic-sidecar.md`
with status `Accepted` and the date 2026-12-17 (D14), and add it to
`docs/contents.md`. It records D2, D4, D5, D6, D7, D10, and D11, the trust
statement from "What profile membership rests on", and what stays trusted: the
walk, the renderer, the classifier, and Regorus for the meaning of the tokens.

### `EP-M2` Regorus adapter and closed AST decoder promoted

Precondition: ADR 0010 written as accepted, with none of its five decisions
reopened (D14). Requirements: `REQ-unknown`, `REQ-complete`, `REQ-general`; gaps
`GAP-production`, part of `GAP-span`. Decisions D2, D3.

1. Move `regorus` to `[dependencies]`. Create `src/frontend/regorus.rs` with
   the `pub(crate)` trait `AstProvider`, its implementation `Pinned` (C6), and
   the one permitted message read (C4).
2. Move `tests/admission/ast/` to `src/frontend/ast/` with `git mv`,
   including `expr_variants.rs`. Move `count.rs` to
   `tests/admission/inventory/count.rs` and change the matching entry of
   `PROTECTED` in `tests/admission/compile_fail/mod.rs` to that path. Move
   `ast/tests.rs` to `tests/admission/ast_tests.rs`, where it keeps using the
   corpus helpers and calls the public decoder.
3. Replace the decoder's `Span` on nodes with `ByteSpan`; line and column are
   still decoded and type-checked, and are not exposed. Replace `Fault`'s text
   with a code and a span: the innermost validated enclosing span, or the whole
   source.
4. Add
   `pub fn frontend::parse_module(&PolicySource) -> Result<ast::Module, Rejection>`
   and its `pub(crate)` twin taking an `AstProvider`. This is the production
   caller of the adapter and the decoder. It is profile-neutral and returns a
   decoded module, not an admission.
5. Re-point `tests/admission/admission/`, `ast_mutations/`, `inventory/`, and
   `compile_fail/` at `polean::frontend`.

Red: a unit test that a decoder fault inside the first rule body reports that
rule's span on a `Frontend` basis, one that a fault at module level reports the
whole source, the fault-injection cases for parse, number, and serialization,
and the planted-phrase case for `INV-parse-code`. The mutation sweep is
extended to assert a span within the source on every mutant. Green: thread the
enclosing span through the decoder. Refactor: clear the lint findings measured
in Q3 without changing a table.

Record the dependency inventory from `cargo tree -e no-dev`, including build
scripts and the path by which `rand` is reached, in `Artefacts and notes`. Add
a test to `tests/toolchain/` that the manifest still requests exactly
`default-features = false` and `["ast", "std"]` under `[dependencies]`. Add the
frontend-limit fixtures from Q1 and the v0-sensitive fixture for `INV-engine`.
Add `.github/workflows/audit.yml` as D15 describes; `make lint` checks it with
`yamllint` and `actionlint`. Run `make audit` and `make toolchain-smoke`.

### `EP-M3` recognizer and its proof promoted

Requirements: `REQ-metadata`, `REQ-complete`. Risk R2. Constraint C11.

Record the verified-obligation count for `verus/admission_recognizer.rs` from
`make verus` on the tree as `EP-M2` left it. Then, in one commit:

- Move `tests/admission/recognizer/kernel/` to
  `src/frontend/recognizer/kernel/`, `witness.rs` to
  `src/frontend/recognizer/witness.rs`, and the refusal classifier out of the
  spike's `recognizer/mod.rs` into `src/frontend/recognizer/classify.rs`, where
  it returns a production `Rejection` on a `Recognizer` basis.
- Keep `lexer.rs`, `faults.rs`, `tests.rs`, and `render.rs` under
  `tests/admission/recognizer/`. The spike's renderer still produces tokens
  from the spike's rule list and now calls
  `polean::frontend::recognizer::recognize`. `tests.rs` and `faults.rs` keep
  their corpus and profile helpers.
- Update the `#[path]` in `verus/admission_recognizer.rs`, `KERNEL_DIR` in
  `scripts/check_verus_controls.py`, the stale "test code" comments in the
  kernel and the proof root, and the path-filter entries in
  `.github/workflows/proofs.yml` and `.github/workflows/toolchain.yml`, which
  become `src/frontend/recognizer/**`.

Red: `make verus` fails because the proof root's path is stale, and the
integration tests fail to compile because the kernel has moved. Green: the path
updates. No refactor of the kernel.

Acceptance includes `make verus` with the recorded obligation count and all 27
controls failing as declared, and `make test-scripts`.

### `EP-M4` profile walk, renderer, and `admit`; spike decision path retired

Requirements: `REQ-conjunction`, `REQ-identity`, `REQ-reverse`; gaps `GAP-ir`,
`GAP-identity`, `GAP-dup`. Decisions D1, D4, D10, D11.

Create `src/frontend/tenant_write/` with `mod.rs`, `walk.rs`, `body.rs`,
`atoms.rs`, `tokens.rs`, and `render.rs`.

1. `tokens.rs` holds the header constants and the byte-token table;
   `atoms.rs` holds the operand-shape table and
   `atom_for(&Expr, &Expr) -> Option<Atom>`.
2. Move the walk from `tests/admission/admission/walk/`. It reads the header
   constants instead of a run-time `Profile`, uses `atom_for` instead of the
   string table, builds `Policy` with `Rule::new` and `Policy::new`, and
   returns a production `Rejection`: the offending node's span on a `Frontend`
   basis, or the whole source for an absent construct.
3. `render.rs` is the renderer re-based on `&Policy`. It is total: every
   `Atom` has tokens, so it returns no error.
4. `tenant_write::admit` and `pub(crate) admit_with` run the pipeline:
   `parse_module`, the walk, the renderer, the kernel, and on refusal the
   classifier. `Admitted` holds the policy only at this milestone.
5. Delete `tests/admission/admission/` and the spike's
   `recognizer/mod.rs` and `recognizer/render.rs`. Re-point `corpus/`, `bdd.rs`,
   `properties/`, and `observations/` at `tenant_write::admit`,
   `tenant_write::canonical_tokens`, and `recognizer::confirm`. Replace
   `admission_feasibility.feature` with `policy_admission.feature`, without the
   source-map steps, which arrive in `EP-M5`.
6. Add five corpus fixtures so each of the six atoms has a reversed-operand
   entry, with manifest lines expecting `atom.unknown`.

Red, in order: `atoms_tests::exactly_six_pairs_map` and the contract tests fail
to compile; then the pipeline fault-injection tests, including
`lying_frontend_is_refused`; then the feature file's scenarios. Green: the
tables, the walk, the pipeline. Refactor: delete any spike helper nothing now
calls.

Seeded faults for non-vacuity, each observed and reverted: the two under
`INV-identity`, and the one under `INV-tables`.

### `EP-M5` source map, span proofs, and expected spans

Requirements: `REQ-span`, `REQ-sidecar`; gaps `GAP-map`, the rest of
`GAP-span`. Decisions D7, D13.

1. State the seven lemmas in `verus/admission_spans.rs` with empty bodies and
   write the signatures of `spans` and `recognize_with_spans` in
   `src/frontend/recognizer/spans.rs`, wired as Q4 recorded. Red: `make verus`
   reports each postcondition unsatisfied. Green: prove them. Add the witness
   lemmas and the seven negative controls, and extend the control script's tree
   to stage `spans.rs`.
2. Add the layout to `render.rs` (it now returns groups as well as tokens)
   and `src/frontend/tenant_write/source_map.rs`. Red: `INV-layout`. Green.
3. Change the pipeline to call `recognize_with_spans`, map its refusal of
   tokens or groups, and a span that does not fit, to `internal.inconsistency`,
   and return the source map in `Admitted`. Red: the source-map steps of the
   feature file and the remaining fault-injection arms.
4. Add `span` to every rejected manifest entry as a needle and occurrence, or
   `whole` (D13), and assert code, stage, span, and basis for all of them. Add
   `INV-total`, `INV-sidecar`, `INV-span-text`, and `INV-render-injective`
   properties and the layering test. Snapshot the baseline's source map.
5. Correct the control list in `tools/verus/README.md`.

### `EP-M6` documentation and delivery closure

Add the `Amendments` entry to ADR 0005, pointing at ADR 0010. Update:

- `docs/technical-design.md` §6 (the implemented-modules paragraph and the
  module list), §6.1 (the production design: structural identity, span basis,
  the internal code, and that proof obligations fixed two design choices, the
  source map's derivation from token offsets and the verified wrapper), and
  §4.1 only where it says the spike decides admission.
- `docs/users-guide.md` "Available today": what `admit` does, what a
  rejection contains, that `InvalidInput` means the pinned frontend refused to
  parse, and that admission is not a proof, not translation evidence, and not a
  statement about any runtime.
- `docs/developers-guide.md`: the production-modules table; a section
  replacing "Admission spike" that covers the frontend's layers, what is
  reusable after E0 (`ByteSpan`, `SpanBasis`, `Stage`, `Disposition`, the
  closed AST and decoder, and the kernel) and what is the frozen v0 adapter
  (`tenant_write`, `ReasonCode`, and canonical-token recognition as an
  admission technique), the rule that nothing re-parses or re-decodes, the
  two-table rule, the fault-injection seam, and a proof inventory naming what
  each admission proof covers and does not cover.
- `docs/repository-layout.md`; `docs/context.md` ("Admitted policy", "Source
  map", "Rejection", "Span basis"); `docs/contents.md` (the stale ADR 0007
  status note); `README.md` and the orientation paragraph of `AGENTS.md`, which
  both say the repository is a design scaffold; the comment in
  `.config/nextest.toml` that counts the other tests; and the `src/lib.rs`
  crate documentation and `STATUS`, with `tests/stub.rs` updated in the same
  commit.
- `docs/admission-feasibility-record.md`: one closing note that 2.1.2 has
  promoted the design, with a link, and one added row in §7 for the line-count
  limit if Q1 confirms it. The record is not otherwise rewritten.

Search for stale claims with the CodeGraph documentation search and a text
search for "spike", "test-only", "design scaffold", and "2.1.2" across live
documents, excluding `docs/execplans/`. Run every gate. Reconcile
`Conformance basis`. Tick the roadmap checkbox and add its `Recorded:` note
only now.

## Milestones and plateaus

- `EP-M0`. Outcome: uncertainties answered; tree unchanged apart from this
  plan. Requirements: none discharged. Evidence: transcripts. Conformance: no
  design or dependency change. Recovery: delete the probe file and
  `target/probe-2-1-2/`. Remaining: everything. Compatibility: none.
- `EP-M1`. Outcome: the crate exports span and diagnostic types, the spike's
  manifest uses them, and ADR 0010 is written as accepted. Requirements:
  `REQ-closed`, part of `REQ-span`. Evidence: `reason_code_table` snapshot;
  span unit tests. Conformance: 28 wire names unchanged and one added; no atom
  named in a neutral module; no dependency change; no trust boundary moved.
  Recovery: revert the milestone. Remaining: admission still test-only.
  Compatibility: none.
- `EP-M2`. Outcome: the crate links Regorus, and `frontend::parse_module`
  returns a decoded module or a rejection with a span. Requirements:
  `REQ-unknown`, the decode half of `REQ-complete`. Evidence: mutation sweep
  with spans; 46-kind inventory; compile-fail guard; fault injection.
  Conformance: tuple unchanged; Regorus used in one module; decoder tables
  unchanged; ADR 0010 accepted. Recovery: revert; the lock file returns to its
  prior state. Remaining: recognizer, walk, pipeline. Compatibility: none.
- `EP-M3`. Outcome: the verified kernel ships in the crate; proofs and
  controls run against the shipped file. Requirements: `REQ-metadata`, the byte
  half of `REQ-complete`. Evidence: `make verus` count unchanged; 27 controls.
  Conformance: kernel bodies and contracts unchanged; path filters updated.
  Recovery: revert, including the workflow filters. Remaining: walk, pipeline,
  source map. Compatibility: none.
- `EP-M4`. Outcome: `tenant_write::admit` is the only admission
  implementation. Requirements: `REQ-conjunction`, `REQ-identity`,
  `REQ-reverse`. Evidence: enumeration; contract tests; fault injection;
  feature file; corpus of 111 entries by stage and code; six mutation sources
  equal their `policy.json`. Conformance: no atom added; IR unchanged;
  `Admitted` has one constructor; no public seam. Recovery: revert; the spike
  returns. Remaining: source map and spans for admitted policies; expected
  spans in the corpus. Compatibility: none.
- `EP-M5`. Outcome: an admission returns a source map derived by a verified
  function, and every corpus rejection's span is asserted. Requirements:
  `REQ-span`, `REQ-sidecar`. Evidence: span lemmas and seven controls; four
  properties; manifest needles. Conformance: IR unchanged; no run-time use of
  frontend spans on the admitted path. Recovery: revert; `Admitted` holds the
  policy only. Remaining: documentation. Compatibility: none.
- `EP-M6`. Outcome: documents, ADR, and roadmap agree with the code.
  Requirements: `REQ-claims`. Evidence: all gates. Recovery: revert the
  documentation commits. Remaining: none. Compatibility: none.

No milestone keeps an old interface for the benefit of another. Between `EP-M1`
and `EP-M4` the spike shrinks layer by layer and calls the promoted layer
directly; it is never wrapped. The answer to "compatible with whom?" is nobody:
the crate is unpublished and the spike is test code.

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

This is the order `make all` uses. Prefer delegating full gate runs to the
`scrutineer` agent, which returns each exit code and log path.

Additional gates by milestone:

```bash
make audit           2>&1 | tee "/tmp/audit-polean-$B.out"            # EP-M2
make toolchain-smoke 2>&1 | tee "/tmp/toolchain-smoke-polean-$B.out"  # EP-M2
make verus           2>&1 | tee "/tmp/verus-polean-$B.out"         # EP-M3, EP-M5
make test-scripts    2>&1 | tee "/tmp/test-scripts-polean-$B.out"  # EP-M3, EP-M5
make design-check    2>&1 | tee "/tmp/design-check-polean-$B.out"  # EP-M6
```

`make toolchain-smoke` needs `make tools`, Python 3.14, and the network; if the
host lacks them, record that and rely on the `toolchain.yml` workflow, naming
the run.

Focused commands. Unit tests live in the library; integration tests in the
`admission` binary.

```plaintext
EP-M1 red:   cargo nextest run --all-features --lib -E 'test(/^frontend::/)'
             -> fails to compile: unresolved names in src/frontend/*_tests.rs
EP-M1 green: same command -> every frontend:: test passes
EP-M2 red:   cargo nextest run --all-features --lib -E 'test(decode_fault_reports_enclosing_span)'
             -> assertion fails: the fault's span is the whole source
EP-M2 green: same command -> 1 passed
EP-M3 red:   make verus -> the proof root's #[path] names a file that no longer exists
EP-M3 green: make verus -> the recorded baseline count, 0 errors;
             verus-controls: 27 controls failed as declared
EP-M4 red:   cargo nextest run --all-features --lib -E 'test(exactly_six_pairs_map)'
             -> fails to compile: no function `atom_for`
EP-M4 green: same command -> 1 passed
             cargo nextest run --all-features --test admission -E 'test(/^bdd::/)'
             -> every scenario passes
EP-M5 red:   make verus -> "postcondition not satisfied" for each new lemma
EP-M5 green: make verus -> the baseline count plus the new obligations, 0 errors;
             verus-controls: 34 controls failed as declared
```

Record the actual output here as each is observed; do not copy the expected
text as evidence.

Observed for `EP-M2` (2026-12-18). The plan's focused red command names
`--lib`, but the decoder tests live in `tests/admission/ast_tests.rs`; the
command used was
`cargo nextest run --all-features --test admission -E
'test(decode_fault_reports_enclosing_span)'`.

- Red (seeded fault: `Ctx::within` keeps the previous enclosing span):
  exit 100, `FAIL ast_tests::decode_fault_reports_enclosing_span`; assertion
  message "… reports the enclosing rule span", left
  `ByteSpan { start: 0, end: 831 }`, right `ByteSpan { start: 534, end: 658 }`
  (`/tmp/test-epm2-red-observed-polean-2-1-2-regorus-admission-with-diagnostic-source-maps.out`).
  The fault was then reverted by restoring the original `within` body.
- Green: exit 0, 1 passed, 81 skipped
  (`/tmp/test-epm2-red-polean-2-1-2-regorus-admission-with-diagnostic-source-maps.out`).
- Frontend unit tests:
  `cargo nextest run --all-features --lib -E 'test(/^frontend::/)'` -> 26
  passed, 91 skipped
  (`/tmp/test-lib-frontend-polean-2-1-2-regorus-admission-with-diagnostic-source-maps.out`).
- Mutation sweep and corpus snapshots:
  `cargo nextest run --all-features --test admission -E 'not test(/^compile_fail::/)'`
  initially reported 72 passed, 2 failed, both snapshot mismatches (the
  observed lines are in
  `/tmp/test-admission-polean-2-1-2-regorus-admission-with-diagnostic-source-maps.out`);
  after reviewing and accepting the two snapshots, the focused rerun passed 2
  of 2
  (`/tmp/test-snapshots-polean-2-1-2-regorus-admission-with-diagnostic-source-maps.out`).
- Manifest test: `cargo nextest run --all-features --test toolchain -E
  'test(regorus_is_a_production_dependency_with_only_ast_and_std_features)'`
  initially failed with `left: "false,"` (split on `default-features =`); after
  the `rsplit` fix it passed. The failure transcript is
  `/tmp/test-toolchain-manifest-polean-2-1-2-regorus-admission-with-diagnostic-source-maps.out`.
- Performance reference: the resumed `make test` run took 581 s wall
  (`EXIT=0 ELAPSED=581s`,
  `/tmp/test-polean-2-1-2-regorus-admission-with-diagnostic-source-maps.out`);
  the full-contract corpus test, which classifies every fixture including the
  admitted baseline, took 0.414 s in
  `/tmp/test-snapshots-polean-2-1-2-regorus-admission-with-diagnostic-source-maps.out`.

## Validation and acceptance

Done means all of the following, each observed and recorded with its command,
exit code, and log path:

- Tests: `make test` passes. The `admission` binary's corpus test covers the
  106 existing entries, five reversed-operand fixtures, and the frontend-limit
  and v0-sensitive fixtures, each matching its expected outcome, stage, code,
  span, and basis. The six tenant-write sources are admitted with their
  committed IR. The feature's scenarios failed before `EP-M4` and pass after.
- Verification: `make verus` passes with zero errors; the admission root's
  obligation count is the recorded baseline plus the new obligations; all 34
  negative controls fail as declared; the forbidden-construct scan covers
  `spans.rs` and passes. `INV-identity` enumerates all of `U x U`. Each
  property reports its required outcome classes. Each seeded fault was observed
  to fail and was reverted.
- Lint and type check: `make check-fmt`, `make typecheck`, `make lint`
  (including Whitaker), and `make markdownlint` pass at every milestone.
- Security: `make audit` passes, or its findings are recorded and are
  unchanged from the base. The dependency inventory is recorded. No diagnostic
  contains source text (`INV-no-echo`, `INV-parse-code`).
- Performance: no threshold is set. Record the wall time of admitting the
  baseline and of `make test`, so a later regression has a reference.
- Conformance: at each milestone, the checks in `Milestones and plateaus` are
  recorded in `Progress`. A needed departure from ADR 0005 or technical design
  §§4.1 or 6.1 beyond the recorded decisions sets the status to `BLOCKED`.

## Idempotence and recovery

Every step can be repeated. `git mv` steps are re-runnable after a
`git restore` of the milestone. `cargo insta review` is interactive; in an
agent session, run the tests, read the `.snap.new` file, and accept it by
renaming it only after reviewing its content. A seeded fault is made in the
working tree, observed, and reverted with `git restore`; confirm with
`git status` that nothing remains, and delete any `proptest` regression line
the fault produced.

Rollback is by milestone: each reverts cleanly, because no milestone leaves a
caller on an interface a later one removes. If `EP-M3` is reverted, revert the
workflow path filters and `KERNEL_DIR` with it, or the proof job stops watching
the kernel.

If `/tmp` or the disk fills, stop and tell the user. Do not kill other agents'
processes. A build waiting for a compile slot is not hung. Remove
`target/probe-2-1-2/` when `EP-M0` ends.

## Artefacts and notes

Reconnaissance observations at `561ca1d`, obtained while planning:

```plaintext
git ls-remote --heads origin: no ref for
  2-1-2-regorus-admission-with-diagnostic-source-maps before the first push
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
ranges. A half-open range represents an empty span at end of input without a
special case.

Review record. Four reviewers read revision 1 on 2026-12-09: formal
verification, architecture and generality, assurance and security, and delivery
and testing. Their findings and the response to each are summarized in
`Revision note`. Findings not adopted: making `Rejection` carry a fourth
"insertion point" span kind for absent constructs (the whole source is simpler
and honest); and moving every test harness in-crate (the harnesses need
`regorus::unstable`, which C6 keeps out of `src/`).

`EP-M0` probe (2026-12-18). The probe test `tests/admission/probe_2_1_2.rs` and
the scratch copy `target/probe-2-1-2/` were both deleted when the milestone
closed. Transcripts: `/tmp/probe2-m0-*.out` (Q1 and Q2),
`/tmp/q3-cargo-tree.out`, `/tmp/q3-v0probe.out`, `/tmp/q3-clippy2.out`,
`/tmp/q3-clippy3.out`, `/tmp/q3-clippy5.out`, `/tmp/q3-make-verus.out`,
`/tmp/q3-controls.out`, `/tmp/q3-whitaker.out`, `/tmp/q3-whitaker2.out`,
`/tmp/q4-verus.out`, `/tmp/q4b-verus.out`, `/tmp/base-admission-verus.out`.

Q1: the final line (`message.lines().last()`) of each pinned-frontend refusal,
printed with `{:?}`:

| Fixture or probe                                              | Final line                                                                                            |
| ------------------------------------------------------------- | ----------------------------------------------------------------------------------------------------- |
| `generated/bare_carriage_return`                              | `error: \r must be followed by \n`                                                                    |
| `generated/leading_bom`                                       | `error: invalid character`                                                                            |
| `generated/over_long_line`                                    | `error: line exceeds maximum column width of 1024`                                                    |
| `import/after-rule.rego`                                      | ``error: unexpected keyword `import` ``                                                               |
| `limits/number-overflow.rego`                                 | `error: invalid number. serde_json cannot parse number: out of range`                                 |
| `module/empty.rego`, `package/missing.rego`                   | ``error: expecting `package` Missing package declaration.``                                           |
| `module/target-after-rules.rego`                              | `error: __target__ must be defined before any rules`                                                  |
| `module/two-packages.rego`                                    | ``error: unexpected keyword `package` ``                                                              |
| `unreachable/v0-body.rego`, `unreachable/v0-partial-set.rego` | ``error: `if` keyword is required before rule body``                                                  |
| line-count probe (`"\n".repeat(20_001)`)                      | `fixture.rego exceeds maximum allowed line count 20000`                                               |
| nesting probe (33 parentheses around `input.action`)          | `error: expression nesting too deep (>32)`                                                            |
| number probe `1e`                                             | `error: invalid number. serde_json cannot parse number: EOF while parsing a value at line 1 column 2` |
| number probe `1e+`                                            | the same text with `column 3`                                                                         |
| number probes `1.`, `01`, `0x10`                              | `error: invalid number`                                                                               |
| number probe `1e400`                                          | `error: invalid number. serde_json cannot parse number: out of range`                                 |

The line-count line names the file (`fixture.rego` here; production registers
`policy.rego`, a Polean constant, so the production line is static too). The two
`serde_json` EOF lines carry a column derived from the length of the number
token, so no finite static list covers them. No final line contains source text.

Q2: `Q2 admitted entries: agree=7 differ=14`. Every difference is a comparison
whose right-hand operand is a string literal: the AST `Compare` span ends one
byte before the recognizer span, which includes the literal's closing quote.
Comparisons against `true`, `false`, or a reference agree. The largest example
is `examples/admission/limits/body-max.rego`: every `input.action == "write"`
and `input.subject.role == "admin"` ends one byte early in the AST. No decision
depends on this; D6 reports walk rejections from decoder spans and D7 builds
admitted source maps from recognizer offsets.

Q3: moving `regorus` to `[dependencies]` in the scratch copy left `Cargo.lock`
byte-identical (`cmp` succeeded). `cargo tree -e no-dev -e features` lists 54
name-version pairs: anyhow 1.0.104, autocfg 1.5.1, cc 1.9.0, cfg-if 1.0.5,
chacha20 0.10.2, convert_case 0.4.0, cpufeatures 0.3.1, equivalent 1.0.3,
find-msvc-tools 0.1.15, getrandom 0.4.3, hashbrown 0.17.1, indexmap 2.14.2,
itoa 1.0.18, lazy_static 1.5.1, libc 0.2.191, lock_api 0.4.14, memchr 2.8.3,
msvc_spectre_libs 0.2.1, msvc_spectre_libs_build 0.1.1, num-bigint 0.5.1,
num-integer 0.1.47, num-traits 0.2.19, ohno 0.5.2, ohno_macros 0.5.2,
ohno_macros_impl 0.5.2, parking_lot 0.12.5, parking_lot_core 0.9.12,
proc-macro2 1.0.107, quote 1.0.47, rand 0.10.3, rand_core 0.10.1, regorus
0.13.0, scopeguard 1.2.0, serde 1.0.229, serde_core 1.0.229, serde_derive
1.0.229, serde_json 1.0.154, shlex 2.0.1, smallvec 1.16.3, spin 0.12.3, syn
2.0.119, syn 3.0.9, synstructure 0.13.2, thiserror 2.0.21, thiserror-impl
2.0.21, typeid 1.0.3, unicode-ident 1.0.27, verus_builtin,
verus_builtin_macros, verus_prettyplease, verus_state_machines_macros,
verus_syn, vstd (all 0.0.0-2026-09-06-0133), and zmij 1.0.23. Build scripts:
`regorus` has `build.rs` with a build-dependency on `anyhow`; `num-traits` has
`autocfg`; `msvc_spectre_libs` has `msvc_spectre_libs_build`, which reaches
`cc`, `find-msvc-tools`, `shlex`, and `ohno`; `vstd` has `anyhow` as a
build-dependency. `rand` is reached by `regorus` feature `std` enabling
`regorus` feature `rand`, which enables `rand` features `thread_rng`, `std`,
`std_rng`, and `sys_rng`. The kernel's ungated specification modules compile in
the library target (`cargo check --lib --all-features` exit 0). Clippy on the
scratch moved trees, by lint: with the kernel's public functions re-exported,
`missing_errors_doc` once (`kernel/baseline.rs` `baseline_is_recognised`),
`must_use_candidate` five times (`scan.rs` `byte_at`, `is_body_byte`,
`matches_at`; `mod.rs` `has_metadata`, `comment_body`), `wildcard_imports`
three times (`trivia.rs` and `mod.rs` twice), and `doc_markdown` once in
`span.rs` (fixed in the draft). With `mod kernel;` private and only `METADATA`,
`has_metadata`, and `recognize` re-exported, the `must_use_candidate` findings
for non-exported items disappear and the remaining findings are `dead_code` on
the classifier's helpers (used only when the classifier is present), the same
three `wildcard_imports`, and `must_use_candidate` on `has_metadata`. Verus on
the scratch proof root with the kernel moved to
`src/frontend/recognizer/kernel/`: admission 91, audit settlement 64, boundary
capture 29, policy canonical 106, all 0 errors; the 91 includes the two Q4
probe functions. The base tree's admission root verifies 89. All 27 existing
negative controls are rejected. Clippy on the new decoder drafts (EP-M2
preparation) is clean apart from the kernel findings above. Decision: go.

Q4: the working arrangement in the scratch copy was: the proof root
`verus/admission_recognizer.rs` declares
`#[path = "../src/frontend/recognizer/kernel/mod.rs"] mod kernel;` and
`#[path = "../src/frontend/recognizer/spans.rs"] mod spans;` with
`use kernel::recognize;` at the root, so `spans.rs` reaches the kernel as
`super::recognize`; inside `kernel/mod.rs`, `#[path] pub(super) mod spec;`
makes the specification visible to the sibling `spans.rs`, which imports it
under `#[cfg(verus_keep_ghost)] use super::kernel::spec::*;` and proves a
function whose `ensures` mentions `decomposes_at` and calls `recognize`. The
proof verified 90 with one probe function and 91 with two. Finding: the
negative-control script stages only `ProofTree.sources`, so with `spans.rs`
outside `kernel/` the unmodified staged proof fails to find it; `EP-M5` must
widen `ADMISSION.sources` to `src/frontend/recognizer` (or add `spans.rs`), as
the plan already requires. Building the kernel from the scratch copy with its
proof root and staging re-pointed rejects all 27 controls
(`/tmp/q3-controls.out`).

Q3 Whitaker: the scratch-copy run reported only `dead_code` on `comment_body`,
`is_line_end_unchecked`, `is_body_byte_unchecked`, and
`baseline_is_recognised`, because the scratch module did not call them yet.
Once those are used by the classifier, witness, and tests in `EP-M3`, the
`dead_code` findings are expected to clear; a clean Whitaker pass is not yet
measured and is confirmed at `EP-M3`. Direct Clippy runs on the kernel and the
decoder drafts are recorded above.

EP-M2 dependency confirmation (2026-12-18): with `regorus` moved to
`[dependencies]` in the promotion tree, `Cargo.lock` is byte-identical to
`7b7e0ee` (`cmp`), and `cargo tree -e no-dev` lists the same 54 dependency
name-version pairs as Q3, with the same build-script paths and the same route
from `regorus` feature `std` to `rand` (`/tmp/cargo-tree-epm2.out`).
`tests/toolchain/manifest.rs` asserts the exact pin, the disabled default
features, and the `["ast", "std"]` feature list under `[dependencies]`.

EP-M2 audit (2026-12-18): `make audit` reported four vulnerabilities and seven
warnings in the locked dependencies (`Cargo.lock` is byte-identical to the
base): `serde_json` 1.0.154, RUSTSEC-2026-0649, 2026-0650, and 2026-0659;
`tokio` 1.54.0, RUSTSEC-2026-0384; and warnings for `basic-toml`, `rustix`,
`pin-project-lite`, `serde`, `serde_core`, `serde_derive`, and `tokio`. They
are unchanged from the base, which the plan permits recording in place of a
passing audit; the transcript is
`/tmp/audit-polean-2-1-2-regorus-admission-with-diagnostic-source-maps.out`.

`EP-M0` transcripts, red and green evidence, seeded-fault observations, the
dependency inventory, and measured sizes are added here as they are obtained.

## Interfaces and dependencies

Dependencies:
`regorus = { version = "=0.13.0", default-features = false,
features = ["ast", "std"] }`
under `[dependencies]`. No other change, apart from the 2026-12-19 delivery
repair that raised `serde_json` from `=1.0.154` to `=1.0.157` and refreshed the
transitive `tokio` lock from 1.54.0 to 1.54.1 to clear four RUSTSEC advisories;
D25 records that C13 exception, which the owner approved on 2026-12-20, limited
to that exception.

Module ownership and re-use policy:

- `polean::frontend::span` and `polean::frontend::diagnostic` hold the span
  and rejection vocabulary. `ByteSpan`, `SpanBasis`, `Stage`, and `Disposition`
  are profile-neutral and are meant to outlive E0. `ReasonCode` is the closed
  vocabulary of `polean.tenant-write.v0` admission; a later language contract
  defines its own versioned codes instead of extending this enumeration.
- `polean::frontend::regorus` is private and is the only module under `src/`
  that names the `regorus` crate.
- `polean::frontend::ast` is the closed, profile-neutral Polean AST and its
  decoder. It is `pub` and `#[doc(hidden)]`: the test harnesses and any later
  frontend use it, and it is an adapter type, not a stable interface. Nothing
  else may decode the AST JSON.
- `polean::frontend::recognizer` owns the verified kernel, the witness, the
  refusal classifier, and the span module. It takes tokens as byte slices and
  knows no profile.
- `polean::frontend::tenant_write` is the frozen v0 adapter. It owns the
  header constants, both atom tables, the walk, the renderer and layout, the
  source map, and `admit`.

Public surface at the end of `EP-M5`. Every accessor is `#[must_use]`, and
`const fn` where Clippy's `missing_const_for_fn` asks for it.

```rust
// src/frontend/span.rs
/// A half-open byte range `[start, end)` into one policy source.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ByteSpan { /* private: start: u32, end: u32 */ }

impl ByteSpan {
    pub const fn start(self) -> u32;
    pub const fn end(self) -> u32;
    pub const fn is_empty(self) -> bool;
}

/// What a rejection's span rests on. See decision D6.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpanBasis { Recognizer, Frontend, WholeSource }

// src/frontend/diagnostic.rs
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Stage { Parse, Serialize, Decode, Profile, Recognizer, Internal }

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition { Unsupported, InvalidInput, ToolError }

/// The closed reason codes of `polean.tenant-write.v0` admission: the 28
/// carried from the spike with their wire names, and `InternalInconsistency`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ReasonCode { /* PackageShape, ..., AstSerialize, InternalInconsistency */ }

impl ReasonCode {
    pub const ALL: [Self; 29];
    pub const fn as_wire(self) -> &'static str;
    pub fn from_wire(wire: &str) -> Option<Self>;
    pub const fn stage(self) -> Stage;
    pub const fn message(self) -> &'static str;
}

impl Stage {
    pub const ALL: [Self; 6];
    pub const fn as_wire(self) -> &'static str;
    pub fn from_wire(wire: &str) -> Option<Self>;
    pub const fn disposition(self) -> Disposition;
}

/// Why a source was not admitted. Holds no text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rejection { /* private: code, span, basis */ }

impl Rejection {
    pub const fn code(self) -> ReasonCode;
    pub const fn stage(self) -> Stage;
    pub const fn disposition(self) -> Disposition;
    pub const fn span(self) -> ByteSpan;
    pub const fn basis(self) -> SpanBasis;
}
// Display prints the wire code, the span, the basis, and the static message.
// std::error::Error is implemented with no source.

// src/frontend/mod.rs
/// Parse `source` with the pinned frontend and decode its AST under the
/// closed tables. This is not admission.
pub fn parse_module(source: &PolicySource) -> Result<ast::Module, Rejection>;

// src/frontend/ast/ (doc-hidden)
pub fn decode(source: &PolicySource, ast_json: &str) -> Result<Module, Fault>;
pub struct Fault { /* private: code, span, basis; no text */ }
// plus the node types the spike's `ast/expr.rs` and `ast/module.rs` define
// today, each with a `ByteSpan`, unchanged in shape.

// src/frontend/recognizer/
pub use kernel::recognize;   // signature and contract unchanged (C11)
pub fn confirm(src: &[u8], toks: &[&[u8]], needs_newline: &[bool],
               offsets: &[usize]) -> Result<(), WitnessFault>;
pub enum WitnessFault { /* closed, no text */ }

// src/frontend/tenant_write/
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

/// The canonical tokens of `policy`, with the line-feed flag for each.
pub struct Tokens { /* private */ }
impl Tokens {
    pub fn bytes(&self) -> Vec<&'static [u8]>;
    pub fn needs_newline(&self) -> &[bool];
}
pub fn canonical_tokens(policy: &Policy) -> Tokens;

/// A policy that passed admission in this process, with its diagnostic
/// sidecar. Not bound to its source; not evidence of any other claim.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Admitted { /* private: policy, source_map */ }
impl Admitted {
    pub const fn policy(&self) -> &Policy;
    pub const fn source_map(&self) -> &SourceMap;   // from EP-M5
    pub fn into_parts(self) -> (Policy, SourceMap); // from EP-M5
}

/// Decide whether `source` belongs to `polean.tenant-write.v0`.
pub fn admit(source: &PolicySource) -> Result<Admitted, Rejection>;
```

`ReasonCode` is deliberately not `#[non_exhaustive]`, matching the crate's
other error types: adding a code is a contract change a caller should have to
handle. `SourceMap` aligns with `Policy::rules()` and `Rule::atoms()` by
position; neither type refers to the other. `recognize`, `confirm`,
`canonical_tokens`, and `ast::decode` are public because the retained test
harnesses call them (D12); none can construct an `Admitted`.

Crate-internal seam, following
`docs/reliable-testing-in-rust-via-dependency-injection.md`:

```rust
// src/frontend/regorus.rs
pub(crate) enum FrontendFault { Syntax, Number, Serialize }
pub(crate) trait AstProvider {
    fn ast_json(&self, source: &PolicySource) -> Result<String, FrontendFault>;
}
pub(crate) struct Pinned; // Regorus 0.13.0, configured as C6 requires

// src/frontend/mod.rs
pub(crate) fn parse_module_with(provider: &impl AstProvider,
    source: &PolicySource) -> Result<ast::Module, Rejection>;

// src/frontend/tenant_write/mod.rs
pub(crate) fn admit_with(provider: &impl AstProvider,
    source: &PolicySource) -> Result<Admitted, Rejection>;
```

Verified span module, inside `verus!`. The contracts are sketched in prose;
their exact form is settled in `EP-M5`.

```rust
// src/frontend/recognizer/spans.rs
pub struct Group { pub first: usize, pub last: usize }

/// Pure arithmetic. Contract: L-spans-exec (an "if and only if" on Some).
pub fn spans(offsets: &[usize], toks: &[&[u8]], groups: &[Group])
    -> Option<Vec<(usize, usize)>>;

pub enum Refusal { Offset(usize), Malformed }

/// Checks the tokens and flags, runs the kernel, then derives the spans.
/// Contract: L-admitted-bytes.
pub fn recognize_with_spans(src: &[u8], toks: &[&[u8]],
    needs_newline: &[bool], groups: &[Group])
    -> Result<(Vec<usize>, Vec<(usize, usize)>), Refusal>;
```

`Refusal::Offset` goes to the classifier. `Refusal::Malformed`, and a pair that
does not narrow to `u32`, become `internal.inconsistency`; `INV-layout` tests
that neither occurs for any rendered policy.

## Revision note

- 2026-12-08: revision 1. Initial draft from reconnaissance at `561ca1d`.
  Nothing implemented.
- 2026-12-09: revision 2. Applied the community-of-experts review. No scope
  was added to or removed from roadmap 2.1.2; the API, the obligations, and the
  milestone order all changed.
  - Milestones reordered so each compiles with warnings denied and none needs
    a shim: decoder, then recognizer, then walk with `admit`, then source
    map. `parse_module` was added as the decoder's production caller.
  - `lexer.rs` stays test-only, because it uses `regorus::unstable`;
    `expr_variants.rs` moves with the decoder; `count.rs` gets a named home
    and the compile-fail guard follows it (D12).
  - Profile-specific items (`admit`, `Admitted`, `SourceMap`, renderer, both
    tables, header constants) moved under `tenant_write`; the documented
    growth path no longer describes sibling profiles (C8).
  - Added the `Internal` stage and `internal.inconsistency`, and made the
    renderer total (D11). Decided against a run-time cross-check with
    frontend spans (D7). Replaced span precision with span basis and dropped
    the plan to parse a locus out of Regorus messages (D6). Stated the single
    permitted message read exactly (C4) and added `INV-parse-code`.
  - Verification: the span function moved behind a verified wrapper inside
    the proof tree; `L-spans-exec` became an "if and only if";
    `L-span-spells` was replaced by the in-place `L-span-partition`;
    `L-offsets-monotone` and `L-admitted-bytes` were added; negative controls
    now attack hypotheses as well as bodies. Added `INV-render-injective`,
    `INV-lying-frontend`, `INV-span-text`, and `INV-engine`; widened
    `INV-identity` with near-miss shapes; made expected spans independent of
    the code (D13); restated what claim 1 depends on.
  - ADR 0010 is now proposed in `EP-M1` and accepted before `EP-M2` (D9).
  - Corrected facts: the control tables are in `tools/verus/README.md`; the
    recognizer is about 2,000 lines; lints already apply to `tests/`.
    Tolerance commands now count from commits; milestone budgets sum to the
    overall limit; the file limit rose to 140. The feature file gained
    `Examples` tables and four scenarios. The documentation list gained
    `README.md`, `AGENTS.md`, `tests/stub.rs`, and `.config/nextest.toml`.
- 2026-12-17: revision 3. Recorded the owner's decisions. ADR 0010's five
  decisions are accepted in advance, so `EP-M1` writes the ADR as accepted and
  `EP-M2` no longer waits on a separate acceptance (D14). An audit workflow
  joins `EP-M2` (D15); it fits the configuration budget, which is unchanged. The
  `docs/references.md` question is closed. The API, the obligations, and the
  milestone order are unchanged. The plan itself is not yet approved, and the
  owner said not to start implementation.
- 2026-12-20: delivery repair. Recorded the owner's 2026-12-20 approval of the
  two D25 departures, restored ADR 0008 to its accepted text, widened the
  span-text property to token-by-token matching over all six trivia classes,
  and deferred the `v0.2.0` migration guide to that release (D26). No milestone
  scope, interface, or obligation changed.
- 2026-12-21: PR review follow-up. Superseded D26's guide deferral and added the
  prospective v0.1.0-to-v0.2.0 migration guide with links from both guide
  indexes. The existing public API and assurance boundary are described without
  claiming that a release has occurred.
