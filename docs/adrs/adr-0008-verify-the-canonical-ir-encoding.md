# Architectural decision record (ADR) 0008: verify the canonical IR encoding

## Status

Accepted. Both halves are proved: the encoder refines `render`, and `render` is
injective over the profile's well-formed policies.

## Date

2026-12-01.

## Context and problem statement

Technical design §7 fixes the canonical bytes of a policy: `profile` then
`rules`, compact JSON, preserved array order, one final line feed, fixed ASCII
identifiers, and failure on duplicate keys and unknown fields. Roadmap 4.1.1
will hash those bytes to bind a policy into an evidence bundle, and 4.1.3 will
re-derive them to compare a bundle against a policy.

Two failures would undermine that binding:

- if two distinct policies produced the same canonical bytes, one digest would
  cover a policy that was never checked;
- if the encoder emitted anything other than the specified form, the strict
  reader and any independent tool could not reproduce the hash.

Both quantify over every policy and every ordering, which is the case the
`rust-router` hierarchy reserves for Verus. This record fixes the decisions the
implementation rests on. It is not a claim that the proof is finished; the
state of each half is stated below.

## Decision

Adopt this combination.

### The encoder is verified where it ships

`Atom`, `Rule`, `Policy`, and the canonical encoder are declared inside
`verus!` in `src/ir/model/`, and `verus/policy_canonical.rs` verifies the same
files through `#[path]`. There is no second copy of the encoder, so a change to
the shipped code either keeps the proof true or breaks it. `verus!` erases
ghost items under plain `rustc`, so the binary carries none of the proof.

**Proved.** `L-CANON-REFINES`: for every `Policy`, the encoder's result is
exactly `render`, the specification.

**Proved.** `L-CANON-INJECTIVE`: distinct policies have distinct canonical
bytes. A parser for the whole document inverts `render`, so two policies with
the same canonical bytes have the same number of rules and, at every position,
the same atom sequence. That is the whole policy: `Rule` holds one `Vec` of
atoms and nothing else. The theorem quantifies over every sequence of atom
sequences, including the empty bodies the profile forbids, so it carries no
non-emptiness hypothesis. Its only parameter is a fuel bound on the parser's
recursion, which is not a restriction: every policy is finite, so a sufficient
fuel always exists.

**Proved.** `L-CANON-SHAPE`: the canonical document begins with the fixed
header, ends with the fixed footer, contains only bytes below `0x80` and no
space, tab, or carriage return, and its one line feed is the last byte.

Two concrete witnesses pin the specification to the intended bytes: `render` of
the empty policy and of the baseline policy each equal a literal byte sequence,
so a specification that described the wrong bytes could not satisfy the
universal theorems.

`make verus` reports 106 verified with 0 errors for this entry point, and two
body controls and six specification controls are rejected at their named
obligations.

### Production dependencies

`serde =1.0.229` with `derive`, `serde_json =1.0.157`, and
`vstd =0.0.0-2026-09-06-0133` move from `[dev-dependencies]` to
`[dependencies]` at the versions already locked. The 2.1.2 delivery repair on
2026-12-19 raised `serde_json` from 1.0.154 to 1.0.157 and the transitive
`tokio` lock from 1.54.0 to 1.54.1 to clear RUSTSEC-2026-0649,
RUSTSEC-2026-0650, RUSTSEC-2026-0659, and RUSTSEC-2026-0384; no API or
behaviour change was needed.

- `serde` and `serde_json` decode the IR. The IR types themselves implement
  neither trait: the decoders classify every fault in repository code, so
  `serde` is a tool the decoder uses, not a way to construct a `Policy`.

- `vstd` is a production dependency because the encoder is verified where it
  ships. It brings `verus_builtin`, `verus_builtin_macros`,
  `verus_state_machines_macros`, `verus_syn`, `verus_prettyplease`,
  `verus_prettyplease`'s proc-macro dependencies, and (through them) `syn` 3,
  `synstructure`, and `convert_case`. All are already locked and built by every
  test run, and none reaches the shipped binary except as erased ghost code.

