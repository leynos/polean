#!/usr/bin/env -S uv run python
# /// script
# requires-python = ">=3.11"
# dependencies = []
# ///
"""Show that each Verus proof is sensitive to the code and the specification.

A passing verifier run establishes that the proof discharges the obligations it
is given. It does not establish that those obligations respond to a defect. This
command boundary wires the static control catalogue, the forbidden-construct
scanner and the verifier runner together, and reports each control's evidence.

The runner invokes the pinned verifier on a disposable copy under ``target/``
of each proof tree. Every edit's anchor must occur exactly once, and each
control passes only when
Verus rejects the edited copy at the control's declared obligation for the
expected reason. The scan and the controls are described in
``verus_control_scanner`` and ``verus_control_runner``; the catalogue lives in
``verus_control_catalogue``. Nothing here edits the working tree, and this
script runs no Cargo or repository gate.
"""

from __future__ import annotations

import argparse
import sys
from collections.abc import Sequence
from pathlib import Path

from verus_control_catalogue import CONTROLS, TREES
from verus_control_runner import (
    ROOT,
    ControlError,
    check,
    run_verus,
    verus_paths,
)
from verus_control_scanner import ForbiddenConstructError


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
    try:
        for line in check(root, TREES, CONTROLS, verus, z3, runner=run_verus):
            print(line)
    except ForbiddenConstructError as error:
        for finding in error.findings:
            print(f"forbidden construct: {finding}", file=sys.stderr)
        return 1
    except ControlError as error:
        print(f"negative control failed: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
