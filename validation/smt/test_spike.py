"""Exercise the adapter, model, observation and timing boundaries for issue 97.

Use make -f validation/smt/Makefile test with the provisioned tools on PATH.
"""

import copy
import os
import subprocess
from pathlib import Path
from typing import cast
from unittest import SkipTest
from unittest.mock import Mock, patch

import pytest

if os.getenv("POLEAN_SMT_TEST") != "1":
    raise SkipTest("opt-in SMT experiment")

import smt_spike
import validate_design as oracle
import z3
from jsonschema import ValidationError
from jsonschema.protocols import Validator

from . import adapter, timing
from .adapter import Batch, Row, SolverAPI, boolean_model, check
from .model import LIMIT, Rules, enumerate_policy, replay, scan
from .observation import Opa, observe_batch, observe_opa
from .timing import Experiment

API = cast("SolverAPI", z3)


def test_incomplete() -> None:
    """An unknown or interrupted engine provides no answer."""
    engine = Mock()
    engine.check.return_value = "unknown"
    assert check(engine, []) == "unresolved", "Unknown must leave the search unresolved"
    engine.check.side_effect = TimeoutError
    assert check(engine, []) == "unresolved", "Timeout must leave the search unresolved"


def test_invalid_witness(rules: Rules, domain: Validator) -> None:
    """Reject spurious, short and non-Boolean projections and numeric locks."""
    with pytest.raises(AssertionError, match="spurious witness"):
        replay(["True"] * 5, rules, "tenant-isolation", domain)
    with pytest.raises(ValueError, match="zip"):
        replay(["True"] * 4, rules, "tenant-isolation", domain)
    with pytest.raises(ValueError, match="non-Boolean"):
        boolean_model({"model": ["bogus"] * 5, "status": "sat", "check_ms": 0.0})
    request = oracle.concretize(dict.fromkeys(oracle.FACT_KEYS, True))
    request["resource"]["locked"] = 1
    with pytest.raises(ValidationError):
        domain.validate(request)


def test_oracles(rules: Rules) -> None:
    """Enumeration distinguishes vacuous safety from actual availability."""
    reference = enumerate_policy(rules)
    assert len(reference.pop("positive")) == 5, (
        "Reference policy must grant five vectors"
    )
    assert not any(reference.values()), "Reference policy must satisfy every claim"
    denied = enumerate_policy([])
    assert {key: len(rows) for key, rows in denied.items() if rows} == {
        "admin-write-available": 4,
        "owner-write-available": 2,
    }, "Deny-all must violate exactly four admin and two owner availability cases"
    assert scan() == LIMIT - 1, "The first overgrant must be one below the threshold"


def test_search() -> None:
    """Observe a projected model, named contradiction and injected clock."""
    flag = API.Bool("flag")
    ticks = iter([2_000_000, 5_000_000])
    row = adapter.search(API, [flag], [flag], lambda: next(ticks))
    assert row == {"status": "sat", "model": ["True"], "check_ms": 3.0}, (
        "The query must project True and measure three milliseconds"
    )
    conflict = adapter.search(API, [flag], [flag, API.Not(flag)])
    assert conflict["status"] == "unsat", (
        "Contradictory assumptions must be unsatisfiable"
    )
    assert conflict["core"] == ["p0", "p1"], (
        "Both contradictory assumptions must appear in the core"
    )
    assert "model" not in conflict, "An unsatisfiable query cannot have a witness"


def test_probes(rules: Rules) -> None:
    """Reject a bogus premise selection and an out-of-domain integer."""
    assert adapter.split_hint(API, rules)["core"] == ["p0", "p1"], (
        "The isolation hint must discard the irrelevant lock"
    )
    assert adapter.numeric(API)["model"] == [str(LIMIT - 1)], (
        "The numeric solver must identify the unique overgrant"
    )
    with (
        patch.object(adapter, "search", return_value={"core": ["p0"]}),
        pytest.raises(AssertionError, match="unexpected split hint"),
    ):
        adapter.split_hint(API, rules)
    with (
        patch.object(adapter, "search", return_value={"model": [str(LIMIT + 1)]}),
        pytest.raises(AssertionError, match="numeric violation missing"),
    ):
        adapter.numeric(API)


