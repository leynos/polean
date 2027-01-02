"""Measure fixed Lean templates and compare worker observations for issue 97.

Run ``python3 validation/smt/replay.py`` from the repository root after
provisioning Lean and building polean-audit as described in README.md.
The script checks trusted examples only and prints timings to stdout.
"""

import json
import os
import subprocess
import tempfile
from collections.abc import Callable, Mapping
from dataclasses import dataclass
from pathlib import Path
from time import perf_counter_ns
from typing import Any

Report = dict[str, Any]

ROOTS = {
    "reconstructed": "isolation",
    "exhaustive": "isolation",
    "refuted": "violation",
}


@dataclass(frozen=True)
class Tools:
    """Trusted command configuration for one experiment.

    Attributes
    ----------
    lean : str
        Compiler executable.
    worker : Path
        Absolute path to the audit executable.
    workdir : Path
        Parent directory for disposable Lean jobs.
    env : Mapping[str, str]
        Process environment for both commands.
    launch : Callable
        Process runner with subprocess.run semantics.
    """

    lean: str
    worker: Path
    workdir: Path
    env: Mapping[str, str]
    launch: Callable[..., subprocess.CompletedProcess[str]] = subprocess.run


def _jobs(source: str) -> dict[str, str]:
    """Pair each fixed proof with exactly the same trusted definitions."""
    definitions, *blocks = source.split("-- Proof: ")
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
    source: str,
    tools: Tools,
    names: tuple[str, ...] = tuple(ROOTS),
    clock: Callable[[], int] = perf_counter_ns,
) -> tuple[Report, dict[str, float]]:
    """Compile only local templates in fresh directories and replay successful jobs.

    Parameters
    ----------
    source : str
        Trusted Spike module or a fixed negative control.
    tools : Tools
        Compiler, worker and process launcher.
    clock : Callable
        Monotonic nanosecond timer.
    names : tuple[str, ...]
        Exact root list for the worker.

    Returns
    -------
    tuple[Report, dict[str, float]]
        Worker observation and timings. The caller compares with expected().

    Raises
    ------
    RuntimeError
        Lean failed to compile the template.
    subprocess.SubprocessError
        A deadline expired or the worker failed.
    json.JSONDecodeError
        The worker output was malformed.
    """
    with tempfile.TemporaryDirectory(dir=tools.workdir) as directory:
        path = Path(directory).resolve()
        (path / "Spike.lean").write_text(source)
        start = clock()
        build = tools.launch(
            [tools.lean, "-DwarningAsError=true", "-o", "Spike.olean", "Spike.lean"],
            env=tools.env,
            check=False,
            cwd=path,
            text=True,
            capture_output=True,
            timeout=60,
        )
        compiled = clock()
        if build.returncode:
            raise RuntimeError(build.stdout + build.stderr)
        audit = tools.launch(
            [tools.worker, "Spike", *names],
            cwd=path,
            env=dict(tools.env, LEAN_PATH=str(path)),
            text=True,
            capture_output=True,
            check=True,
            timeout=60,
        )
        replayed = clock()
        return json.loads(audit.stdout), {
            "compile_ms": (compiled - start) / 1e6,
            "audit_ms": (replayed - compiled) / 1e6,
        }


if __name__ == "__main__":
    source = Path(__file__).with_name("Spike.lean").read_text()
    tools = Tools(
        "lean",
        Path("lean/.lake/build/bin/polean-audit").resolve(),
        Path(".polean"),
        os.environ.copy(),
    )
    combined, timings = measure(source, tools)
    if combined != expected():
        raise AssertionError("unexpected combined worker report")
    print(json.dumps({"case": "proofs", **timings}))
    jobs = _jobs(source)
    for _ in range(5):
        for root, template in jobs.items():
            report, timings = measure(template, tools, (root,))
            if report != expected((root,)):
                raise AssertionError(f"unexpected worker report for {root}")
            print(json.dumps({"case": root, **timings}))
