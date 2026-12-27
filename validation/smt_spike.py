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
from smt.observation import Opa, observe_opa
from smt.timing import Experiment, run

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
    )
    for _ in range(5):
        print(json.dumps(run(fixtures, backends, experiment)), flush=True)