@pytest.mark.parametrize("task, status", [("positive", "unsat"), ("write-only", "sat")])
def test_disagreement(task: str, status: str, rules: Rules, domain: Validator) -> None:
    """A contradictory search answer stops comparison in either direction."""
    experiment = Experiment(
        domain, Mock(side_effect=AssertionError("unexpected observation"))
    )
    hits = enumerate_policy(rules)
    backend = Mock(wraps=z3)
    engine = Mock(spec=z3.Solver)
    backend.Solver.return_value = engine
    engine.check.return_value = status
    engine.unsat_core.return_value = []
    engine.model.return_value.eval.return_value = False
    with pytest.raises(AssertionError, match=task):
        timing.compare(backend, rules, {task: hits[task]}, experiment)
    engine.check.assert_called_once()


def test_batch_failure(rules: Rules, domain: Validator) -> None:
    """Reject a spurious grant and prevent any partial batch publication."""
    experiment = Experiment(
        domain, Mock(side_effect=AssertionError("unexpected observation"))
    )
    denied: Row = {"status": "sat", "model": ["False"] * 5, "check_ms": 0.0}
    with patch.object(timing, "search", return_value=denied):
        with pytest.raises(AssertionError, match="spurious witness"):
            timing.compare(
                API,
                rules,
                {"positive": enumerate_policy(rules)["positive"]},
                experiment,
            )
        with pytest.raises(AssertionError, match="tenant-isolation"):
            smt_spike.run({"baseline": rules}, {"z3": API}, experiment)


@pytest.mark.parametrize("agrees", [True, False])
def test_observation(agrees: bool, rules: Rules, domain: Validator) -> None:
    """Preserve diagnostics and observe only satisfying rows."""
    rows: Batch = {
        "baseline": {
            "positive": {"model": ["True"] * 5, "status": "sat", "check_ms": 0.0},
            "write-only": {"status": "unsat", "core": ["p0", "p1"], "check_ms": 0.0},
        }
    }
    original = copy.deepcopy(rows)
    observe = Mock(return_value=agrees)
    observed = observe_batch({"baseline": rules}, rows, domain, observe)
    observe.assert_called_once_with(
        "baseline", oracle.concretize(dict.fromkeys(oracle.FACT_KEYS, True)), True
    )
    assert observed["baseline"]["positive"]["opa_agrees"] is agrees, (
        "The positive row must preserve the observer result"
    )
    assert "opa_agrees" not in observed["baseline"]["write-only"], (
        "A row without a witness cannot have an OPA comparison"
    )
    assert rows == original, "Observation must leave the input batch intact"


@pytest.mark.parametrize(
    "decision, output, agrees",
    [(True, "true", True), (False, "false", True), (True, "false", False)],
)
def test_opa_command(decision: bool, output: str, agrees: bool) -> None:
    """Check that the query, input and decision all reach the OPA boundary."""
    runner = Mock(return_value=subprocess.CompletedProcess([], 0, stdout=output + "\n"))
    assert (
        observe_opa(Path("fixture"), {}, decision, Opa("pinned", runner)) is agrees
    ), "The observer must compare OPA output with the supplied decision"
    runner.assert_called_once_with(
        [
            "pinned",
            "eval",
            "-f",
            "raw",
            "-d",
            "fixture/policy.rego",
            "--stdin-input",
            "data.authz.allow",
        ],
        input="{}",
        capture_output=True,
        text=True,
        timeout=10,
        check=True,
    )


@pytest.mark.parametrize(
    "failure",
    [subprocess.TimeoutExpired("opa", 10), subprocess.CalledProcessError(1, "opa")],
)
def test_opa_failure(
    failure: subprocess.SubprocessError, rules: Rules, domain: Validator
) -> None:
    """Propagate process failure and retain its cause at the batch boundary."""
    opa = Opa("pinned", Mock(side_effect=failure))
    with pytest.raises(type(failure)):
        observe_opa(Path("fixture"), {}, True, opa)
    rows: Batch = {
        "baseline": {
            "positive": {"model": ["True"] * 5, "status": "sat", "check_ms": 0.0}
        }
    }
    with pytest.raises(RuntimeError, match="baseline/positive") as raised:
        observe_batch(
            {"baseline": rules},
            rows,
            domain,
            lambda key, request, decision: observe_opa(
                Path(key), request, decision, opa
            ),
        )
    assert raised.value.__cause__ is failure, (
        "The observation failure must preserve its process exception"
    )
