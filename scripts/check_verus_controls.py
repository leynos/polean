#!/usr/bin/env -S uv run python
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Show that each Verus proof is sensitive to the code and the specification.

A passing verifier run establishes that the proof discharges the obligations it
is given. It does not establish that those obligations respond to a defect. This
script supplies the missing negative evidence with two kinds of control:

* a **body control** removes one rule from the executable code, leaving the
  specification unchanged, and requires Verus to reject the result; and
* a **specification control** weakens one definition that the proof rests on,
  leaving the executable code unchanged, and requires Verus to report the
  expected failure kind and source path.

Each control is one or more textual edits to a copy of one proof tree in a
scratch directory. A control with several edits applies them together in one
run, so a co-bug that each edit would mask alone is still exercised. The pinned
Verus binary runs the unmodified copy first; the copy must verify with zero
errors, so a control cannot appear to work because the baseline is already
broken. Every edit's anchor must occur exactly once, so a control fails closed
when the source it describes has drifted rather than silently replacing
nothing.

Verus runs with ``--multiple-errors``, so one failing obligation cannot mask the
next. A control passes only when every expected substring appears inside a
single ``error:`` block that names a source location, and the function enclosing
that location is the control's declared ``obligation``. A block without a
location, a match split across blocks, or a failure in another function is
rejected. A passing control therefore shows that its own obligation rejected the
edit for the expected reason. It does not show that the obligation's statement is
the one the specification was written to defend, and no control here establishes
refinement between the companion and the Lean model.

Before any control runs, the script scans every proof tree's Rust sources for a
construct that would make an obligation vacuous or move it outside the kernel:
``assume``, ``admit``, ``assume_specification``, ``assume_new``, the
``verifier::external*`` escapes, ``exec_allows_no_decreases_clause``, a negated
``verus_keep_ghost`` guard, and ``axiom fn``. Comments are stripped first, so a
doc comment may name one without failing.

The controls never edit the working tree, and this script runs no Cargo or
repository gate. ``make verus`` invokes it after the ordinary proof run.

