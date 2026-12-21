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

Each control is a textual edit to a copy of one proof tree in a scratch
directory. The pinned Verus binary runs the unmodified copy first; the copy must
verify with zero errors, so a control cannot appear to work because the baseline
is already broken. Every edit's anchor must occur exactly once, so a control
fails closed when the source it describes has drifted rather than silently
replacing nothing.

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
RECOGNIZER_DIR = Path("src/frontend/recognizer")
KERNEL_DIR = RECOGNIZER_DIR / "kernel"
SETTLEMENT_DIR = Path("tests/toolchain/audit/settlement/decision")
MODEL_DIR = Path("src/ir/model")
CAPTURE_DIR = Path("tests/toolchain/boundary/capture")
PROOF_DIR = Path("verus")
VERSION_FILE = Path("tools/verus/VERSION")

#: The summary Verus prints once it has checked every function in the file.
RESULTS = re.compile(r"verification results:: (\d+) verified, (\d+) errors")

#: Verus errors name the function whose obligation failed.
ERROR = re.compile(r"^error", re.MULTILINE)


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
    sources=(PROOF_DIR, RECOGNIZER_DIR),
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
TREES: tuple[ProofTree, ...] = (ADMISSION, SETTLEMENT, CAPTURE, POLICY_CANONICAL)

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
)


