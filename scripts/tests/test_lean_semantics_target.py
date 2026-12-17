"""Wiring tests for the `lean-semantics` Makefile target.

`make lean-semantics` runs the eight focused semantics tests, but only after it
has counted the selection: a filtered `cargo test` that matches nothing exits
zero and reports success with no work done. The recipe therefore lists the
selection first and fails when fewer than eight tests would run.

These tests read the recipe text and drive it with stand-ins, so no Lean
toolchain, Cargo build, or repository gate runs. They establish that the
zero-selection guard exists and fires; they establish nothing about the
semantics themselves, which is the real lane's business.
"""

from __future__ import annotations

import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

import pytest

ROOT = Path(__file__).resolve().parents[2]
EXPECTED = 8

#: A `cargo` stand-in that answers `--list` with a fixed number of test names.
FAKE_CARGO = '''#!{python}
"""Count tests as a filtered `cargo test --list` would, then report success."""

import os
import sys

names = int(os.environ.get("FAKE_TEST_COUNT", "0"))
if "--list" in sys.argv:
    for index in range(names):
        print(f"smoke::semantics::case_{{index}}: test")
    sys.exit(0)
sys.exit(0)
'''


def recipe(target: str) -> str:
    """Return one Makefile target's recipe text."""
    makefile = (ROOT / "Makefile").read_text(encoding="utf-8")
    pattern = rf"^{re.escape(target)}:[^\n]*\n((?:\t[^\n]*\n)*)"
    match = re.search(pattern, makefile, re.MULTILINE)
    assert match, f"the Makefile must define {target}"
    return match.group(1)


@pytest.fixture
def stand_in(tmp_path: Path) -> Path:
    """Write a `cargo` stand-in and a Makefile whose pins resolve."""
    bin_dir = tmp_path / "bin"
    bin_dir.mkdir()
    cargo = bin_dir / "cargo"
    cargo.write_text(FAKE_CARGO.format(python=sys.executable), encoding="utf-8")
    cargo.chmod(0o755)
    # The Makefile reads these pins at parse time, so a copy without them would
    # stop before reaching the target under test.
    for relative in ("tools/rust-prover-tools/REF", "tools/verus/VERSION"):
        destination = tmp_path / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copy(ROOT / relative, destination)
    # `lean-semantics` depends on `tools`, which provisions the pinned Lean and
    # OPA downloads. A stub records that it was asked and needs no network.
    provisioner = tmp_path / "scripts" / "provision_tools.py"
    provisioner.parent.mkdir(parents=True)
    provisioner.write_text("raise SystemExit(0)\n", encoding="utf-8")
    (tmp_path / "Makefile").write_text(
        (ROOT / "Makefile").read_text(encoding="utf-8"), encoding="utf-8"
    )
    return bin_dir


def make(tmp_path: Path, bin_dir: Path, count: int) -> subprocess.CompletedProcess[str]:
    """Run the target with the stand-in counting `count` selected tests."""
    environment = dict(os.environ)
    environment["PATH"] = os.pathsep.join([str(bin_dir), environment.get("PATH", "")])
    environment["FAKE_TEST_COUNT"] = str(count)
    executable = shutil.which("make")
    assert executable, "the test needs make on PATH"
    return subprocess.run(
        [executable, "--no-print-directory", "-C", str(tmp_path), "lean-semantics"],
        capture_output=True,
        text=True,
        timeout=120,
        check=False,
        env=environment,
    )


def test_the_recipe_counts_the_selection_before_running_it() -> None:
    """The guard lists the selection and compares it with the expected count."""
    text = recipe("lean-semantics")
    assert "--ignored --list smoke::semantics::" in text, (
        "the guard counts the same selection the run uses"
    )
    assert f'"$$count" -lt {EXPECTED}' in text, "the guard names the expected count"


def test_a_zero_selection_fails_closed(tmp_path: Path, stand_in: Path) -> None:
    """A filter that matches nothing reports an error instead of a silent pass."""
    result = make(tmp_path, stand_in, count=0)
    assert result.returncode != 0, "a zero-work selection is a harness failure"
    assert "a zero-work selection is a harness failure" in result.stderr, (
        "the diagnostic explains why zero work fails"
    )
    assert "lean-semantics:" not in result.stderr, "the run was not started"


def test_a_short_selection_fails_closed(tmp_path: Path, stand_in: Path) -> None:
    """Fewer tests than the lane requires is also a failure."""
    result = make(tmp_path, stand_in, count=EXPECTED - 1)
    assert result.returncode != 0, "a short selection is a harness failure"


def test_a_full_selection_runs_the_lane(tmp_path: Path, stand_in: Path) -> None:
    """The expected number of tests clears the guard and the lane runs."""
    result = make(tmp_path, stand_in, count=EXPECTED)
    assert result.returncode == 0, result.stderr
    assert f"lean-semantics: {EXPECTED} tests selected" in result.stdout, (
        "the guard reports the count it accepted"
    )