The verifier invocation is a dependency of :func:`check`, composed from
:func:`run_verus` at the command boundary, so a test observes the staged tree
without replacing a module global.
"""

from __future__ import annotations

import argparse
import os
import re
import shutil
import subprocess
import sys
import tempfile
from collections.abc import Callable, Sequence
from dataclasses import dataclass
from pathlib import Path

#: Runs the verifier on a staged proof tree and returns its completed process.
Runner = Callable[[Path, Path, Path, Path], subprocess.CompletedProcess[str]]

ROOT = Path(__file__).resolve().parents[1]
KERNEL_DIR = Path("tests/admission/recognizer/kernel")
SETTLEMENT_DIR = Path("tests/toolchain/audit/settlement/decision")
MODEL_DIR = Path("src/ir/model")
CAPTURE_DIR = Path("tests/toolchain/boundary/capture")
PROOF_DIR = Path("verus")
VERSION_FILE = Path("tools/verus/VERSION")

#: The summary Verus prints once it has checked every function in the file.
RESULTS = re.compile(r"verification results:: (\d+) verified, (\d+) errors")

#: Verus errors name the function whose obligation failed.
ERROR = re.compile(r"^error", re.MULTILINE)

#: The number of failing obligations Verus reports before it gives up. One
#: failing function would otherwise mask the next, and a control could then be
#: credited to the first error rather than the obligation it targets. Twenty is
#: comfortably above the two to sixteen errors a control produces here.
MULTIPLE_ERRORS = 20

#: The location line of one diagnostic, as in `--> verus/lemmas.rs:32:13`.
LOCATION = re.compile(r"^\s*-->\s*(\S+)$", re.MULTILINE)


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

#: A construct that would make an obligation vacuous, move it outside the
#: kernel, or hide it behind an escape hatch. Scanned over every proof tree's
#: sources, after `//` comments are stripped, because a doc comment may mention
#: one of these names without using it.
FORBIDDEN_CONSTRUCTS: tuple[tuple[str, re.Pattern[str]], ...] = (
    ("assume or admit", re.compile(r"\b(?:assume|admit)\s*\(")),
    ("assume_specification", re.compile(r"\bassume_specification\b")),
    ("assume_new", re.compile(r"\bassume_new\b")),
    (
        "verifier external escape",
        re.compile(
            r"verifier\s*(?:::|\(\s*)\s*external"
            r"(?:_body|_fn_specification|_type_specification"
            r"|_trait_specification|_trait_extension)?\b"
        ),
    ),
    (
        "exec_allows_no_decreases_clause",
        re.compile(r"\bexec_allows_no_decreases_clause\b"),
    ),
    ("negated verus_keep_ghost", re.compile(r"not\s*\(\s*verus_keep_ghost")),
    ("axiom fn", re.compile(r"\baxiom\s+fn\b")),
    (
        # An uninterpreted declaration asserts a property without a body or a
        # proof, so it can smuggle in an unproved fact. Match declaration
        # syntax, including the internal attribute the macro expands it to,
        # rather than any occurrence of the word: an ordinary identifier named
        # `uninterpreted` is not a declaration.
        "uninterpreted declaration",
        re.compile(
            r"\buninterp\s+(?:(?:open|closed|spec|proof|exec)\s+)*fn\b"
            r"|#\s*\[\s*verus\s*::\s*internal\s*\(\s*uninterp\s*\)\s*\]"
        ),
    ),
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


class ControlError(Exception):
    """A control could not be applied or did not fail as required."""


def pinned_version(root: Path) -> str:
    """The pinned Verus version, read from the pin file."""
    try:
        version = (root / VERSION_FILE).read_text(encoding="utf-8").strip()
    except OSError as error:
        raise ControlError(f"cannot read the Verus pin: {error}") from error
    if not version:
        raise ControlError(f"the Verus pin in {VERSION_FILE} is empty")
    return version


def verus_paths(root: Path) -> tuple[Path, Path]:
    """The pinned Verus and Z3 binaries."""
    version = pinned_version(root)
    return (
        root / ".verus" / version / "verus" / "verus",
        root / ".verus" / "z3" / "z3",
    )


def control_edits(control: Control) -> tuple[Edit, ...]:
    """Every edit a control applies, the primary one first.

    Parameters
    ----------
    control:
        The control whose edits are collected.

    Returns
    -------
    tuple[Edit, ...]
        The primary edit followed by ``control.extra_edits``, in application
        order.
    """
    primary = Edit(anchor=control.anchor, replacement=control.replacement)
    return (primary, *control.extra_edits)


def apply_control(root: Path, control: Control) -> str:
    """Return ``control.path``'s text with every one of the control's edits applied.

    The text is read from ``root / control.path``, the source or staged tree
    the caller names; no other snapshot is consulted. Each anchor must occur
    exactly once in the file as it stands when that edit is applied. Zero
    occurrences means the source has drifted from what the control describes;
    more than one means the edit would not be the bounded change the control
    claims, so both fail closed. Edits are applied in order, so a later edit's
    anchor may match text an earlier edit inserted, and a co-bug control can
    flip two arms of one evaluator together.

    Parameters
    ----------
    root:
        The directory holding the source or staged proof tree.
    control:
        The control whose edits are applied.

    Returns
    -------
    str
        The edited file text; the file on disk is not changed.

    Raises
    ------
    ControlError
        If the file cannot be read, or an edit's anchor does not occur exactly
        once.
    """
    path = root / control.path
    try:
        source = path.read_text(encoding="utf-8")
    except OSError as error:
        raise ControlError(f"cannot read {control.path}: {error}") from error
    for edit in control_edits(control):
        found = source.count(edit.anchor)
        if found != 1:
            raise ControlError(
                f"control {control.name}: expected one anchor in {control.path}, "
                f"found {found}"
            )
        source = source.replace(edit.anchor, edit.replacement, 1)
    return source


def stage(root: Path, scratch: Path, tree: ProofTree) -> None:
    """Copy one proof tree's sources into ``scratch`` at their relative paths.

    The proof entry point includes its modules with relative ``#[path]``
    attributes, and those modules include the specification and lemmas the same
    way, so the directory shape is part of the proof input.
    """
    for source in tree.sources:
        destination = scratch / source
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copytree(root / source, destination)


def run_verus(
    verus: Path, z3: Path, scratch: Path, entry: Path
) -> subprocess.CompletedProcess[str]:
    """Run the pinned Verus binary on the staged proof entry point."""
    environment = dict(os.environ)
    environment["VERUS_Z3_PATH"] = str(z3)
    try:
        return subprocess.run(
            # Report every failing obligation, not just the first, so a control
            # can be attributed to the obligation it targets rather than to
            # whichever error Verus happened to stop at.
            [str(verus), "--multiple-errors", str(MULTIPLE_ERRORS), str(entry)],
            cwd=scratch,
            env=environment,
            capture_output=True,
            text=True,
            check=False,
        )
    except OSError as error:
        raise ControlError(f"cannot run {verus}: {error}") from error


def results(output: str) -> tuple[int, int] | None:
    """The verified and error counts from Verus's summary, if it printed one."""
    match = RESULTS.search(output)
    if match is None:
        return None
    return int(match.group(1)), int(match.group(2))