@dataclass(frozen=True)
class Control:
    """One negative control: an edit and the failure a verifier must report.

    ``expects`` is a tuple of substrings that must all appear somewhere in the
    verifier output. They are searched for independently over the combined
    output, so a match shows the expected failure kind and source path both
    appear; it does not show the two belong to the same diagnostic, and it does
    not name an individual obligation. See :func:`require_rejection`.
    """

    tree: ProofTree
    kind: str
    name: str
    path: Path
    anchor: str
    replacement: str
    expects: tuple[str, ...]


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
    ),
    Control(
        tree=ADMISSION,
        kind="spec",
        name="adjacent-token-overlap-allowed",
        path=PROOF_DIR / "admission_spec.rs",
        anchor="""    &&& (forall|j: int| 0 <= j < m ==> #[trigger] token_at(s, p[j] as int, k[j]))
    &&& if m == 0 {
        true
    } else {
        &&& trivia(s, 0, p[0] as int, false)
        &&& (forall|j: int|
            0 < j < m ==> p[j - 1] as int + k[j - 1]@.len() < #[trigger] p[j] as int && trivia(
""",
        replacement="""    &&& (forall|j: int| 0 <= j < m ==> #[trigger] token_at(s, p[j] as int, k[j]))
    &&& if m == 0 {
        true
    } else {
        &&& trivia(s, 0, p[0] as int, false)
        &&& (forall|j: int|
            // NEGATIVE CONTROL: adjacent tokens may overwrite the previous token's end.
            0 < j < m ==> p[j - 1] as int + k[j - 1]@.len() <= #[trigger] p[j] as int && trivia(
""",
        expects=(
            "assertion failed",
            "admission_spans/lemmas.rs",
            "lemma_offsets_monotone",
        ),
    ),
    Control(
        tree=ADMISSION,
        kind="spec",
        name="empty-token-clause-dropped",
        path=PROOF_DIR / "admission_spec.rs",
        anchor="""    &&& p.len() == m
    &&& (forall|j: int| 0 <= j < m ==> #[trigger] k[j]@.len() > 0)
    &&& (forall|j: int| 0 <= j < m ==> #[trigger] token_at(s, p[j] as int, k[j]))
""",
        replacement="""    &&& p.len() == m
    // NEGATIVE CONTROL: the non-empty-token clause is dropped.
    &&& (forall|j: int| 0 <= j < m ==> #[trigger] token_at(s, p[j] as int, k[j]))
""",
        expects=(
            "assertion failed",
            "admission_spans/lemmas.rs",
            "assert(span_start(offsets, a) < span_end(offsets, toks, b))",
            "lemma_offsets_monotone",
        ),
    ),
    Control(
        tree=ADMISSION,
        kind="spec",
        name="token-presence-clause-dropped",
        path=PROOF_DIR / "admission_spec.rs",
        anchor="""    &&& (forall|j: int| 0 <= j < m ==> #[trigger] k[j]@.len() > 0)
    &&& (forall|j: int| 0 <= j < m ==> #[trigger] token_at(s, p[j] as int, k[j]))
""",
        replacement="""    &&& (forall|j: int| 0 <= j < m ==> #[trigger] k[j]@.len() > 0)
    // NEGATIVE CONTROL: the token-presence clause is dropped.
""",
        expects=(
            "assertion failed",
            "admission_spans/lemmas.rs",
            "assert((offsets[b] as int) + toks[b]@.len() <= (s.len() as int))",
        ),
    ),
    Control(
        tree=ADMISSION,
        kind="body",
        name="span-end-token-length-dropped",
        path=RECOGNIZER_DIR / "spans.rs",
        anchor="        let Some(end) = base.checked_add(token.len()) else {\n",
        replacement="""        // NEGATIVE CONTROL: the span end omits the last token's length.
        let Some(end) = base.checked_add(0) else {\n""",
        expects=("assertion failed", "frontend/recognizer/spans.rs"),
    ),
    Control(
        tree=ADMISSION,
        kind="body",
        name="reversed-group-check-dropped",
        path=RECOGNIZER_DIR / "spans.rs",
        anchor="        if group.first > group.last {\n",
        replacement="""        // NEGATIVE CONTROL: a reversed group passes the check.
        if group.first > group.last && false {\n""",
        expects=("assertion failed", "frontend/recognizer/spans.rs", "group.first <= group.last"),
    ),
    Control(
        tree=ADMISSION,
        kind="body",
        name="spans-always-none",
        path=RECOGNIZER_DIR / "spans.rs",
        anchor="    Some(out)\n}\n",
        replacement="""    // NEGATIVE CONTROL: spans refuses every input.
    let _ = out;
    None
}\n""",
        expects=("postcondition not satisfied", "frontend/recognizer/spans.rs"),
    ),
    Control(
        tree=ADMISSION,
        kind="body",
        name="hash-token-check-dropped",
        path=RECOGNIZER_DIR / "span_checks.rs",
        anchor="        let permitted = (0x20..=0x7e).contains(&byte) && byte != b'#';\n",
        replacement="""        // NEGATIVE CONTROL: a token may contain `#`.
        let permitted = (0x20..=0x7e).contains(&byte);\n""",
        expects=("assertion failed", "frontend/recognizer/span_checks.rs"),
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


def apply_control(root: Path, control: Control) -> str:
    """Return ``control.path``'s text with the control's single edit applied.

    The anchor must occur exactly once. Zero occurrences means the source has
    drifted from what the control describes; more than one means the edit would
    not be the bounded change the control claims, so both fail closed.
    """
    path = root / control.path
    try:
        source = path.read_text(encoding="utf-8")
    except OSError as error:
        raise ControlError(f"cannot read {control.path}: {error}") from error
    found = source.count(control.anchor)
    if found != 1:
        raise ControlError(
            f"control {control.name}: expected one anchor in {control.path}, "
            f"found {found}"
        )
    return source.replace(control.anchor, control.replacement, 1)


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
            [str(verus), str(entry)],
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


def require_rejection(
    control: Control, control_run: subprocess.CompletedProcess[str]
) -> str:
    """Require Verus to reject the edited proof with the expected diagnostic.

    The match is textual and each expected item is searched for independently
    over the combined output. A control therefore shows that its edit was
    detected and that the expected failure kind and source path both appear
    somewhere; it does not show the two belong to the same diagnostic, and it
    does not show the first failing obligation is the one the specification
    intended to defend.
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
    missing = [expected for expected in control.expects if expected not in output]
    if missing:
        raise ControlError(
            f"control {control.name}: Verus failed, but the output lacks "
            f"{', '.join(repr(item) for item in missing)}"
        )
    return " + ".join(control.expects)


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
                control, runner(verus, z3, scratch, tree.entry)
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
