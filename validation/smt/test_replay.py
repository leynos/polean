"""Exercise the fixed proof templates and both opt-in command workflows."""

import json
import os
import subprocess
import sys
from collections import Counter
from typing import Any

import pytest

from .replay import ROOTS, Tools, expected, measure

pytestmark = pytest.mark.skipif(
    os.getenv("POLEAN_SMT_TEST") != "1", reason="opt-in SMT experiment"
)


def test_combined(source: str, tools: Tools) -> None:
    """Check exact coverage, declarations and foundations after replay."""
    report, _ = measure(source, tools)
    assert report == expected(), (
        "The combined audit must match all three roots and foundations"
    )


def test_weaker_goal(source: str, tools: Tools) -> None:
    """A weaker theorem replays but mismatches the expected statement."""
    weakened = source.replace(
        "reconstructed : isolation := by", "reconstructed : True := by"
    )
    weakened = weakened.replace(
        "  intro t w a o l\n  cases t <;> simp [reference]", "  trivial"
    )
    report, _ = measure(weakened, tools)
    assert report["replay"]["status"] == "accepted", (
        "The weaker theorem must replay for the statement control to be meaningful"
    )
    assert report["roots"][0]["declaration"]["statement"] == {
        "const": ["True"],
        "levels": [],
    }, "The mutated statement must be True"
    assert report != expected(), "Statement comparison must reject the weakened goal"


def test_wrong_split(source: str, tools: Tools) -> None:
    """An incomplete split must leave a specific open proof obligation."""
    wrong = source.replace(
        "cases t <;> simp [reference]", "cases w <;> simp [reference]"
    )
    with pytest.raises(RuntimeError, match="unsolved goals"):
        measure(wrong, tools)


def _records(script: str) -> list[dict[str, Any]]:
    """Require successful process exit and valid JSON on every output line."""
    result = subprocess.run(
        [sys.executable, script],
        check=True,
        capture_output=True,
        text=True,
        timeout=1200,
    )
    return [json.loads(line) for line in result.stdout.splitlines()]


def test_search_command() -> None:
    """Check the batch shape and observed decisions without pinning wall times."""
    records = _records("validation/smt_spike.py")
    assert len(records) == 5, "The search command must emit five rounds"
    for index, result in enumerate(records, 1):
        assert set(result) == {"enum_ms", "scan_ms", "z3", "cvc5"}, (
            f"Search round {index} must include both baselines and both solvers"
        )
        for backend in ("z3", "cvc5"):
            batch = result[backend]
            assert set(batch) == {
                "rows",
                "batch_ms",
                "numeric",
                "numeric_ms",
                "split",
            }, f"{backend} round {index} must include timings, rows and both probes"
            rows = [row for tasks in batch["rows"].values() for row in tasks.values()]
            assert Counter(row["status"] for row in rows) == {"sat": 13, "unsat": 36}, (
                f"{backend} round {index} must find 13 models and 36 unsatisfiable queries"
            )
            assert all(row["opa_agrees"] for row in rows if row["status"] == "sat"), (
                f"{backend} round {index} must agree with OPA on every concrete decision"
            )


def test_replay_command() -> None:
    """Require one combined and five separate audits per root."""
    records = _records("validation/smt/replay.py")
    assert Counter(row["case"] for row in records) == {
        "proofs": 1,
        **dict.fromkeys(ROOTS, 5),
    }, "Require one combined and five isolated audits per root"
    for index, row in enumerate(records, 1):
        assert set(row) == {"case", "compile_ms", "audit_ms"}, (
            f"Audit record {index} must include case and both timings"
        )
        assert row["compile_ms"] >= 0 and row["audit_ms"] >= 0, (
            f"Audit record {index} must have non-negative timings"
        )