def require_baseline(control_run: subprocess.CompletedProcess[str]) -> None:
    """Require the unmutated staged proof to verify with no errors."""
    output = control_run.stdout + control_run.stderr
    summary = results(output)
    if control_run.returncode != 0 or summary is None or summary[1] != 0:
        raise ControlError(
            "the unmodified staged proof did not verify, so no control can be "
            f"attributed to its edit (exit {control_run.returncode}); "
            f"summary: {summary}"
        )


DIAGNOSTIC = re.compile(r"^(?:error|warning|note|help):")


def diagnostics(output: str) -> list[str]:
    """Split Verus's output into its individual error records.

    Verus prints one top-level diagnostic per failing obligation or note, each
    beginning with a line that starts ``error:``, ``warning:``, ``note:`` or
    ``help:``. Every such line begins a new record, and the lines that follow,
    including indented notes and source labels, belong to that record. Only
    ``error:`` records are returned: a standalone warning or note can carry its
    own source location, and crediting a control to it would attribute a
    failure to an obligation no error named.

    Parameters
    ----------
    output:
        The combined standard output and standard error of one Verus run.

    Returns
    -------
    list[str]
        The ``error:`` records, each with its own kind, location and quoted
        expression; empty when the run reported no error.
    """
    records: list[str] = []
    for line in output.splitlines(keepends=True):
        if DIAGNOSTIC.match(line):
            records.append(line)
        elif records:
            records[-1] += line
    return [
        record for record in records if record.strip() and record.startswith("error:")
    ]


def located(block: str) -> str | None:
    """The source location a diagnostic names, or ``None`` if it names none.

    Parameters
    ----------
    block:
        One diagnostic record, as produced by :func:`diagnostics`.

    Returns
    -------
    str | None
        The first ``-->`` location in the record, as ``path:line:column``, or
        ``None`` when the record carries no location line.
    """
    location = LOCATION.search(block)
    return location.group(1) if location else None


DECLARATION = re.compile(
    r"^\s*(?:pub(?:\s*\([^)]*\))?\s+)?"
    r"(?:(?:proof|spec|open\s+spec)\s+)?fn\s+(\w+)"
)


