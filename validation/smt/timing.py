"""Time the issue 97 control and integer probe for each supplied backend.

The CLI binds the process and schema dependencies before starting a batch.
"""

from collections.abc import Callable
from dataclasses import dataclass
from time import perf_counter_ns
from typing import TypedDict

import validate_design as oracle
from harness import require
from jsonschema.protocols import Validator

from .adapter import (
    Batch,
    Clock,
    Row,
    SolverAPI,
    boolean_model,
    elapsed,
    numeric,
    premises,
    search,
    split_hint,
)
from .model import LIMIT, Hits, Policies, Request, Rules, enumerate_policy, replay, scan
from .observation import observe_batch


@dataclass(frozen=True)
class Experiment:
    """Dependencies shared by all policy comparisons in one run.

    Attributes
    ----------
    domain : Validator
        Concrete request validator.
    observe : Callable
        Independent runtime observer, excluded from search timing.
    clock : Clock
        Monotonic nanosecond timer.
    """

    domain: Validator
    observe: Callable[[str, Request, bool], bool]
    clock: Clock = perf_counter_ns


def compare(
    api: SolverAPI, rules: Rules, hits: Hits, experiment: Experiment
) -> dict[str, Row]:
    """Count only independently reproduced results as matches.

    Parameters
    ----------
    api : SolverAPI
        Z3Py or cvc5.pythonic module.
    rules : Rules
        Closed rule bodies in fixture order.
    experiment : Experiment
        Request schema and timer for the comparison.
    hits : Hits
        Violations and grants from enumeration.

    Returns
    -------
    dict[str, Row]
        One checked diagnostic per target.

    Raises
    ------
    AssertionError
        If an experiment invariant fails.
    """
    rows = {}
    for task, expected in hits.items():
        variables, clauses = premises(api, rules, task)
        row = search(api, variables, clauses, experiment.clock)
        require(row["status"] == ("sat" if expected else "unsat"), task)
        if expected:
            replay(boolean_model(row), rules, task, experiment.domain)
        rows[task] = row
    return rows


class BackendResult(TypedDict):
    """Results and timing boundaries for one solver.

    Attributes
    ----------
    batch_ms : float
        Search and model validation, excluding OPA.
    rows : Batch
        Queries indexed by fixture and task.
    numeric : Row
        Threshold probe diagnostic.
    numeric_ms : float
        Total cost of the numeric probe.
    split : Row
        Assumption core for the isolation hint.
    """

    batch_ms: float
    rows: Batch
    numeric: Row
    numeric_ms: float
    split: Row


def _control(policies: Policies, clock: Clock) -> tuple[dict[str, Hits], float, float]:
    """Check all expected failure sets before starting any solver."""
    start = clock()
    hits = {name: enumerate_policy(rules) for name, rules in policies.items()}
    enum_ms = elapsed(start, clock)
    for name, tasks in hits.items():
        failures = {k for k in oracle.CLAIM_IDS if tasks[k]}
        require(failures == oracle.EXPECTED_FAILURES[name], name)
        require(bool(tasks["positive"]) == (name != "deny-all"), name)
    start = clock()
    require(scan() == LIMIT - 1, "threshold")
    return hits, enum_ms, elapsed(start, clock)


def _batch(
    api: SolverAPI, policies: Policies, hits: dict[str, Hits], experiment: Experiment
) -> BackendResult:
    """Time the search and numeric query separately from the split probe."""
    clock = experiment.clock
    start = clock()
    rows = {
        k: compare(api, rules, hits[k], experiment) for k, rules in policies.items()
    }
    batch_ms = elapsed(start, clock)
    start = clock()
    amount = numeric(api, clock)
    return BackendResult(
        batch_ms=batch_ms,
        rows=rows,
        numeric=amount,
        numeric_ms=elapsed(start, clock),
        split=split_hint(api, policies["baseline"], clock),
    )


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
    hits, enum_ms, scan_ms = _control(policies, experiment.clock)
    result: dict[str, float | BackendResult] = {"enum_ms": enum_ms, "scan_ms": scan_ms}
    for name, api in backends.items():
        batch = _batch(api, policies, hits, experiment)
        observed = observe_batch(
            policies, batch["rows"], experiment.domain, experiment.observe
        )
        batch["rows"] = observed
        result[name] = batch
    return result
