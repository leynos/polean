"""Opt-in issue 97 experiment. Solver results are search diagnostics only.

Run ``python validation/smt_spike.py`` from the repository root with the
packages and OPA on PATH as described in smt/README.md. Each line compares
one complete pair of solver batches with independent enumeration.
"""

import json
from pathlib import Path
from typing import cast

import cvc5.pythonic as cvc
import validate_design as oracle
import z3
from jsonschema import Draft202012Validator
from smt.adapter import SolverAPI
from smt.checks import Experiment, control
from smt.model import Policies
from smt.observation import Opa, observe_batch, observe_opa
from smt.timing import BackendResult, measure_batch


def run(
    policies: Policies,
    backends: dict[str, SolverAPI],
    experiment: Experiment,
) -> dict[str, float | BackendResult]:
    """Measure whole batches separately from calls to check and OPA.

    Parameters
    ----------
    experiment : Experiment
        Schema, runtime observer and clock for all models.
    backends : dict[str, SolverAPI]
        Solver modules keyed by diagnostic name.
    policies : Policies
        Fixture names mapped to their IR rule lists.

    Returns
    -------
    dict[str, float | BackendResult]
        Batch timings, diagnostic rows and runtime observations.

    Raises
    ------
    AssertionError
        Search disagrees with enumeration or a control fails.
    RuntimeError
        Runtime observation fails.
    """
    hits, enum_ms, scan_ms = control(
        policies, experiment.clock, negative_fixture="deny-all"
    )
    result: dict[str, float | BackendResult] = {"enum_ms": enum_ms, "scan_ms": scan_ms}
    for name, api in backends.items():
        batch = measure_batch(api, policies, hits, experiment)
        observed = observe_batch(
            policies, batch["rows"], experiment.domain, experiment.observe
        )
        batch["rows"] = observed
        result[name] = batch
    return result


if __name__ == "__main__":
    folders = {
        name: Path(oracle.policy_folder(name)) for name in oracle.EXPECTED_FAILURES
    }
    fixtures = {
        name: json.loads((folder / "policy.json").read_text())["rules"]
        for name, folder in folders.items()
    }
    schema = Draft202012Validator(
        json.loads(Path("contracts/request.schema.json").read_text())
    )
    backends = {"z3": cast("SolverAPI", z3), "cvc5": cast("SolverAPI", cvc)}
    opa = Opa("opa")
    experiment = Experiment(
        schema,
        lambda key, request, decision: observe_opa(
            folders[key], request, decision, opa
        ),
        split_fixture="baseline",
    )
    for _ in range(5):
        print(json.dumps(run(fixtures, backends, experiment)), flush=True)
