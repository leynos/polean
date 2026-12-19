"""The Verus negative-control runner: staging, invocation and attribution.

The runner copies a proof tree into a disposable scratch directory under
``target/``, runs the verifier through an injected :data:`Runner`, applies
each control's anchored edits and attributes a rejection to the diagnostic
block at the control's declared obligation. It takes its trees, controls and
runner as parameters; the command boundary wires the static catalogue,
scanner and pinned verifier into it.
"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import tempfile
from collections.abc import Callable, Sequence
from pathlib import Path

from verus_control_catalogue import Control, Edit, ProofTree
from verus_control_scanner import ForbiddenConstructError, scan_tree
from verus_diagnostics import (
    ControlError,
    diagnostics,
    enclosing_function,
    explain_unattributed,
    located,
)

#: Runs the verifier on a staged proof tree and returns its completed process.
Runner = Callable[[Path, Path, Path, Path], subprocess.CompletedProcess[str]]

ROOT = Path(__file__).resolve().parents[1]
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
    control : Control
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
    root : Path
        The directory holding the source or staged proof tree.
    control : Control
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
    control : Control
        The control that was applied.
    control_run : subprocess.CompletedProcess[str]
        The completed Verus process for the edited staged tree.
    scratch : Path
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
    tree against a collection this module does not configure. Each tree's
    baseline and controls run in a disposable copy under ``target/`` that is
    removed when the tree finishes. The staged tree is scanned for forbidden
    constructs before its baseline runs, so the verifier checks the same bytes
    the scanner accepted. Each control is applied to the restored staged
    baseline, not to the live checkout, so a concurrent edit to the source
    cannot enter the verifier input. A tree with no controls is a configuration
    fault: a verified proof with no negative evidence would otherwise report
    success with nothing to show.
    """
    if not controls:
        message = f"tree {tree.name} has no controls to replay"
        raise ControlError(message)
    target_dir = root / "target"
    try:
        target_dir.mkdir(parents=True, exist_ok=True)
    except OSError as error:
        raise ControlError(
            f"cannot create the scratch directory under {target_dir}: {error}"
        ) from error
    lines: list[str] = []
    with tempfile.TemporaryDirectory(
        prefix=f"polean-verus-controls-{tree.name}-", dir=target_dir
    ) as directory:
        scratch = Path(directory)
        stage(root, scratch, tree)
        findings = scan_tree(scratch, tree)
        if findings:
            raise ForbiddenConstructError(findings)
        require_baseline(runner(verus, z3, scratch, tree.entry))
        staged_baseline = {
            path: (scratch / path).read_text(encoding="utf-8")
            for path in {control.path for control in controls}
        }
        for control in controls:
            for path, text in staged_baseline.items():
                (scratch / path).write_text(text, encoding="utf-8")
            (scratch / control.path).write_text(
                apply_control(scratch, control), encoding="utf-8"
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

    The trees and controls are supplied rather than read from a module global,
    which the command boundary selects. `runner` is the dependency that invokes
    the verifier, so a test can observe the staged tree without replacing a
    module global.

    Returns one evidence line per control. Raises :class:`ControlError` on a tree
    with no controls, or on the first control that does not behave as required.
    """
    lines: list[str] = []
    for tree in trees:
        selected = tuple(control for control in controls if control.tree == tree)
        lines.extend(check_tree(root, tree, selected, verus, z3, runner=runner))
    return lines