This amends ADR 0005's consequence that the Verus tooling stays dev-only. The
same record's consequence that `make verus` stays outside CI is already
contradicted by `.github/workflows/proofs.yml`; this decision registers the new
proof with that job rather than creating one.

### Two decoders, with fixed acceptance

`Policy::from_json_slice` accepts any JSON layout: either key order and any
whitespace. It reads the committed pretty-printed fixtures.
`Policy::from_canonical_bytes` decodes and then compares the input with the
policy's canonical bytes, so it accepts exactly the canonical encodings of
well-formed policies. Evidence paths must use the strict reader: a lenient
decoder at a binding boundary would let one policy have many bundle digests.

The decoder reports one deterministic fault per input, in a fixed precedence:
size, UTF-8, JSON syntax, a top-level value that is not an object, key faults
in document order, missing fields, the `profile` value, the `rules` value, then
each rule and each atom in order. Two passes are needed because `serde_json`
reports a wrong type where it meets it, so a single typed pass cannot give that
order.

One exception is recorded as D29 in the ExecPlan. A value the pinned parser
cannot represent at all — an out-of-range number in a typed field, or an
unpaired surrogate — is reported as `DecodeError::Json`, because no typed value
is ever produced. An unknown field's value is skipped lexically instead, so a
key fault there still wins. Both paths fail closed, and the decoder's module
documentation states the rule.

Escaped spellings are refused, not unescaped and compared: the profile's
identifiers are fixed ASCII and no consumer needs escapes.

### Ingestion refuses NUL and strips nothing

Ingestion rejects a NUL byte and preserves every other byte, including a
byte-order mark and bare carriage returns. NUL is the one fail-open divergence
in the admission feasibility record: Regorus's lexer treats it as end of input
and would admit the prefix, while a hash would cover the whole source. **Entry
requirement for 2.1.2:** the feasibility corpus's BOM, NUL, and bare carriage
return rows must stay rejected. A BOM and a bare carriage return already fail
closed in Regorus and in the recognizer, so refusing them at ingestion would
duplicate admission rules without their reason codes; NUL is refused here
because no admitted source can contain it and refusing it changes no kept byte.

### Failure classes are left to the CLI

This item fixes no exit-code mapping. Roadmap 2.1.4 maps `SourceError`,
`RuleError`, `PolicyError`, and `DecodeError` to outcomes, and chooses any
stall deadline for a blocking reader. An unreadable user-supplied policy may
reasonably be `invalid_input` rather than `tool_error`, and that is the CLI's
call.

### What the proof does not establish

The theorem concerns the byte encoding of IR values. It says nothing about
whether a Rego source belongs to the profile, whether a model claim holds,
whether translation is correct, or whether a runtime agrees. A passing
differential test is not translation; a checked model theorem does not
authenticate request attributes.

## Consequences

- The canonical form is the identity roadmap 4.1 hashes. The strict reader is
  the only decoder an evidence path may use.
- `L-CANON-INJECTIVE` quantifies over every well-formed policy. The property
  tests still compare the encoder against an independent `serde_json` rendering
  of the same fields, so a proof of the wrong specification would still fail;
  they are now a check on the specification rather than the only evidence for
  uniqueness.
- Every change to `src/ir/model/` re-runs the proof in CI through the path
  filters of `.github/workflows/proofs.yml`.
- The production dependency graph carries the Verus support crates from 2.1.1
  rather than from 2.1.2, which ADR 0005 anticipated would promote the
  recognizer kernel anyway.

## References

- Technical design §6, §6.1, §7, §10, and §11.
- ADR 0002 (assurance boundary) and ADR 0005 (admission by AST mapping and
  canonical-token recognition), amended here.
- The 2.1.1 ExecPlan: decisions D2–D22 and the open verification condition.
