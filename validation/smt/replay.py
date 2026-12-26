"""Measure fixed Lean templates and compare worker observations for issue 97."""

import json
import os
import subprocess
import tempfile
from pathlib import Path
from time import perf_counter_ns

SOURCE = Path(__file__).with_name("Spike.lean").read_text()
WORKER = Path("lean/.lake/build/bin/polean-audit").resolve()
ROOTS = {
    "reconstructed": "isolation",
    "exhaustive": "isolation",
    "refuted": "violation",
}


def expected():
    """Specify every root and the exact observed foundation budget independently."""
    roots = []
    for name, goal in ROOTS.items():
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


def measure(source, case="proofs"):
    """Compile only local templates in fresh directories and replay successful jobs."""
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
            [WORKER, "Spike", *ROOTS],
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


def reject_weaker_goal():
    """A weaker theorem replays but mismatches the expected statement."""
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


def reject_wrong_split():
    """An incomplete split must leave a specific open proof obligation."""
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
    for _ in range(5):
        if measure(SOURCE) != expected():
            raise AssertionError("unexpected worker report")
    reject_weaker_goal()
    reject_wrong_split()
