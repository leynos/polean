"""The static catalogue of Verus proof trees and negative controls.

This module contains data only: the proof trees the controls check, and the
controls themselves with their anchored edits and expected rejection evidence.
It chooses no runner, reads no source and invokes no verifier. The runner takes
these values as parameters, and the command boundary supplies the catalogue.
"""

from __future__ import annotations

from dataclasses import dataclass
from pathlib import Path

#: Repository-relative directories holding the proof sources and entry points.
KERNEL_DIR = Path("tests/admission/recognizer/kernel")
SETTLEMENT_DIR = Path("tests/toolchain/audit/settlement/decision")
MODEL_DIR = Path("src/ir/model")
CAPTURE_DIR = Path("tests/toolchain/boundary/capture")
PROOF_DIR = Path("verus")


@dataclass(frozen=True)
class ProofTree:
    """One verified entry point and the source directories it includes.

    ``sources`` are copied into the scratch tree at their repository-relative
    paths, because each proof reaches its modules through relative ``#[path]``
    attributes and the directory shape is part of the proof input.
    """

    name: str
    entry: Path
    sources: tuple[Path, ...]


ADMISSION = ProofTree(
    name="admission",
    entry=PROOF_DIR / "admission_recognizer.rs",
    sources=(PROOF_DIR, KERNEL_DIR),
)
SETTLEMENT = ProofTree(
    name="settlement",
    entry=PROOF_DIR / "audit_settlement.rs",
    sources=(PROOF_DIR, SETTLEMENT_DIR),
)
CAPTURE = ProofTree(
    name="capture",
    entry=PROOF_DIR / "boundary_capture.rs",
    sources=(PROOF_DIR, CAPTURE_DIR),
)
POLICY_CANONICAL = ProofTree(
    name="policy-canonical",
    entry=PROOF_DIR / "policy_canonical.rs",
    sources=(PROOF_DIR, MODEL_DIR),
)
POLICY_SEMANTICS = ProofTree(
    name="policy-semantics",
    entry=PROOF_DIR / "policy_semantics.rs",
    sources=(PROOF_DIR,),
)
TREES: tuple[ProofTree, ...] = (
    ADMISSION,
    SETTLEMENT,
    CAPTURE,
    POLICY_CANONICAL,
    POLICY_SEMANTICS,
)


@dataclass(frozen=True)
class Edit:
    """One anchored textual edit within a control's file."""

    anchor: str
    replacement: str


@dataclass(frozen=True)
class Control:
    """One negative control: one or more edits and the failure Verus must report.

    A control with a single edit is the ordinary case. A co-bug control applies
    every edit together in one run, so a defect that each edit would mask on its
    own (both evaluator arms flipped together, say) is still exercised.

    ``expects`` is a tuple of substrings that must all appear inside one located
    diagnostic block. ``obligation`` names the function whose postcondition,
    invariant or assertion must be the one that failed: the block's location is
    resolved to its enclosing function, and that function must equal the name.
    Together they show a control was rejected at its intended obligation, not
    merely somewhere in the expected file.
    """

    tree: ProofTree
    kind: str
    name: str
    path: Path
    anchor: str
    replacement: str
    expects: tuple[str, ...]
    obligation: str
    extra_edits: tuple[Edit, ...] = ()