def enclosing_function(scratch: Path, location: str) -> str | None:
    """The name of the function whose declaration encloses ``location``.

    A Verus diagnostic points at the failing obligation's ensures clause or
    assertion inside some function, so the nearest preceding ``fn`` declaration
    in that staged file names the obligation that failed. The file is read from
    the scratch copy, which is what Verus checked.

    Parameters
    ----------
    scratch:
        The staged proof tree root Verus checked.
    location:
        A ``path:line:column`` location as reported by :func:`located`.

    Returns
    -------
    str | None
        The enclosing function's name, or ``None`` when the location is
        malformed, the staged file cannot be read, or no declaration precedes
        the location.
    """
    parts = location.rsplit(":", 2)
    if len(parts) != 3:
        return None
    path_text, line_text, _column = parts
    try:
        line_number = int(line_text)
        source = (scratch / path_text).read_text(encoding="utf-8")
    except (ValueError, OSError):
        return None
    enclosing = None
    for number, text in enumerate(source.splitlines(), 1):
        declaration = DECLARATION.match(text)
        if declaration:
            enclosing = declaration.group(1)
        if number >= line_number:
            break
    return enclosing


def require_rejection(
    control: Control,
    control_run: subprocess.CompletedProcess[str],
    scratch: Path,
) -> str:
    """Require Verus to reject the edited proof at the control's own obligation.

    Every expected substring must appear within a single ``error:`` record that
    also names a source location, and the function enclosing that location must
    be ``control.obligation``. A record without a location, a match split across
    records, or a failure in some other function is rejected: a control shows
    that its intended obligation failed, not merely that something did. This
    still does not show that the obligation's statement is the one the
    specification was written to defend, and establishes no refinement between
    the companion and the Lean model.

    Parameters
    ----------
    control:
        The control that was applied.
    control_run:
        The completed Verus process for the edited staged tree.
    scratch:
        The staged tree root the process checked, read to resolve locations.

    Returns
    -------
    str
        The evidence phrase naming the expectations, the located diagnostic
        and the enclosing obligation.

    Raises
    ------
    ControlError
        If Verus accepted the defect, failed without reporting an error, or
        reported no located ``error:`` record at the control's obligation that
        contained every expected substring.
    """
    output = control_run.stdout + control_run.stderr
    if control_run.returncode == 0:
        raise ControlError(f"control {control.name}: Verus accepted the defect")
    summary = results(output)
    if summary is None or summary[1] == 0:
        if not ERROR.search(output):
            raise ControlError(
                f"control {control.name}: Verus failed without reporting an "
                f"error (exit {control_run.returncode})"
            )
    located_blocks = [block for block in diagnostics(output) if located(block)]
    attributed: list[tuple[str, str, str]] = []
    for block in located_blocks:
        where = located(block)
        if where is None or not all(item in block for item in control.expects):
            continue
        obligation = enclosing_function(scratch, where)
        if obligation == control.obligation:
            attributed.append((block, where, obligation))
    if not attributed:
        raise ControlError(
            f"control {control.name}: Verus failed, but "
            f"{explain_unattributed(control, output, located_blocks, scratch)}; a "
            "control is attributed only to one located diagnostic at its own "
            f"obligation {control.obligation!r}"
        )
    (_block, where, obligation) = attributed[0]
    return " + ".join(control.expects) + f" at {where} in {obligation}"


def explain_unattributed(
    control: Control,
    output: str,
    located_blocks: list[str],
    scratch: Path,
) -> str:
    """Explain why no located block attributed the control to its obligation.

    Parameters
    ----------
    control:
        The control that was not attributed.
    output:
        The combined Verus output for the run.
    located_blocks:
        The located ``error:`` records found in ``output``.
    scratch:
        The staged tree root, used to resolve a record's location.

    Returns
    -------
    str
        A diagnostic naming the missing expectations, the absence of a
        location, or the functions that the matching records did name.
    """
    missing = [expected for expected in control.expects if expected not in output]
    if missing:
        return f"the output lacks {', '.join(repr(item) for item in missing)}"
    if not located_blocks:
        return "no diagnostic named a source location"
    observed = sorted(
        {
            name
            for block in located_blocks
            if all(item in block for item in control.expects)
            for name in [enclosing_function(scratch, located(block) or "")]
            if name is not None
        }
    )
    return (
        f"no located diagnostic at {control.obligation!r} contains them all "
        f"(the matching diagnostics named {observed or 'no function'})"
    )


