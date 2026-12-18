"""The forbidden-construct scanner for the Verus proof trees.

The scanner blanks comments and literal contents while keeping line numbers,
then reports each occurrence of a construct that could make an obligation
vacuous or move it outside the kernel. It reads source text only; it runs no
verifier and owns no control catalogue.
"""

from __future__ import annotations

import re
from collections.abc import Sequence
from pathlib import Path

from verus_control_catalogue import ProofTree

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
    ("negated verus_keep_ghost", re.compile(r"not\s*\(\s*verus_keep_ghost\b")),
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

RAW_PREFIX = re.compile(r'(?:b|c)?r(#*)"')
CHAR_LITERAL = re.compile(r"'(?:\\.|[^'\\])'")


class ForbiddenConstructError(Exception):
    """A staged proof tree contains one or more forbidden constructs."""

    def __init__(self, findings: Sequence[str]) -> None:
        """Keep the scanner's findings for the command boundary to report."""
        self.findings = tuple(findings)
        super().__init__("; ".join(self.findings))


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