CONTROLS: tuple[Control, ...] = (
    Control(
        tree=ADMISSION,
        kind="body",
        name="metadata-rule-dropped",
        path=KERNEL_DIR / "trivia.rs",
        anchor="""    if contains_metadata(src, start, end) {
        return Err(hash);
    }
""",
        replacement="""    // NEGATIVE CONTROL: the metadata rule is dropped.
    let _ = contains_metadata(src, start, end);
""",
        expects=("postcondition not satisfied", "kernel/trivia.rs"),
        obligation="skip_comment",
    ),
    Control(
        tree=ADMISSION,
        kind="body",
        name="empty-gap-rule-dropped",
        path=KERNEL_DIR / "mod.rs",
        anchor="""        if index > 0 && gap.end == at {
            proof {
                if admits_canonical(src@, toks@, needs_newline@) {
                    lemma_ws_canonical_gap_positive(
                        src@,
                        toks@,
                        needs_newline@,
                        witness,
                        index as int,
                    );
                    assert(at as int == prev_end(src@, toks@, witness, index as int));
                    assert(witness[index as int - 1] as int + toks@[index as int - 1]@.len()
                        < witness[index as int] as int);
                    assert((at as int) < (gap.end as int));
                    assert(false);
                }
            }
            proof {
                assert(!admits_canonical(src@, toks@, needs_newline@));
                assert(at as int <= src@.len());
            }
            return Err(at);
        }
""",
        replacement="""        // NEGATIVE CONTROL: the non-empty gap rule is dropped.
""",
        expects=("invariant not satisfied", "kernel/mod.rs"),
        obligation="recognize",
    ),
    Control(
        tree=ADMISSION,
        kind="body",
        name="line-feed-rule-dropped",
        path=KERNEL_DIR / "mod.rs",
        anchor="""        if flag && !gap.newline {
            proof {
                if admits_canonical(src@, toks@, needs_newline@) {
                    reveal(flags_prefix);
                    lemma_ws_canonical_flags(src@, toks@, needs_newline@, witness);
                    assert(flag == needs_newline@[index as int]);
                    assert(flags_hold(src@, toks@, witness, needs_newline@));
                    assert(flags_prefix(
                        src@,
                        toks@,
                        witness,
                        needs_newline@,
                        toks@.len() as int,
                    ));
                    assert(gap_has_newline(
                        src@,
                        prev_end(src@, toks@, witness, index as int),
                        witness[index as int] as int,
                    ));
                    assert(gap.newline == gap_has_newline(src@, at as int, gap.end as int));
                    assert(false);
                }
            }
            return Err(gap.end);
        }
""",
        replacement="""        // NEGATIVE CONTROL: the line-feed rule is dropped.
""",
        expects=("assertion failed", "kernel/mod.rs"),
        obligation="recognize",
    ),
    Control(
        tree=ADMISSION,
        kind="spec",
        name="body-byte-admits-nul",
        path=PROOF_DIR / "admission_spec.rs",
        anchor=(
            "pub open spec fn body_byte(b: u8) -> bool { b == b'\\t' || "
            "(0x20 <= b && b <= 0x7e) }\n"
        ),
        replacement="""pub open spec fn body_byte(b: u8) -> bool {
    b == b'\\t' || (0x20 <= b && b <= 0x7e) || b == 0
}
""",
        expects=(
            "postcondition not satisfied",
            "admission_lemmas/permitted.rs",
            "permitted_byte(s, i)",
        ),
        obligation="lemma_comment_body_permitted",
    ),
    Control(
        tree=ADMISSION,
        kind="spec",
        name="comment-ok-admits-metadata",
        path=PROOF_DIR / "admission_spec.rs",
        anchor="""        && (comment_end(s, hash) == s.len() || line_end_at(s, comment_end(s, hash)))
        && !metadata_in(s, hash + 1, comment_end(s, hash))
""",
        replacement="""        && (comment_end(s, hash) == s.len() || line_end_at(s, comment_end(s, hash)))
""",
        expects=(
            "assertion failed",
            "admission_lemmas/metadata.rs",
            "false",
        ),
        obligation="lemma_comment_no_metadata",
    ),
    Control(
        tree=SETTLEMENT,
        kind="body",
        name="acceptance-swallowed",
        path=SETTLEMENT_DIR / "mod.rs",
        anchor="""            if findings.is_empty() {
                assert(acceptable_spec(request, report, pin@));
                Ok(Settlement::Accepted)
            } else {
""",
        replacement="""            if findings.is_empty() {
                assert(acceptable_spec(request, report, pin@));
                Ok(Settlement::Rejected(findings))
            } else {
""",
        expects=("postcondition not satisfied", "decision/mod.rs"),
        obligation="settle",
    ),
    Control(
        tree=SETTLEMENT,
        kind="body",
        name="replay-accepted-check-dropped",
        path=SETTLEMENT_DIR / "replay.rs",
        anchor="""    match &report.replay {
        Replay::Rejected => rejected_breach(report),
        Replay::Accepted(modules) => accepted_breach(request, report, modules.as_slice()),
    }
""",
        replacement="""    match &report.replay {
        Replay::Rejected => rejected_breach(report),
        // NEGATIVE CONTROL: an accepted replay is never checked.
        Replay::Accepted(_) => None,
    }
""",
        expects=("postcondition not satisfied", "decision/replay.rs"),
        obligation="replay_breach",
    ),
    Control(
        tree=SETTLEMENT,
        kind="body",
        name="statement-comparison-dropped",
        path=SETTLEMENT_DIR / "findings.rs",
        anchor="""    if have == want {
        assert(have@ == want@);
        assert(statement@ == expected@);
        assert(statement_is_spec(declaration, expected@));
        None
    } else {
        assert(have@ != want@);
        assert(statement@ != expected@);
        assert(!statement_is_spec(declaration, expected@));
        Some(FindingCode::StatementMismatch)
    }
""",
        replacement="""    // NEGATIVE CONTROL: the statement key is never compared.
    let _ = (have, want);
    None
""",
        expects=("postcondition not satisfied", "decision/findings.rs"),
        obligation="statement_code",
    ),
    Control(
        tree=SETTLEMENT,
        kind="body",
        name="coverage-name-comparison-dropped",
        path=SETTLEMENT_DIR / "replay.rs",
        anchor="""        if observed.name != requested.name {
            assert(report.roots@[index as int].name@ != request.roots@[index as int].name@);
            return true;
        }
""",
        replacement="""        // NEGATIVE CONTROL: the root names are never compared.
""",
        expects=("invariant not satisfied", "decision/replay.rs"),
        obligation="roots_differ",
    ),
    Control(
        tree=SETTLEMENT,
        kind="body",
        name="root-loop-stops-early",
        path=SETTLEMENT_DIR / "findings.rs",
        anchor="""    let mut index = 0;
    while index < report.roots.len()
        invariant
            index <= report.roots.len(),
            report.roots.len() <= request.roots.len(),
            findings@ == roots_findings_spec(request, report, index as nat),
""",
        replacement="""    let mut index = 0;
    // NEGATIVE CONTROL: the root loop stops one root early.
    while index + 1 < report.roots.len()
        invariant
            index <= report.roots.len(),
            report.roots.len() <= request.roots.len(),
            findings@ == roots_findings_spec(request, report, index as nat),
""",
        expects=("postcondition not satisfied", "decision/findings.rs"),
        obligation="root_findings",
    ),
    Control(
        tree=SETTLEMENT,
        kind="body",
        name="axiom-loop-stops-early",
        path=SETTLEMENT_DIR / "findings.rs",
        anchor="""    let mut item = 0;
    while item < declaration.axioms.len()
""",
        replacement="""    let mut item = 0;
    // NEGATIVE CONTROL: the axiom loop stops one axiom early.
    while item + 1 < declaration.axioms.len()
""",
        expects=("postcondition not satisfied", "decision/findings.rs"),
        obligation="collect_axiom_findings",
    ),
    Control(
        tree=SETTLEMENT,
        kind="body",
        name="foundations-ignored",
        path=SETTLEMENT_DIR / "scan.rs",
        anchor="""    contains(request.foundations.as_slice(), name)
""",
        replacement="""    // NEGATIVE CONTROL: the request's foundations are ignored.
    let _ = contains(request.foundations.as_slice(), name);
    false
""",
        expects=("postcondition not satisfied", "decision/scan.rs"),
        obligation="approved",
    ),
    Control(
        tree=SETTLEMENT,
        kind="body",
        name="breach-reported-as-rejection",
        path=SETTLEMENT_DIR / "mod.rs",
        anchor="""    if let Some(breach) = protocol_breach(request, report, pin) {
        return Ok(Settlement::ToolFailure(breach));
    }
""",
        replacement="""    if let Some(breach) = protocol_breach(request, report, pin) {
        // NEGATIVE CONTROL: a protocol breach is reported as a rejection.
        let _ = breach;
        return Ok(Settlement::Rejected(Vec::new()));
    }
""",
        expects=("postcondition not satisfied", "decision/mod.rs"),
        obligation="settle",
    ),
    Control(
        tree=SETTLEMENT,
        kind="spec",
        name="sorry-pinned",
        path=PROOF_DIR / "audit_settlement_spec.rs",
        anchor="""pub open spec fn pinned_spec(name: Seq<u8>) -> bool {
    name == K_PROPEXT@ || name == K_QUOT@ || name == K_CHOICE@
}
""",
        replacement="""pub open spec fn pinned_spec(name: Seq<u8>) -> bool {
    name == K_PROPEXT@ || name == K_QUOT@ || name == K_CHOICE@ || name == K_SORRY@
}
""",
        expects=("assertion failed", "audit_settlement_lemmas.rs"),
        obligation="accepted_axioms_closed_world",
    ),
    Control(
        tree=SETTLEMENT,
        kind="spec",
        name="valid-request-weakened",
        path=PROOF_DIR / "audit_settlement_spec.rs",
        anchor="""pub open spec fn valid_request_spec(q: &AuditRequest) -> bool {
    q.roots@.len() > 0 && roots_distinct_spec(q) && foundations_pinned_spec(q)
}
""",
        replacement="""pub open spec fn valid_request_spec(q: &AuditRequest) -> bool {
    // NEGATIVE CONTROL: no request is admissible.
    let _ = q;
    false
}
""",
        expects=("assertion failed", "audit_settlement_witnesses.rs"),
        obligation="witness_accepted",
    ),
    Control(
        tree=CAPTURE,
        kind="body",
        name="whole-chunk-kept",
        path=CAPTURE_DIR / "mod.rs",
        anchor="""        let mut index: usize = 0;
        while index < keep
""",
        replacement="""        let mut index: usize = 0;
        // NEGATIVE CONTROL: the whole chunk is kept, not the part below the cap.
        while index < chunk.len()
""",
        expects=("invariant not satisfied", "index <= keep", "boundary/capture/mod.rs"),
        obligation="feed",
    ),
    Control(
        tree=CAPTURE,
        kind="body",
        name="crossing-chunk-dropped",
        path=CAPTURE_DIR / "mod.rs",
        anchor="""        let keep = if chunk.len() < remaining {
            chunk.len()
        } else {
            remaining
        };
""",
        replacement="""        // NEGATIVE CONTROL: a chunk that crosses the cap contributes nothing.
        let keep = if chunk.len() < remaining { chunk.len() } else { 0 };
""",
        expects=(
            "invariant not satisfied",
            "keep as int == keep_count",
            "boundary/capture/mod.rs",
        ),
        obligation="feed",
    ),
    Control(
        tree=CAPTURE,
        kind="body",
        name="trip-at-cap",
        path=CAPTURE_DIR / "mod.rs",
        anchor="""        let tripped = chunk.len() > remaining;
""",
        replacement="""        // NEGATIVE CONTROL: reaching the cap trips, rather than passing it.
        let tripped = chunk.len() >= remaining;
""",
        expects=("postcondition not satisfied", "boundary/capture/mod.rs"),
        obligation="feed",
    ),
    Control(
        tree=CAPTURE,
        kind="spec",
        name="prefix-clause-dropped",
        path=PROOF_DIR / "boundary_capture_spec.rs",
        anchor="""    let s = stream_at(chunks, index);
    kept.len() <= cap && kept == prefix(s, prefix_len(cap, s))
        && tripped == (s.len() as int > cap as int)
""",
        replacement="""    let s = stream_at(chunks, index);
    // NEGATIVE CONTROL: the prefix clause is dropped from the specification.
    kept.len() <= cap && tripped == (s.len() as int > cap as int)
""",
        expects=("assertion failed", "kept == prefix", "boundary_capture_witnesses.rs"),
        obligation="witness_crossing_unique",
    ),
    Control(
        tree=POLICY_CANONICAL,
        kind="body",
        name="atom-separator-dropped",
        path=MODEL_DIR / "mod.rs",
        anchor="""        if index > 0 {
            push_bytes(out, &COMMA);
        }
        encode_atom(out, *vstd::slice::slice_index_get(&rule.atoms, index));
""",
        replacement="""        // NEGATIVE CONTROL: the atom separator is dropped.
        encode_atom(out, *vstd::slice::slice_index_get(&rule.atoms, index));
""",
        expects=("invariant not satisfied", "model/mod.rs"),
        obligation="encode_body",
    ),
    Control(
        tree=POLICY_CANONICAL,
        kind="body",
        name="final-line-feed-dropped",
        path=MODEL_DIR / "mod.rs",
        anchor="""    push_bytes(out, &RBRACKET);
    push_bytes(out, &RBRACE);
    push_bytes(out, &LF);
""",
        replacement="""    push_bytes(out, &RBRACKET);
    push_bytes(out, &RBRACE);
    // NEGATIVE CONTROL: the final line feed is dropped.
""",
        expects=("postcondition not satisfied", "model/mod.rs"),
        obligation="push_footer",
    ),
    Control(
        tree=POLICY_CANONICAL,
        kind="spec",
        name="header-opening-brace-dropped",
        path=MODEL_DIR / "bytes.rs",
        anchor="""pub open spec fn header() -> Seq<u8> {
    LBRACE@ + PROFILE_KEY@ + QUOTE@ + PROFILE@ + QUOTE@ + COMMA@ + RULES_KEY@ + LBRACKET@
}
""",
        replacement="""pub open spec fn header() -> Seq<u8> {
    // NEGATIVE CONTROL: the object's opening brace is dropped from the
    // specification, while the encoder still writes it.
    PROFILE_KEY@ + QUOTE@ + PROFILE@ + QUOTE@ + COMMA@ + RULES_KEY@ + LBRACKET@
}
""",
        expects=("postcondition not satisfied", "model/"),
        obligation="lemma_render_empty_policy",
    ),
    Control(
        tree=POLICY_CANONICAL,
        kind="spec",
        name="rule-separator-not-consumed",
        path=PROOF_DIR / "policy_canonical_spec.rs",
        anchor="""                if rest.len() > 0 && rest[0] == COMMA@[0] {
                    match parse_rule_list_prefix(rest.subrange(1, rest.len() as int), (fuel - 1) as nat) {
""",
        replacement="""                if rest.len() > 0 && rest[0] == COMMA@[0] {
                    // NEGATIVE CONTROL: the list separator is not consumed.
                    match parse_rule_list_prefix(rest, (fuel - 1) as nat) {
""",
        expects=("postcondition not satisfied", "policy_canonical_injective.rs"),
        obligation="lemma_parse_rule_list_prefix_self",
    ),
    Control(
        tree=POLICY_CANONICAL,
        kind="spec",
        name="atom-names-aliased",
        path=MODEL_DIR / "tokens.rs",
        anchor="""    pub const LOCKED: [u8; 6] = [b'l', b'o', b'c', b'k', b'e', b'd'];
""",
        replacement="""    // NEGATIVE CONTROL: `locked` and `unlocked` now encode identically. One
    // edit, read by both the encoder and the specification, so refinement
    // still holds; the first obligation to fail is whichever proof reads the
    // constant first (D30).
    pub const LOCKED: [u8; 8] = [b'u', b'n', b'l', b'o', b'c', b'k', b'e', b'd'];
""",
        expects=("assertion failed", "policy_canonical_shape.rs"),
        obligation="lemma_names_plain",
    ),
    Control(
        tree=POLICY_CANONICAL,
        kind="spec",
        name="body-brackets-emptied",
        path=MODEL_DIR / "tokens.rs",
        anchor="""    pub const LBRACKET: [u8; 1] = [b'['];
    /// The closing bracket of the rule list and of a rule body.
    pub const RBRACKET: [u8; 1] = [b']'];
""",
        replacement="""    // NEGATIVE CONTROL: the body brackets become empty. `[[a],[b]]` and
    // `[[a,b]]` then collide. Both the encoder and the specification read
    // these constants, so refinement still holds; the first obligation to
    // fail is whichever proof reads the constant first.
    pub const LBRACKET: [u8; 0] = [];
    /// The closing bracket of the rule list and of a rule body.
    pub const RBRACKET: [u8; 0] = [];
""",
        expects=("postcondition not satisfied", "policy_canonical_witnesses.rs"),
        obligation="lemma_render_empty_policy",
    ),
    Control(
        tree=POLICY_CANONICAL,
        kind="spec",
        name="body-separator-not-consumed",
        path=PROOF_DIR / "policy_canonical_bodies.rs",
        anchor="""                if rest.len() > 0 && rest[0] == COMMA@[0] {
                    match parse_bodies_prefix(rest.subrange(1, rest.len() as int), (fuel - 1) as nat) {
""",
        replacement="""                if rest.len() > 0 && rest[0] == COMMA@[0] {
                    // NEGATIVE CONTROL: the body separator is not consumed.
                    match parse_bodies_prefix(rest, (fuel - 1) as nat) {
""",
        expects=("postcondition not satisfied", "policy_canonical_bodies.rs"),
        obligation="lemma_parse_bodies_prefix_self",
    ),
    Control(
        tree=POLICY_CANONICAL,
        kind="spec",
        name="body-parser-drops-atoms",
        path=PROOF_DIR / "policy_canonical_bodies.rs",
        anchor="""                        Some((atoms, tail)) => Some((seq![atom] + atoms, tail)),
""",
        replacement="""                        // NEGATIVE CONTROL: the parser drops the atom it read.
                        // Only the inversion lemmas read this parser, so this
                        // isolates the injectivity chain from the shape and
                        // witness proofs.
                        Some((atoms, tail)) => Some((atoms, tail)),
""",
        expects=("assertion failed", "policy_canonical_bodies.rs"),
        obligation="lemma_parse_atoms_any_self",
    ),
    Control(
        tree=POLICY_SEMANTICS,
        kind="body",
        name="head-atom-dropped",
        path=PROOF_DIR / "policy_semantics_spec.rs",
        anchor="""        holds(atoms[index]) && eval_body(holds, atoms, index + 1)
""",
        replacement="""        // NEGATIVE CONTROL: the head atom is dropped from the body fold.
        eval_body(holds, atoms, index + 1)
""",
        expects=("postcondition not satisfied", "policy_semantics_lemmas.rs"),
        obligation="lemma_eval_body_complete",
    ),
    Control(
        tree=POLICY_SEMANTICS,
        kind="spec",
        name="unlocked-becomes-locked",
        path=PROOF_DIR / "policy_semantics_spec.rs",
        anchor="""        Atom::Unlocked => !f.locked,
""",
        replacement="""        // NEGATIVE CONTROL: `unlocked` is no longer the complement of `locked`.
        Atom::Unlocked => f.locked,
""",
        expects=("postcondition not satisfied", "policy_semantics_lemmas.rs"),
        obligation="lemma_atom_preserved",
    ),
    Control(
        tree=POLICY_SEMANTICS,
        kind="spec",
        name="unlocked-request-arm-locked",
        path=PROOF_DIR / "policy_semantics_spec.rs",
        anchor="""        Atom::Unlocked => !r.resource_locked,
""",
        replacement="""        // NEGATIVE CONTROL: the request arm of `unlocked` is no longer the
        // complement of `locked`, independent of the fact arm.
        Atom::Unlocked => r.resource_locked,
""",
        expects=("postcondition not satisfied", "policy_semantics_lemmas.rs"),
        obligation="lemma_atom_preserved",
    ),
    Control(
        tree=POLICY_SEMANTICS,
        kind="spec",
        name="unlocked-cobug-both-evaluators",
        path=PROOF_DIR / "policy_semantics_spec.rs",
        anchor="""        Atom::Unlocked => !r.resource_locked,
""",
        replacement="""        // NEGATIVE CONTROL: the request arm of `unlocked` flips.
        Atom::Unlocked => r.resource_locked,
""",
        expects=(
            "postcondition not satisfied",
            "lemma_locked_unlocked_exclusive",
        ),
        obligation="lemma_locked_unlocked_exclusive",
        extra_edits=(
            Edit(
                anchor="""        Atom::Unlocked => !f.locked,
""",
                replacement="""        // NEGATIVE CONTROL: the fact arm flips with the request arm, so
        // `alpha` and the two folds agree on the co-bug. Only a complement
        // statement or a true/false witness pair can reject it.
        Atom::Unlocked => f.locked,
""",
            ),
        ),
    ),
    Control(
        tree=POLICY_SEMANTICS,
        kind="spec",
        name="empty-policy-allows",
        path=PROOF_DIR / "policy_semantics_spec.rs",
        anchor="""    if index >= rules.len() {
        false
    } else {
""",
        replacement="""    if index >= rules.len() {
        // NEGATIVE CONTROL: the empty policy allows.
        true
    } else {
""",
        expects=("postcondition not satisfied", "policy_semantics_lemmas.rs"),
        obligation="lemma_eval_rules_complete",
    ),
)