RAW_PREFIX = re.compile(r'(?:b|c)?r(#*)"')
CHAR_LITERAL = re.compile(r"'(?:\\.|[^'\\])'")


def _blank(fragment: str) -> str:
    """Replace a literal's or comment's contents with spaces, keeping newlines."""
    return "".join("\n" if character == "\n" else " " for character in fragment)


def _consume_line_comment(text: str, index: int) -> int:
    """Return the index just past the line comment starting at `index`."""
    stop = text.find("\n", index)
    return len(text) if stop == -1 else stop


def _consume_block_comment(text: str, index: int) -> int:
    """Return the index just past the possibly nested block comment at `index`."""
    depth = 0
    cursor = index
    while cursor < len(text):
        if text.startswith("/*", cursor):
            depth += 1
            cursor += 2
            continue
        if text.startswith("*/", cursor):
            depth -= 1
            cursor += 2
            if depth == 0:
                return cursor
            continue
        cursor += 1
    return len(text)


def _consume_string(text: str, index: int) -> int:
    """Return the index just past the string literal opening at `index`."""
    cursor = index + 1
    while cursor < len(text):
        if text[cursor] == "\\" and cursor + 1 < len(text):
            cursor += 2
            continue
        cursor += 1
        if text[cursor - 1] == '"':
            return cursor
    return len(text)


def _consume_raw_string(text: str, index: int) -> int | None:
    """Return the index past a raw string at `index`, or `None` if none starts."""
    opening = RAW_PREFIX.match(text, index)
    if not opening:
        return None
    closing = '"' + opening.group(1)
    stop = text.find(closing, opening.end())
    return len(text) if stop == -1 else stop + len(closing)


def strip_comments(text: str) -> str:
    """Blank comments and literal contents, keeping line numbers.

    A `//` or `/*` inside a string or a raw string does not begin a comment, a
    `"` in a character literal does not open a string, and a forbidden word
    inside any literal or comment is not code. Block comments nest in Rust, so
    the scanner counts depth. Every branch returns the index it stopped at, and
    the loop below only dispatches and advances.
    """
    kept: list[str] = []
    index = 0
    while index < len(text):
        raw = _consume_raw_string(text, index)
        if raw is not None:
            kept.append(_blank(text[index:raw]))
            index = raw
            continue
        if text.startswith("//", index):
            stop = _consume_line_comment(text, index)
            kept.append(_blank(text[index:stop]))
            index = stop
            continue
        if text.startswith("/*", index):
            stop = _consume_block_comment(text, index)
            kept.append(_blank(text[index:stop]))
            index = stop
            continue
        character = text[index]
        if character == '"':
            stop = _consume_string(text, index)
            kept.append(_blank(text[index:stop]))
            index = stop
            continue
        if character == "'":
            literal = CHAR_LITERAL.match(text, index)
            if literal:
                kept.append(_blank(literal.group(0)))
                index = literal.end()
                continue
        kept.append(character)
        index += 1
    return "".join(kept)


def scan_source(path: Path, text: str) -> list[str]:
    """Return one finding for each forbidden construct in `text`."""
    stripped = strip_comments(text)
    findings: list[str] = []
    for name, pattern in FORBIDDEN_CONSTRUCTS:
        for match in pattern.finditer(stripped):
            line = stripped.count("\n", 0, match.start()) + 1
            findings.append(f"{path}:{line}: {name}")
    return findings


