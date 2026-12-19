"""Parse Verus diagnostics and resolve the source locations they name.

This module owns the text side of negative-control attribution: it splits a
verifier run's combined output into diagnostic records, reads each record's
source location, and resolves that location to the function whose declaration
encloses it in the staged proof tree. It chooses no controls and runs no
verifier.
"""

from __future__ import annotations

import re
from pathlib import Path
from typing import TYPE_CHECKING

from verus_control_scanner import strip_comments

if TYPE_CHECKING:
    from verus_control_catalogue import Control


class ControlError(Exception):
    """A control could not be applied or did not fail as required."""


#: The location line of one diagnostic, as in `--> verus/lemmas.rs:32:13`.
LOCATION = re.compile(r"^\s*-->\s*(\S+)$", re.MULTILINE)

#: A top-level diagnostic record begins with one of these kinds.
DIAGNOSTIC = re.compile(r"^(?:error|warning|note|help):")

#: A supported function declaration, or any other `fn` token (excluding the
#: `fn(...)` pointer type). The name may follow `fn` on a later line.
TOKEN = re.compile(
    r"(?P<declaration>"
    r"^[ \t]*(?:pub(?:[ \t]*\([^)]*\))?[ \t]+)?"
    r"(?:const[ \t]+)?(?:async[ \t]+)?(?:unsafe[ \t]+)?"
    r"(?:extern[ \t]+(?:\"[^\"]*\"[ \t]+)?)?"
    r"(?:broadcast[ \t]+)?(?:(?:open|closed)[ \t]+)?"
    r"(?:(?:proof|spec|exec)[ \t]+)?fn[ \t\r\n]+(?P<name>\w+))"
    r"|(?P<unknown>\bfn\b(?!\s*\())",
    re.MULTILINE,
)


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
    output : str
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
    block : str
        One diagnostic record, as produced by :func:`diagnostics`.

    Returns
    -------
    str | None
        The first ``-->`` location in the record, as ``path:line:column``, or
        ``None`` when the record carries no location line.
    """
    location = LOCATION.search(block)
    return location.group(1) if location else None


def enclosing_function(scratch: Path, location: str) -> str | None:
    """The name of the function whose declaration encloses ``location``.

    A Verus diagnostic points at the failing obligation's ensures clause or
    assertion inside some function, so the nearest preceding declaration in
    that staged file names the obligation that failed. Comments and literal
    contents are blanked before matching so an example declaration in either
    cannot be mistaken for the enclosing function. A declaration's name may
    follow ``fn`` on a later line. Unsupported declaration forms are rejected
    with :class:`ControlError` rather than crediting the wrong function. The
    file is read from the scratch copy, which is what Verus checked.

    Parameters
    ----------
    scratch : Path
        The staged proof tree root Verus checked.
    location : str
        A ``path:line:column`` location as reported by :func:`located`.

    Returns
    -------
    str | None
        The enclosing function's name, or ``None`` when the location is
        malformed or no declaration precedes the location.

    Raises
    ------
    ControlError
        If the staged file cannot be read, or a preceding line names an
        unsupported declaration form, so the failure reaches ``main`` rather
        than being reported as an attribution mismatch.
    """
    parts = location.rsplit(":", 2)
    if len(parts) != 3:
        return None
    path_text, line_text, _column = parts
    try:
        line_number = int(line_text)
    except ValueError:
        return None
    try:
        source = (scratch / path_text).read_text(encoding="utf-8")
    except (OSError, UnicodeDecodeError) as error:
        message = f"cannot read staged source {path_text}: {error}"
        raise ControlError(message) from error
    stripped = strip_comments(source)
    enclosing = None
    for match in TOKEN.finditer(stripped):
        number = stripped.count("\n", 0, match.start()) + 1
        if number > line_number:
            break
        if match.group("name") is None:
            line = stripped.splitlines()[number - 1].strip()
            raise ControlError(
                f"unsupported function declaration in {path_text} at line "
                f"{number}: {line}"
            )
        enclosing = match.group("name")
    return enclosing


def explain_unattributed(
    control: Control,
    output: str,
    located_blocks: list[str],
    scratch: Path,
) -> str:
    """Explain why no located block attributed the control to its obligation.

    Parameters
    ----------
    control : Control
        The control that was not attributed.
    output : str
        The combined Verus output for the run.
    located_blocks : list[str]
        The located ``error:`` records found in ``output``.
    scratch : Path
        The staged tree root, used to resolve a record's location.

    Returns
    -------
    str
        A diagnostic naming the missing expectations, the absence of a
        location, or the functions that the matching records did name.

    Raises
    ------
    ControlError
        If a matching diagnostic names a staged source that cannot be read or
        contains a declaration form the resolver does not recognise.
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
