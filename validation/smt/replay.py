"""Measure fixed Lean templates and compare worker observations for issue 97.

Run ``python3 validation/smt/replay.py`` from the repository root after
provisioning Lean and building polean-audit as described in README.md.
The script checks trusted examples only and prints timings to stdout.
"""

import json
import os
import subprocess
import tempfile
from pathlib import Path
from time import perf_counter_ns
from typing import Any

Report = dict[str, Any]

SOURCE = Path(__file__).with_name("Spike.lean").read_text()
WORKER = Path("lean/.lake/build/bin/polean-audit").resolve()
ROOTS = {
    "reconstructed": "isolation",
    "exhaustive": "isolation",
    "refuted": "violation",
}


def _jobs() -> dict[str, str]:
    """Pair each fixed proof with exactly the same trusted definitions."""
    definitions, *blocks = SOURCE.split("-- Proof: ")
    jobs = {}
    for block in blocks:
        name, proof = block.split("\n", 1)
        if name not in ROOTS or name in jobs:
            raise ValueError(f"unexpected proof block {name}")
        jobs[name] = definitions + proof
    if jobs.keys() != ROOTS.keys():
        raise ValueError("missing proof block")
    return jobs


def expected(names: tuple[str, ...] = tuple(ROOTS)) -> Report:
    """Specify every root and the exact observed foundation budget independently.

    Parameters
    ----------
    names : tuple[str, ...]
        Independently selected roots for the combined or isolated job.

    Returns
    -------
    Report
        Complete expected worker observation for the requested roots.
    """
    roots = []
    for name in names:
        goal = ROOTS[name]
        declaration = {
            "kind": "theorem",
            "statement": {"const": [goal], "levels": []},
            "axioms": [["propext"]] if name == "reconstructed" else [],
        }
        roots.append({"name": [name], "declaration": declaration})
    return {
        "schema_version": "polean.audit-report.v0",
        "githash": "eb6cafb7290e8bd5f2937522d8d804f58f02bafc",
        "module": ["Spike"],
        "replay": {"modules": [["Spike"]], "status": "accepted"},
        "roots": roots,
    }


def measure(
    source: str, case: str = "proofs", names: tuple[str, ...] = tuple(ROOTS)
) -> Report:
    """Compile only local templates in fresh directories and replay successful jobs.

    Parameters
    ----------
    source : str
        Trusted Spike module or a fixed negative control.
    case : str
        Label for the timing record printed to stdout.
    names : tuple[str, ...]
        Exact root list for the worker.

    Returns
    -------
    Report
        Worker observation. The caller must compare it with expected().

    Raises
    ------
    RuntimeError
        Lean failed to compile the template.
    subprocess.SubprocessError
        A deadline expired or the worker failed.
    json.JSONDecodeError
        The worker output was malformed.
    """
    with tempfile.TemporaryDirectory(dir=".polean") as directory:
        path = Path(directory).resolve()
        (path / "Spike.lean").write_text(source)
        start = perf_counter_ns()
        build = subprocess.run(
            ["lean", "-DwarningAsError=true", "-o", "Spike.olean", "Spike.lean"],
            check=False,
            cwd=path,
            text=True,
            capture_output=True,
            timeout=60,
        )
        compiled = perf_counter_ns()
        if build.returncode:
            raise RuntimeError(build.stdout + build.stderr)
        audit = subprocess.run(
            [WORKER, "Spike", *names],
            cwd=path,
            env=dict(os.environ, LEAN_PATH=str(path)),
            text=True,
            capture_output=True,
            check=True,
            timeout=60,
        )
        replayed = perf_counter_ns()
        print(
            json.dumps(
                {
                    "case": case,
                    "compile_ms": (compiled - start) / 1e6,
                    "audit_ms": (replayed - compiled) / 1e6,
                }
            )
        )
        return json.loads(audit.stdout)


def reject_weaker_goal() -> None:
    """A weaker theorem replays but mismatches the expected statement.

    Raises
    ------
    AssertionError
        The weaker statement failed to replay or matched the original.
    """
    weakened = SOURCE.replace(
        "reconstructed : isolation := by", "reconstructed : True := by"
    )
    weakened = weakened.replace(
        "  intro t w a o l\n  cases t <;> simp [reference]", "  trivial"
    )
    report = measure(weakened, "weakened")
    changed = report["roots"][0]["declaration"]["statement"]
    if report["replay"]["status"] != "accepted" or changed != {
        "const": ["True"],
        "levels": [],
    }:
        raise AssertionError("control did not produce True")
    if report == expected():
        raise AssertionError("weakened goal control")


def reject_wrong_split() -> None:
    """An incomplete split must leave a specific open proof obligation.

    Raises
    ------
    AssertionError
        The incorrect split unexpectedly closed the goal.
    """
    try:
        measure(
            SOURCE.replace(
                "cases t <;> simp [reference]", "cases w <;> simp [reference]"
            )
        )
    except RuntimeError as error:
        if "unsolved goals" in str(error):
            return
        raise
    raise AssertionError("incorrect split closed the goal")


if __name__ == "__main__":
    if measure(SOURCE) != expected():
        raise AssertionError("unexpected combined worker report")
    jobs = _jobs()
    for _ in range(5):
        for root, template in jobs.items():
            if measure(template, root, (root,)) != expected((root,)):
                raise AssertionError(f"unexpected worker report for {root}")
    reject_weaker_goal()
    reject_wrong_split()