def scan_tree(root: Path, tree: ProofTree) -> list[str]:
    """Scan every Rust source of one proof tree for a forbidden construct."""
    paths: dict[Path, None] = {tree.entry: None}
    for source in tree.sources:
        for path in sorted((root / source).rglob("*.rs")):
            paths.setdefault(path.relative_to(root), None)
    findings: list[str] = []
    for relative in paths:
        findings.extend(scan_source(relative, (root / relative).read_text(encoding="utf-8")))
    return findings


def scan_trees(root: Path, trees: Sequence[ProofTree]) -> list[str]:
    """Scan every proof tree once, in the order given."""
    findings: list[str] = []
    for tree in trees:
        findings.extend(scan_tree(root, tree))
    return findings


def check_tree(
    root: Path,
    tree: ProofTree,
    controls: Sequence[Control],
    verus: Path,
    z3: Path,
    *,
    runner: Runner,
) -> list[str]:
    """Run one tree's baseline and ``controls`` in a fresh scratch tree.

    The controls are supplied rather than selected here, so a caller can check a
    tree against a collection this module does not configure. A tree with no
    controls is a configuration fault: a verified proof with no negative evidence
    would otherwise report success with nothing to show.
    """
    if not controls:
        message = f"tree {tree.name} has no controls to replay"
        raise ControlError(message)
    lines: list[str] = []
    with tempfile.TemporaryDirectory(
        prefix=f"polean-verus-controls-{tree.name}-"
    ) as directory:
        scratch = Path(directory)
        stage(root, scratch, tree)
        require_baseline(runner(verus, z3, scratch, tree.entry))
        staged_baseline = {
            path: (scratch / path).read_text(encoding="utf-8")
            for path in {control.path for control in controls}
        }
        for control in controls:
            for path, text in staged_baseline.items():
                (scratch / path).write_text(text, encoding="utf-8")
            (scratch / control.path).write_text(
                apply_control(root, control), encoding="utf-8"
            )
            diagnostic = require_rejection(
                control, runner(verus, z3, scratch, tree.entry), scratch
            )
            lines.append(
                f"{control.kind}:{control.name}: rejected; "
                f"output contained {diagnostic}"
            )
    return lines


def check(
    root: Path,
    trees: Sequence[ProofTree],
    controls: Sequence[Control],
    verus: Path,
    z3: Path,
    *,
    runner: Runner,
) -> list[str]:
    """Run each tree's baseline and the controls that name it.

    The trees and controls are supplied rather than read from this module's
    configuration, which :func:`main` selects at the command boundary. `runner`
    is the dependency that invokes the verifier, so a test can observe the staged
    tree without replacing a module global.

    Returns one evidence line per control. Raises :class:`ControlError` on a tree
    with no controls, or on the first control that does not behave as required.
    """
    lines: list[str] = []
    for tree in trees:
        selected = tuple(control for control in controls if control.tree == tree)
        lines.extend(check_tree(root, tree, selected, verus, z3, runner=runner))
    return lines


def main(argv: Sequence[str] | None = None) -> int:
    """Parse the command line and run the controls."""
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--root", type=Path, default=ROOT, help="repository root")
    parser.add_argument("--verus", type=Path, help="pinned Verus binary")
    parser.add_argument("--z3", type=Path, help="pinned Z3 binary")
    arguments = parser.parse_args(argv)
    root = arguments.root.resolve()
    default_verus, default_z3 = verus_paths(root)
    verus = (arguments.verus or default_verus).resolve()
    z3 = (arguments.z3 or default_z3).resolve()
    if not verus.is_file():
        print(f"Verus is not installed at {verus}; run 'make install-verus'", file=sys.stderr)
        return 2
    if not z3.is_file():
        print(f"Z3 is not installed at {z3}; run 'make install-verus'", file=sys.stderr)
        return 2
    findings = scan_trees(root, TREES)
    if findings:
        for finding in findings:
            print(f"forbidden construct: {finding}", file=sys.stderr)
        return 1
    try:
        for line in check(root, TREES, CONTROLS, verus, z3, runner=run_verus):
            print(line)
    except ControlError as error:
        print(f"negative control failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
